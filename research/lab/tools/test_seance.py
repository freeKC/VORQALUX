#!/usr/bin/env python3
"""Tests SANS TÉLÉPHONE ni plein écran des outils de séance : capturer d'abord, rapatrier ensuite.

Usage (depuis research/lab/ ou la racine) : python -I -B -X utf8 research/lab/tools/test_seance.py [-v] [Classe.test]

Un FAUX adb (research/lab/tools/fakephone/adb, en tête de PATH) joue l'application VORQALUX Lab Capture :
status.json, CAPTURE qui « écrit » un jeu produit par `vqlab simulate` (SIMULATION, aucune mesure
physique), DELETE ignoré quand l'activité n'est pas au premier plan, appareil hors ligne, téléphone
verrouillé ou gelé, coupure USB en plein rapatriement, plafond et place du téléphone. Un faux lab-tx
ne répond qu'à `displays` (inventaire des écrans) et REFUSE `play` / `selftest` : aucune fenêtre.
Couvre : série différée de 3 étapes puis --finish ; coupure pendant le rapatriement puis reprise ;
DELETE ignoré puis corrigé ; plafond ou place insuffisants ; téléphone verrouillé, éteint, hors
ligne, application en arrière-plan ; HDR contraire à l'étape ; émetteur en retard (contrôle du
journal, attente d'affichage) ; check_run.py sur des copies des dossiers de la séance 1 ;
bench-pull.sh. Constats de la relecture adverse (T9, T10) : adb hors ligne pendant la rafale,
capture « à vérifier » (jeu complet, écourté, partiel, absent), --discard d'une étape gelée,
étape abandonnée jamais reprise, liste illisible, rejeux multires repris, et chemin --play de
bout en bout avec un FAUX lab-tx (fakephone/fake_labtx.py, sans fenêtre : signe d'affichage,
émetteur en retard, --tx-margin, émetteur sans affichage, lent à s'arrêter, lab-run.sh tué).
Leçons du 2026-12-03 (T11) : cadrage rapide --cadrage sur des cadrages SIMULÉS (état « view » du faux
téléphone : bon, trop loin, trop près, marqueur coupé), garde-fou des rafales non rapatriées
(code 27, --allow-unpulled, rappel de --status, capture de cadrage non comptée), compte à rebours
--countdown (avant l'émetteur ; « 08 » en base 10 ; vrai SIGINT : piège, rien d'envoyé). T12 :
seance1/cadrage.py seul sur des sorties d'analyse FABRIQUÉES (recalages rejetés, faux marqueur
écarté, écran non localisé, verrouillage insuffisant, 4:3, alerte d'exposition). Séance B (T13,
T14, 2026-12-04) : contrôle de couverture sur des journaux `vorqalux-ff1-txlog-1` synthétiques et
sur l'extrait d'un vrai journal du lot L5 ; rafales FF1 de bout en bout (`lab-run.sh --step F-rN
--ff1`) avec un FAUX vorqalux-tx (fakephone/fake_vorqalux_tx.py, AUCUNE fenêtre) et un FAUX
vorqalux (fakephone/fake_vorqalux.py, aucun décodage) : rafale nominale, --finish sans analyse,
fast-decode consigné (codes 0 et 2), déchargement sans analyse, émetteur qui meurt ou plante,
écran HDR, refus avant tout (fichier absent…), --dry-run sur le plan réel, garde-fou des rafales
non rapatriées. Séance G (T15 à T17, 2026-12-06) : séance FACTICE complète conduite par
seanceG/conduite_G.sh (émission continue FF1-H détachée du FAUX vorqalux-tx, cadrages sur le signal,
prises GC-E4, GC-E1, GC-E3, GC-E5p en 640 × 360, G-A, fins de groupe, arrêts propres) et chronométrée ;
émetteur mort pendant une prise, relancé entre deux prises, programme différent du plan, garde-fou des
8 Gio, cadence de 15 i/s, plage AE, cadrage hors fenêtre, « go », HDR, masque ; plan de la séance G,
extraction de la portion du journal continu. Relecture du lot G0 (T18, T19) : prise sans jeu reprise en
« -bis », prise « à vérifier » jugée a posteriori pour la continuité de l'émission, verrou de séance
(code 30), écran à 60 Hz, journal réécrit, fichier ≠ registre, double lancement, arrêt après --duration,
env_G.sh à chemin avec espace ; analyse d'après la séance (ordre de l'échelle, reprise « -bis »).
Décisions du 2026-12-06 (D1 à D5, T17 et T19) : contiguïté par rang (E5' et E5 de même rang), P en
lecture retenue et en lecture stricte, clause (a) sur la GMI avec égaliseur (« non jugeable (a) » sans
elle), GC-E1 à 19 s, décisions du registre tranchées.

Environnement : VQLAB (défaut D:/dev/VORQALUX/.target/lab/release/vqlab.exe, utilisé tel quel),
VQ_TEST_TMP (dossier de base des essais, IND-I1-34, absolue ; vide = absente : ceux-ci écrivent dans son sous-dossier
tmp-tests-seance du sous-dossier « lab » ; sans elle, <dépôt>/../work/lab/tmp-tests-seance ;
tools/env.sh la pose à D:/dev/VORQALUX/work, donc même dossier ; chaque lancement y crée son
propre sous-dossier run-<pid>-…, effacé à la fin),
VQ_SEANCE1_DIR (dossier de la séance 1, LU seulement ; tests sautés s'il manque), VQ_BASH (Git Bash).
"""
import glob
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
import unittest

sys.dont_write_bytecode = True  # pas de __pycache__ dans le dépôt
HERE = os.path.dirname(os.path.abspath(__file__)).replace("\\", "/")
LAB = os.path.dirname(HERE)
LABRUN = HERE + "/lab-run.sh"
FAKE = HERE + "/fakephone"
ST = HERE + "/seance1/sessiontool.py"
CHECK = HERE + "/seance1/check_run.py"
VQLAB = os.environ.get("VQLAB", "D:/dev/VORQALUX/.target/lab/release/vqlab.exe")
_VQ_TEST_TMP = os.environ.get("VQ_TEST_TMP")  # vide = absente, relative = refus (IND-I1-34)
if _VQ_TEST_TMP and not os.path.isabs(_VQ_TEST_TMP):
    raise SystemExit(f"VQ_TEST_TMP={_VQ_TEST_TMP} : chemin relatif refusé (les essais écriraient sous "
                     "le dossier courant) ; donner un chemin absolu, ou retirer la variable")
BASE = os.path.join(_VQ_TEST_TMP or os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(LAB))), "work"),
                    "lab", "tmp-tests-seance").replace("\\", "/")
# Dossier PROPRE à ce lancement (deux lancements simultanés ne partagent rien, ni ne s'effacent).
os.makedirs(BASE, exist_ok=True)
WORK = tempfile.mkdtemp(prefix=f"run-{os.getpid()}-", dir=BASE).replace("\\", "/")
SEANCE1 = os.environ.get("VQ_SEANCE1_DIR", "D:/dev/VORQALUX/work/lab/seance1-20261203")
SERIAL = "FAKE0001"
GIB = 1 << 30


def find_bash():
    cands = [os.environ.get("VQ_BASH"), shutil.which("bash"), "C:/Program Files/Git/bin/bash.exe",
             "C:/Program Files/Git/usr/bin/bash.exe"]
    for c in cands:
        if c and os.path.exists(c) and "system32" not in c.lower():
            return c
    raise SystemExit("Git Bash introuvable (VQ_BASH)")


BASH = find_bash()
FAKE_LABTX = """#!/usr/bin/env bash
# Faux lab-tx des tests : inventaire des écrans ; « play » seulement si FAKE_TX_PLAY=1, joué par
# fakephone/fake_labtx.py (journal au format lab-tx, AUCUNE fenêtre) ; tout le reste est refusé.
case "$1" in
  displays) cat "$FAKE_DISPLAYS" ;;
  play) [ "${FAKE_TX_PLAY:-0}" = 1 ] && exec "${PYTHON:-python}" -I -B -X utf8 "$FAKE_TX_PY" "$@"
        echo "faux lab-tx : « play » refusé (FAKE_TX_PLAY non posé)" >&2; exit 1 ;;
  *) echo "faux lab-tx : « $1 » interdit dans les tests (aucune fenêtre)" >&2; exit 1 ;;
esac
"""


def rjson(p):
    with open(p, encoding="utf-8") as fh:
        return json.load(fh)


def wjson(p, obj):
    with open(p, "w", encoding="utf-8", newline="\n") as fh:
        json.dump(obj, fh, ensure_ascii=False)


class Phone:
    """Banc : faux téléphone, faux lab-tx, séance, lancement de lab-run.sh."""

    def __init__(self, name, **state):
        self.root = tempfile.mkdtemp(prefix=name + "-", dir=WORK).replace("\\", "/")
        self.phone = self.root + "/phone"
        self.sess = self.root + "/sess"
        os.makedirs(self.phone)
        os.makedirs(self.sess)
        self.displays = self.root + "/displays.json"
        self.set_hdr(False)
        self.labtx = self.root + "/lab-tx"
        with open(self.labtx, "w", encoding="utf-8", newline="\n") as fh:
            fh.write(FAKE_LABTX)
        self.env = dict(os.environ)
        self.env.pop("VQLAB_SESSION", None)
        self.env.pop("VQ_DEFER_PULL", None)
        self.env.update({
            "PATH": FAKE.replace("/", os.sep) + os.pathsep + os.environ.get("PATH", ""),
            "FAKE_PHONE": self.phone, "FAKE_TEMPLATES": WORK + "/templates", "FAKE_LAB": LAB,
            "VQLAB": VQLAB, "LABTX": self.labtx, "FAKE_DISPLAYS": self.displays, "MSYS_NO_PATHCONV": "1",
            "FAKE_TX_PY": FAKE + "/fake_labtx.py", "FAKE_TX_STOPFILE": self.root + "/stop-labtx",
            "VQ_POLL": "0.2", "VQ_FG_WAIT": "0.2", "VQ_RECONNECT_WAIT": "0.2", "VQ_CMD_TIMEOUT": "8",
            "VQ_STALE_S": "8", "VQ_SEEN_TIMEOUT": "8",
        })
        init = {"serial": SERIAL}
        init.update(state)
        self.fp("init", *[f"{k}={json.dumps(v)}" for k, v in init.items()])

    def set_hdr(self, on, hz=119.99988):
        # refresh_hz_exact : clé de `vorqalux-tx displays --json` (relevée sur le vrai binaire), lue par
        # seanceG/emission.py (écran à 120 Hz exigé, relecture du lot G0).
        wjson(self.displays, [
            {"index": 0, "gdi_name": "\\\\.\\DISPLAY5", "width": 1920, "height": 1080, "hdr_enabled": False,
             "refresh_hz_exact": 60.0},
            {"index": 1, "gdi_name": "\\\\.\\DISPLAY1", "width": 3200, "height": 2000, "hdr_enabled": on,
             "refresh_hz_exact": hz}])

    def fp(self, *args):
        p = subprocess.run([sys.executable, "-I", "-B", "-X", "utf8", FAKE + "/fake_phone.py", *args], env=self.env,
                           capture_output=True, text=True, encoding="utf-8", errors="replace")
        assert p.returncode == 0, p.stderr
        return p.stdout

    def ctl(self, **kw):
        self.fp("ctl", *[f"{k}={json.dumps(v)}" for k, v in kw.items()])

    def state(self):
        return rjson(self.phone + "/state.json")

    def sets(self):
        out = []
        for d in ("data/files/captures", "ext/files/captures"):
            out += sorted(os.listdir(os.path.join(self.phone, d))) if os.path.isdir(os.path.join(self.phone, d)) else []
        return out

    def bash(self, script, *args, env=None):
        p = subprocess.run([BASH, "-c", script, "bash", *args], env=env or self.env, capture_output=True,
                           text=True, encoding="utf-8", errors="replace", timeout=900)
        return p.returncode, p.stdout + p.stderr

    def labrun(self, *args, extra_env=None):
        env = dict(self.env)
        env.update(extra_env or {})
        t0 = time.time()
        p = subprocess.run([BASH, LABRUN, "--session", self.sess, "--serial", SERIAL, *args], env=env,
                           capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=1800)
        out = p.stdout + p.stderr
        self.last = out
        if os.environ.get("VQ_TEST_VERBOSE"):
            print(f"\n$ lab-run.sh {' '.join(args)}  → {p.returncode} ({time.time() - t0:.0f} s)\n{out}")
        return p.returncode, out

    def step(self, name, *args, defer=True):
        a = ["--step", name, "--iso", "100", "--frames", "30"] + (["--defer-pull"] if defer else []) + list(args)
        return self.labrun(*a)

    def run_dir(self, name):
        return self.sess + "/" + name

    def commands(self):
        return "\n".join(self.state().get("log") or [])

    def cleanup(self):
        with open(self.root + "/stop-labtx", "w", encoding="utf-8") as fh:  # faux lab-tx orphelin : arrêt
            fh.write("stop\n")
        time.sleep(0.3)
        shutil.rmtree(self.root, ignore_errors=True)


def setUpModule():
    os.makedirs(WORK, exist_ok=True)
    b = Phone("garde")
    rc, out = b.bash("command -v adb")
    b.cleanup()
    assert rc == 0 and out.strip().endswith("fakephone/adb"), f"le faux adb n'est pas en tête de PATH : {out}"


def tearDownModule():
    if not os.environ.get("VQ_TEST_KEEP"):
        shutil.rmtree(WORK, ignore_errors=True)  # ce lancement seulement
        try:
            os.rmdir(BASE)  # vide : plus aucun autre lancement en cours
        except OSError:
            pass


class T1SerieDiffereeEtFinish(unittest.TestCase):
    def test_trois_etapes_differees_puis_finish(self):
        ph = Phone("serie", cap_bytes=40 << 20)
        try:
            steps = ["A-m6", "A-m7", "A-d6"]
            rc, out = ph.step("A-m6", "--reserve-for", ",".join(steps))
            self.assertEqual(rc, 0, out)
            self.assertIn("plafond de l'application porté à", out)
            cap = ph.state()["cap_bytes"]
            self.assertGreater(cap, 40 << 20)
            st = rjson(ph.phone + "/data/files/status.json")
            self.assertEqual(st["disk"]["cap_bytes"], cap)
            for s in steps[1:]:
                rc, out = ph.step(s)
                self.assertEqual(rc, 0, out)
                self.assertIn("rapatriement DIFFÉRÉ", out)
            sets = ph.sets()
            self.assertEqual(len(sets), 3, sets)
            for s in steps:
                run = ph.run_dir(s)
                rj = rjson(run + "/run.json")
                self.assertTrue(rj["deferred_pull"])
                self.assertEqual(rj["pull_state"], "en attente")
                self.assertTrue(os.path.exists(run + "/PULL_PENDING"))
                self.assertFalse(os.path.exists(run + "/capture/" + rj["set"]), "rien ne doit être rapatrié")
                self.assertFalse(os.path.exists(run + "/analyse"))
            rc, out = ph.labrun("--status")
            self.assertIn("3 étape(s) à terminer", out)
            self.assertEqual(out.count("EN ATTENTE"), 3, out)
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertNotIn(rc, (20, 21, 22), out)
            # Ordre de capture.
            pos = [out.index(f"--finish {s} ") for s in steps]
            self.assertEqual(pos, sorted(pos), out)
            self.assertEqual(ph.sets(), [], "tous les jeux supprimés du téléphone après vérification")
            for s in steps:
                run = ph.run_dir(s)
                rj = rjson(run + "/run.json")
                pj = rjson(run + "/capture/" + rj["set"] + "/pull.json")
                self.assertTrue(pj["verified_sizes"] and pj["verified_sha256"])
                self.assertEqual(rj["pull_state"], "rapatrié, vérifié")
                fin = rjson(run + "/finish.json")
                for k in ("captured", "pulled", "phone_deleted", "analyzed", "checked"):
                    self.assertIn(k, fin["stages"], (s, fin))
                self.assertFalse(os.path.exists(run + "/PULL_PENDING"))
                self.assertTrue(os.path.exists(run + "/check.json"))
                self.assertIn("SIMULATION", rjson(run + "/check.json")["facts"]["nature"])
                with open(run + "/commands.log", encoding="utf-8") as fh:
                    self.assertNotIn("broadcast", fh.read())
            self.assertNotIn("broadcast", ph.commands())
            rc, out = ph.labrun("--status")
            self.assertIn("aucune étape en attente", out)
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 0, out)
            self.assertIn("aucune étape à terminer", out)
        finally:
            ph.cleanup()

    def test_variable_VQ_DEFER_PULL_compatible(self):
        ph = Phone("envcompat")
        try:
            rc, out = ph.labrun("--step", "A-m7", "--iso", "100", "--frames", "30", "--no-analyze",
                                extra_env={"VQ_DEFER_PULL": "1"})
            self.assertEqual(rc, 0, out)
            self.assertTrue(os.path.exists(ph.run_dir("A-m7") + "/PULL_PENDING"))
            self.assertEqual(len(ph.sets()), 1)
        finally:
            ph.cleanup()


class T2CoupurePendantRapatriement(unittest.TestCase):
    def test_coupure_puis_reprise(self):
        ph = Phone("coupure")
        try:
            rc, out = ph.step("A-m7", "--no-analyze")
            self.assertEqual(rc, 0, out)
            run = ph.run_dir("A-m7")
            setname = rjson(run + "/run.json")["set"]
            ph.ctl(cut_bytes=3_000_000)
            rc, out = ph.labrun("--finish", run)
            self.assertEqual(rc, 20, out)
            self.assertIn("PENDANT le rapatriement", out)
            self.assertEqual(ph.sets(), [setname], "jeu non vérifié : JAMAIS supprimé du téléphone")
            self.assertFalse(os.path.exists(run + "/capture/" + setname))
            part = glob.glob(run + "/capture/.incoming/" + setname + "/luma.raw")
            self.assertTrue(part and os.path.getsize(part[0]) <= 3_000_000)
            self.assertTrue(os.path.exists(run + "/PULL_PENDING"))
            hist = [h["event"] for h in rjson(run + "/finish.json")["history"]]
            self.assertIn("pull_failed", hist)
            self.assertNotIn("pulled", hist)
            # Téléphone toujours débranché : message clair, rien de fait.
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 20, out)
            self.assertIn("rebrancher", out)
            ph.ctl(device="device")  # rebranché
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 0, out)
            self.assertEqual(ph.sets(), [])
            self.assertFalse(os.path.exists(run + "/capture/.incoming"))
            pj = rjson(run + "/capture/" + setname + "/pull.json")
            self.assertTrue(pj["verified_sha256"])
            self.assertEqual(os.path.getsize(run + "/capture/" + setname + "/luma.raw"), 960 * 540 * 30)
        finally:
            ph.cleanup()

    def test_jeu_local_verifie_jamais_ecrase(self):
        ph = Phone("ecrase")
        try:
            rc, out = ph.step("A-m7", "--no-analyze", "--keep-on-phone")
            self.assertEqual(rc, 0, out)
            run = ph.run_dir("A-m7")
            rc, out = ph.labrun("--finish", run)
            self.assertEqual(rc, 0, out)
            setname = rjson(run + "/run.json")["set"]
            luma = run + "/capture/" + setname + "/luma.raw"
            m0 = os.path.getmtime(luma)
            rc, out = ph.labrun("--finish", run)
            self.assertEqual(rc, 0, out)
            self.assertIn("déjà rapatrié et vérifié", out)
            self.assertEqual(os.path.getmtime(luma), m0)
            self.assertEqual(ph.sets(), [setname], "--keep-on-phone : gardé")
        finally:
            ph.cleanup()


class T3DeleteIgnore(unittest.TestCase):
    def test_delete_ignore_une_fois_puis_corrige(self):
        ph = Phone("delete1")
        try:
            rc, out = ph.step("A-m7", "--no-analyze")
            self.assertEqual(rc, 0, out)
            ph.ctl(drop_deletes=1)
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 0, out)
            self.assertIn("SANS EFFET", out)
            self.assertEqual(ph.sets(), [])
            self.assertIn("DELETE IGNORÉ (simulé)", ph.commands())
        finally:
            ph.cleanup()

    def test_delete_toujours_ignore_puis_reprise(self):
        ph = Phone("delete2")
        try:
            rc, out = ph.step("A-m7", "--no-analyze")
            self.assertEqual(rc, 0, out)
            run = ph.run_dir("A-m7")
            setname = rjson(run + "/run.json")["set"]
            ph.ctl(drop_deletes=10)
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 22, out)
            self.assertIn("TOUJOURS sur le téléphone", out)
            self.assertEqual(ph.sets(), [setname])
            self.assertTrue(rjson(run + "/capture/" + setname + "/pull.json")["verified_sha256"])
            self.assertIn("phone_delete_pending", rjson(run + "/finish.json")["stages"])
            rc, out = ph.labrun("--status")
            self.assertIn("SUPPRESSION EN ATTENTE", out)
            ph.ctl(drop_deletes=0)
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 0, out)
            self.assertIn("déjà rapatrié et vérifié", out)
            self.assertEqual(ph.sets(), [])
        finally:
            ph.cleanup()

    def test_faux_telephone_ignore_une_diffusion_hors_premier_plan(self):
        """Le faux téléphone reproduit le défaut de la séance 1 (diffusion perdue sans erreur)."""
        ph = Phone("diffusion")
        try:
            os.makedirs(ph.phone + "/data/files/captures/jeu_x")
            ph.ctl(top="launcher")
            rc, out = ph.bash("adb -s FAKE0001 shell am broadcast -a com.vorqalux.lab.COMMAND -p com.vorqalux.lab "
                              "--es cmd DELETE --es set jeu_x")
            self.assertEqual(rc, 0, out)
            self.assertIn("Broadcast completed", out)
            self.assertEqual(ph.sets(), ["jeu_x"])
            rc, out = ph.bash("adb -s FAKE0001 shell am start -n com.vorqalux.lab/.LabActivity "
                              "-a com.vorqalux.lab.DELETE --es set jeu_x --es req_id z1")
            self.assertEqual(ph.sets(), [])
        finally:
            ph.cleanup()


class T4PlafondEtPlace(unittest.TestCase):
    def test_place_insuffisante_refusee_avant_capture(self):
        ph = Phone("place", free_bytes=2 * GIB + (100 << 20))
        try:
            rc, out = ph.step("A-m6", "--reserve-for", "A-m6,A-m1")
            self.assertEqual(rc, 24, out)
            self.assertIn("place insuffisante SUR LE TÉLÉPHONE", out)
            self.assertFalse(os.path.exists(ph.run_dir("A-m6")))
            self.assertNotIn("CAPTURE", ph.commands())
        finally:
            ph.cleanup()

    def test_plafond_non_applique_refuse(self):
        ph = Phone("plafond", cap_bytes=20 << 20, ignore_config=True)
        try:
            rc, out = ph.step("A-m6", "--reserve-for", "A-m6,A-m7")
            self.assertEqual(rc, 24, out)
            self.assertIn("plafond NON appliqué", out)
            self.assertFalse(os.path.exists(ph.run_dir("A-m6")))
            self.assertNotIn("CAPTURE", ph.commands())
        finally:
            ph.cleanup()

    def test_reserve_autonome_sans_etape(self):
        ph = Phone("reserve", cap_bytes=20 << 20)
        try:
            rc, out = ph.labrun("--reserve-for", "A-m6,A-m7")
            self.assertEqual(rc, 0, out)
            self.assertIn("téléphone prêt", out)
            self.assertGreaterEqual(ph.state()["cap_bytes"], 1280 * 720 * 374 + 960 * 540 * 374)
            self.assertEqual([d for d in os.listdir(ph.sess) if not d.startswith("phone_reserve")], [])
            ph.ctl(free_bytes=GIB)
            rc, out = ph.labrun("--reserve-for", "A-m6,A-m7")
            self.assertEqual(rc, 24, out)
        finally:
            ph.cleanup()

    def test_plafond_explicite(self):
        ph = Phone("plafondexpl")
        try:
            rc, out = ph.step("A-m7", "--no-analyze", "--phone-cap-gib", "1")
            self.assertEqual(rc, 0, out)
            self.assertEqual(ph.state()["cap_bytes"], GIB)
            self.assertIn("vérifié dans status.json", out)
        finally:
            ph.cleanup()

    def test_plafond_insuffisant_releve_pour_l_etape(self):
        ph = Phone("plafond2", cap_bytes=10 << 20)
        try:
            rc, out = ph.step("A-m7", "--no-analyze")
            self.assertEqual(rc, 0, out)
            self.assertGreaterEqual(ph.state()["cap_bytes"], 960 * 540 * 30 + (64 << 20))
            self.assertIn("plafond de l'application porté à", out)
        finally:
            ph.cleanup()


class T5Telephone(unittest.TestCase):
    def test_verrouille_refuse_avec_consigne(self):
        ph = Phone("verrou", locked=True)
        try:
            rc, out = ph.step("A-m7", "--no-analyze")
            self.assertEqual(rc, 20, out)
            self.assertIn("VERROUILLÉ", out)
            self.assertIn("DEMANDER à l'utilisateur", out)
            self.assertFalse(os.path.exists(ph.run_dir("A-m7")))
            self.assertNotIn("CAPTURE", ph.commands())
        finally:
            ph.cleanup()

    def test_ecran_eteint_reveille(self):
        ph = Phone("veille", awake=False)
        try:
            rc, out = ph.step("A-m7", "--no-analyze")
            self.assertEqual(rc, 0, out)
            self.assertIn("KEYCODE_WAKEUP", ph.commands())
        finally:
            ph.cleanup()

    def test_hors_ligne_reconnecte(self):
        ph = Phone("offline", device="offline")
        try:
            rc, out = ph.step("A-m7", "--no-analyze")
            self.assertEqual(rc, 0, out)
            self.assertIn("reconnect offline", out)
        finally:
            ph.cleanup()

    def test_hors_ligne_definitif(self):
        ph = Phone("offline2", device="offline", reconnect_fixes=False)
        try:
            rc, out = ph.step("A-m7", "--no-analyze")
            self.assertEqual(rc, 20, out)
            self.assertIn("rebrancher le câble USB", out)
            self.assertFalse(os.path.exists(ph.run_dir("A-m7")))
        finally:
            ph.cleanup()

    def test_application_en_arriere_plan_relancee(self):
        ph = Phone("arriere", top="launcher")
        try:
            rc, out = ph.step("A-m7", "--no-analyze")
            self.assertEqual(rc, 0, out)
            self.assertIn("pas au premier plan", out)
        finally:
            ph.cleanup()

    def test_verrouille_pendant_la_rafale(self):
        """Constat 2 de la revue : la consigne « --discard » après un status.json figé doit marcher."""
        ph = Phone("gel", freeze_burst=True, capture_seconds=30)
        try:
            rc, out = ph.step("A-m7", "--no-analyze")
            self.assertEqual(rc, 20, out)
            self.assertIn("FIGÉ", out)
            run = ph.run_dir("A-m7")
            rj = rjson(run + "/run.json")
            self.assertTrue(rj["pull_state"].startswith("à vérifier"), rj["pull_state"])
            self.assertTrue(os.path.exists(run + "/PULL_PENDING"))
            rc, out = ph.labrun("--status")
            self.assertIn("À VÉRIFIER", out)
            # Téléphone toujours verrouillé : --discard dit quoi demander, ne marque rien.
            rc, out = ph.labrun("--discard", run)
            self.assertEqual(rc, 20, out)
            self.assertIn("VERROUILLÉ", out)
            ph.ctl(locked=False, awake=True)
            rc, out = ph.labrun("--discard", run)
            self.assertEqual(rc, 0, out)
            self.assertEqual(ph.sets(), [], "jeu (écourté) supprimé du téléphone")
            self.assertIn("discarded", rjson(run + "/finish.json")["stages"])
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 0, out)
            self.assertIn("aucune étape à terminer", out)
        finally:
            ph.cleanup()


class T6Emetteur(unittest.TestCase):
    U0 = 1_800_000_000_000_000_000
    Q0 = 10_000_000_000

    def make(self, d, lead_s, burst_s, tail_s, gap_at=None, gap_s=0.0, samples=True, end=True, fp_anchor=False):
        """Journal lab-tx, horodatages capteur et ancres SYNTHÉTIQUES : rafale à U0 + 10 s."""
        def qpc(pc_ns):
            return self.Q0 + (pc_ns - self.U0) // 100

        f0 = self.U0 + 10 * 10**9
        f1 = f0 + int(burst_s * 1e9)
        p0, p1 = f0 - int(lead_s * 1e9), f1 + 8_000_000 + int(tail_s * 1e9)
        recs = [{"type": "start", "qpc_frequency": 10_000_000, "qpc_start": qpc(p0 - 10**9)}]
        if fp_anchor:  # ligne first_present du lab-tx du lot C : qpc_presented + unix_ms
            recs.append({"type": "first_present", "present": 0, "qpc_presented": qpc(p0), "unix_ms": p0 // 10**6})
        t, i = p0, 0
        while t <= p1:
            if not (gap_at is not None and f0 + gap_at * 1e9 < t < f0 + (gap_at + gap_s) * 1e9):
                recs.append({"type": "present", "present": i, "qpc_presented": qpc(t), "lead_in": i < 60})
                i += 1
            t += 8_333_333
        if end:
            recs.append({"type": "end", "stopped_by": "durée --seconds atteinte", "error": None})
        with open(d + "/tx_log.jsonl", "w", encoding="utf-8") as fh:
            fh.write("\n".join(json.dumps(r) for r in recs) + "\n")
        boot = lambda pc: pc - self.U0 + 1000 * 10**9  # horloge du téléphone (elapsedRealtime)
        n = int(burst_s * 30) + 1
        with open(d + "/frames.jsonl", "w", encoding="utf-8") as fh:
            for k in range(n):
                fh.write(json.dumps({"index": k, "sensor_timestamp_ns": boot(f0 + k * 33_333_333),
                                     "exposure_ns": 8_000_000}) + "\n")
        pc = self.U0 + 50 * 10**9
        clock = {"phone_samples": [{"pc_before_ns": pc, "pc_after_ns": pc + 20_000_000,
                                    "uptime": f"{boot(pc + 10_000_000) / 1e9:.2f} 1.0"}] if samples else [],
                 "status_elapsed_ms": boot(pc) // 10**6, "status_pc_ns": pc + 30_000_000,
                 "qpc_anchor": {} if fp_anchor else {"qpc": qpc(pc), "qpc_frequency": 10_000_000, "unix_ns": pc,
                                                     "uncertainty_ns": 1000}}
        wjson(d + "/clock.json", clock)

    def txcheck(self, d):
        p = subprocess.run([sys.executable, "-I", "-B", "-X", "utf8", ST, "txcheck", "--txlog", d + "/tx_log.jsonl",
                            "--frames", d + "/frames.jsonl", "--clock", d + "/clock.json", "--out", d + "/tx_check.json"],
                           capture_output=True, text=True, encoding="utf-8")
        return p.returncode, rjson(d + "/tx_check.json")

    def setUp(self):
        os.makedirs(WORK, exist_ok=True)
        self.d = tempfile.mkdtemp(prefix="tx-", dir=WORK)

    def tearDown(self):
        shutil.rmtree(self.d, ignore_errors=True)

    def test_a_l_heure(self):
        self.make(self.d, 2.0, 30.0, 2.0)
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (0, "COUVERT"), tc)
        self.assertAlmostEqual(tc["avance_s"], 2.0, delta=0.05)

    def test_ancre_du_journal_first_present(self):
        self.make(self.d, 2.0, 30.0, 2.0, fp_anchor=True)
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (0, "COUVERT"), tc)
        self.assertEqual(tc["ancre"], "journal (first_present.unix_ms)")

    def test_en_retard_rafale_courte(self):  # le cas de la séance 1 (1,2 s de retard), sur R0 (1 s)
        self.make(self.d, -0.5, 1.0, 2.0)
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (1, "NON COUVERT"), tc)
        self.assertIn("APRÈS la première image", " ".join(tc["raisons"]))

    def test_retard_de_la_seance1_sur_une_rafale_de_30_s(self):
        self.make(self.d, -1.2, 30.0, 2.0)
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (3, "PARTIEL"), tc)

    def test_arret_avant_la_fin(self):
        self.make(self.d, 2.0, 20.0, -3.0)
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (1, "NON COUVERT"), tc)

    def test_trou_pendant_la_rafale(self):
        self.make(self.d, 2.0, 1.0, 2.0, gap_at=0.3, gap_s=0.4)
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (1, "NON COUVERT"), tc)
        self.assertGreater(tc["trou_max_ms"], 300)

    def test_horloges_non_reliees(self):
        self.make(self.d, 2.0, 1.0, 2.0, samples=False)
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (2, "INDÉTERMINÉ"), tc)

    def test_attente_d_affichage(self):
        """tx_wait_display (lab-lib.sh) avec un faux émetteur (processus bash, aucune fenêtre)."""
        ph = Phone("txwait")
        try:
            lib = HERE + "/lab-lib.sh"
            common = f'SERIAL=X PKG=com.vorqalux.lab HERE="{HERE}"; py() {{ :; }}; . "{lib}"; L="{self.d}/log"; O="{self.d}/out"; rm -f "$L" "$O"; '
            # Signe d'affichage au bout de 1 s : attente abrégée.
            rc, out = ph.bash(common + '( sleep 1; echo \'{"type":"present"}\' >> "$L"; sleep 4 ) & p=$!; '
                              'VQ_TX_SIGN_MARGIN=0 tx_wait_display $p "$L" "$O" 4 10 0; echo "rc=$? how=$TXWAIT_HOW s=$TXWAIT_S"; kill $p 2>/dev/null; wait')
            self.assertIn("rc=0 how=signe", out, out)
            self.assertLess(float(re.search(r"s=([0-9.]+)", out).group(1)), 3.0)
            # Aucun signe (journal tamponné, lab-tx actuel) : délai fixe.
            rc, out = ph.bash(common + '( sleep 5 ) & p=$!; tx_wait_display $p "$L" "$O" 1.5 10 0; '
                              'echo "rc=$? how=$TXWAIT_HOW s=$TXWAIT_S"; kill $p 2>/dev/null; wait')
            self.assertIn("rc=0 how=délai", out, out)
            # Émetteur arrêté au démarrage.
            rc, out = ph.bash(common + '( exit 1 ) & p=$!; sleep 0.3; tx_wait_display $p "$L" "$O" 3 10 0; echo "rc=$?"')
            self.assertIn("rc=1", out, out)
            # lab-tx du lot C : ligne start vidée tout de suite → le signe est attendu au-delà du délai.
            rc, out = ph.bash(common + '( echo \'{"type":"start"}\' >> "$L"; sleep 2; '
                              'echo "lab-tx : première image présentée (présentation 0)" >> "$O"; sleep 4 ) & p=$!; '
                              'VQ_TX_SIGN_MARGIN=0 tx_wait_display $p "$L" "$O" 1 10 0; echo "rc=$? how=$TXWAIT_HOW s=$TXWAIT_S"; kill $p 2>/dev/null; wait')
            self.assertIn("rc=0 how=signe", out, out)
            self.assertGreater(float(re.search(r"s=([0-9.]+)", out).group(1)), 1.5)
            rc, out = ph.bash(common + '( echo \'{"type":"start"}\' >> "$L"; sleep 5 ) & p=$!; '
                              'tx_wait_display $p "$L" "$O" 0.5 1.5 0; echo "rc=$? how=$TXWAIT_HOW"; kill $p 2>/dev/null; wait')
            self.assertIn("rc=2 how=aucun", out, out)
            # Signe exigé et absent : échec après le délai maximal.
            rc, out = ph.bash(common + '( sleep 5 ) & p=$!; tx_wait_display $p "$L" "$O" 1 1.5 1; echo "rc=$? how=$TXWAIT_HOW"; kill $p 2>/dev/null; wait')
            self.assertIn("rc=2 how=aucun", out, out)
        finally:
            ph.cleanup()

    def test_hdr_actif_refuse_avant_la_rafale(self):
        ph = Phone("hdr")
        try:
            ph.set_hdr(True)
            rc, out = ph.step("A-m7", "--no-analyze", "--hdr", "off")
            self.assertEqual(rc, 25, out)
            self.assertIn("Win + Alt + B", out)
            self.assertIn("écran A = index 1", out)
            self.assertFalse(os.path.exists(ph.run_dir("A-m7")))
            self.assertNotIn("CAPTURE", ph.commands())
            ph.set_hdr(False)
            rc, out = ph.step("A-m7", "--no-analyze", "--hdr", "off")
            self.assertEqual(rc, 0, out)
            rj = rjson(ph.run_dir("A-m7") + "/run.json")
            self.assertEqual((rj["hdr_required"], rj["hdr_active"], rj["display"]), (False, False, "1"))
        finally:
            ph.cleanup()


@unittest.skipUnless(os.path.isdir(SEANCE1 + "/A-reglage") and os.path.isdir(SEANCE1 + "/A-d1"),
                     "dossier de la séance 1 absent")
class T7CheckRunSeance1(unittest.TestCase):
    """check_run.py sur des COPIES (sans luma.raw) des dossiers de la séance 1 (lus seulement)."""

    @classmethod
    def setUpClass(cls):
        os.makedirs(WORK, exist_ok=True)
        cls.d = tempfile.mkdtemp(prefix="seance1-", dir=WORK)
        for st in ("A-reglage", "A-d1"):
            shutil.copytree(SEANCE1 + "/" + st, cls.d + "/" + st, ignore=shutil.ignore_patterns("luma.raw", "chroma.raw"))

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.d, ignore_errors=True)

    def check(self, st):
        p = subprocess.run([sys.executable, "-I", "-B", "-X", "utf8", CHECK, self.d + "/" + st, "--quiet"],
                           capture_output=True, text=True, encoding="utf-8")
        return p.returncode, rjson(self.d + "/" + st + "/check.json")

    def crit(self, ck, name):
        return [c for c in ck["criteria"] if c["critere"] == name]

    def test_residu_sur_images_verrouillees(self):
        rc, ck = self.check("A-reglage")
        self.assertEqual(ck["facts"]["homography_rms_px_median"], 0.56)  # 0,00 avant (37 images non verrouillées)
        self.assertIn("25 images verrouillées", self.crit(ck, "résidu d'homographie")[0]["detail"])
        rc, ck = self.check("A-d1")
        self.assertAlmostEqual(ck["facts"]["homography_rms_px_median"], 1.18, delta=0.01)
        self.assertAlmostEqual(ck["facts"]["sensor_px_per_screen_px"], 0.92, delta=0.01)

    def test_lecture_inchangee_des_dossiers_existants(self):
        for st in ("A-reglage", "A-d1"):
            rc, ck = self.check(st)
            self.assertEqual(rc, 1)  # luma.raw absent de la copie : ÉCHEC attendu, sans trace d'erreur
            self.assertEqual(ck["facts"]["hdr_actif"], "oui")
            self.assertEqual(self.crit(ck, "état HDR de l'écran"), [], "aucune exigence HDR pour ces étapes")
            self.assertEqual(self.crit(ck, "émetteur pendant la rafale"), [])

    def test_hdr_exige_inactif(self):
        p = self.d + "/A-d1/run.json"
        rj = rjson(p)
        try:
            rj["hdr_required"] = False
            wjson(p, rj)
            rc, ck = self.check("A-d1")
            c = self.crit(ck, "état HDR de l'écran")
            self.assertEqual(c[0]["verdict"], "ÉCHEC", c)
            self.assertIn("exigé inactif", c[0]["detail"])
        finally:
            rj.pop("hdr_required")
            wjson(p, rj)

    def test_emetteur_non_couvrant(self):
        p = self.d + "/A-reglage/tx_check.json"
        try:
            for verdict, want in (("NON COUVERT", "ÉCHEC"), ("PARTIEL", "ALERTE"), ("COUVERT", "OK")):
                wjson(p, {"verdict": verdict, "avance_s": -1.23, "marge_fin_s": 5.0, "raisons": ["test"]})
                rc, ck = self.check("A-reglage")
                self.assertEqual(self.crit(ck, "émetteur pendant la rafale")[0]["verdict"], want)
        finally:
            os.remove(p)


class T8AutresChemins(unittest.TestCase):
    def test_etape_non_differee(self):
        ph = Phone("immediat")
        try:
            rc, out = ph.step("A-m7", defer=False)
            self.assertNotIn(rc, (20, 21, 22), out)
            run = ph.run_dir("A-m7")
            rj = rjson(run + "/run.json")
            self.assertTrue(rjson(run + "/capture/" + rj["set"] + "/pull.json")["verified_sha256"])
            self.assertEqual(ph.sets(), [])
            self.assertTrue(os.path.exists(run + "/check.json"))
            self.assertNotIn("broadcast", ph.commands())
        finally:
            ph.cleanup()

    def test_etape_non_differee_suppression_reprise_par_finish(self):
        ph = Phone("immediat2", drop_deletes=10)
        try:
            rc, out = ph.step("A-m7", "--no-analyze", defer=False)
            self.assertEqual(rc, 22, out)
            self.assertEqual(len(ph.sets()), 1)
            ph.ctl(drop_deletes=0)
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 0, out)
            self.assertEqual(ph.sets(), [])
        finally:
            ph.cleanup()

    def test_discard(self):
        ph = Phone("discard")
        try:
            rc, out = ph.step("A-m7", "--no-analyze")
            self.assertEqual(rc, 0, out)
            run = ph.run_dir("A-m7")
            rc, out = ph.labrun("--discard", run)
            self.assertEqual(rc, 0, out)
            self.assertEqual(ph.sets(), [])
            self.assertFalse(os.path.exists(run + "/PULL_PENDING"))
            self.assertIn("discarded", rjson(run + "/finish.json")["stages"])
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 0, out)
            self.assertIn("aucune étape à terminer", out)
        finally:
            ph.cleanup()

    def test_bench_pull(self):
        ph = Phone("bench")
        try:
            out_dir = ph.root + "/bench"
            p = subprocess.run([BASH, HERE + "/bench-pull.sh", "--serial", SERIAL, "--out", out_dir, "--size", "640x480",
                                "--mib", "4", "--reps", "1"], env=ph.env, capture_output=True, text=True,
                               encoding="utf-8", errors="replace", timeout=900)
            out = p.stdout + p.stderr
            self.assertEqual(p.returncode, 0, out)
            bj = rjson(out_dir + "/bench_pull.json")
            self.assertEqual(sorted(bj["median_mib_s"]), ["external:cat", "external:pull", "internal:cat", "internal:tar"], out)
            self.assertEqual(ph.sets(), [])
            self.assertEqual(glob.glob(out_dir + "/*/bp_*"), [], "copies locales effacées")
        finally:
            ph.cleanup()

    def test_dry_run_et_list(self):
        ph = Phone("dry")
        try:
            rc, out = ph.labrun("--list")
            self.assertEqual(rc, 0, out)
            self.assertIn("A-m7", out)
            rc, out = ph.labrun("--step", "A-m7", "--iso", "100", "--dry-run")
            self.assertEqual(rc, 0, out)
            self.assertIn("pull-capture.sh", out)
            self.assertIn("analyze", out)
            # Constat 7 de la revue : commande de la séance A avec --play, sans DISPLAY_A, à blanc :
            # index lu dans `lab-tx displays` (faux, sans fenêtre) ; rien n'est lancé.
            rc, out = ph.labrun("--step", "A-r1", "--play", "--defer-pull", "--iso", "100", "--dry-run")
            self.assertEqual(rc, 0, out)
            self.assertIn("écran A = index 1", out)
            self.assertIn("--display 1", out)
            self.assertRegex(out, r"--seconds 4[0-9]")
            self.assertEqual(os.listdir(ph.sess), [], "--dry-run n'écrit rien dans la séance")
            self.assertEqual(ph.commands(), "", "--dry-run n'envoie rien au téléphone")
        finally:
            ph.cleanup()


class T9RevueRafaleToujoursSuivie(unittest.TestCase):
    """Constats de la relecture adverse (2026-12-03) : une rafale RÉUSSIE ou partielle sur le
    téléphone n'est jamais invisible pour --finish, --status et --discard."""

    def test_hors_ligne_pendant_la_rafale_puis_reprise(self):
        """Constat 1 : adb hors ligne 4 s en pleine rafale n'est pas un gel de l'application."""
        ph = Phone("horsligne", capture_seconds=4, offline_during_burst=[0.5, 4.0])
        try:
            rc, out = ph.step("A-m7", "--no-analyze")
            self.assertEqual(rc, 0, out)
            self.assertIn("PENDANT la rafale", out)
            self.assertIn("de nouveau joignable", out)
            self.assertNotIn("FIGÉ", out)
            run = ph.run_dir("A-m7")
            self.assertEqual(rjson(run + "/run.json")["pull_state"], "en attente")
            self.assertIn("captured", rjson(run + "/finish.json")["stages"])
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 0, out)
            self.assertEqual(ph.sets(), [])
        finally:
            ph.cleanup()

    def test_hors_ligne_jusqu_au_delai_puis_finish(self):
        """Constat 1 : téléphone injoignable jusqu'au délai : capture « à vérifier », jamais perdue."""
        ph = Phone("horsligne2", capture_seconds=1, offline_during_burst=[0.3, 3600])
        try:
            rc, out = ph.labrun("--step", "A-m7", "--iso", "100", "--frames", "30", "--defer-pull", "--no-analyze",
                                extra_env={"VQ_BURST_LIMIT": "12"})
            self.assertEqual(rc, 20, out)
            self.assertIn("rebrancher le câble USB", out)
            self.assertIn("À VÉRIFIER", out)
            run = ph.run_dir("A-m7")
            rj = rjson(run + "/run.json")
            self.assertTrue(rj["pull_state"].startswith("à vérifier"), rj["pull_state"])
            rc, out = ph.labrun("--status")
            self.assertIn("1 étape(s) à terminer", out)
            rc, out = ph.labrun("--finish", ph.sess)  # toujours injoignable : rien n'est marqué
            self.assertEqual(rc, 20, out)
            self.assertNotIn("capture_absent", rjson(run + "/finish.json")["stages"])
            ph.ctl(_offline_win=None)  # rebranché ; la rafale s'est terminée sur le téléphone
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 0, out)
            self.assertIn("COMPLET sur le téléphone", out)
            self.assertEqual(ph.sets(), [])
            pj = rjson(run + "/capture/" + rj["set"] + "/pull.json")
            self.assertTrue(pj["verified_sha256"])
            self.assertEqual(rjson(run + "/run.json")["pull_state"], "rapatrié, vérifié")
        finally:
            ph.cleanup()

    def test_jeu_partiel_decision_de_l_operateur(self):
        """Constat 2 : verrouillage en pleine rafale avec écriture interrompue (meta.partial.json)."""
        ph = Phone("partiel", freeze_burst=True, capture_seconds=30, abort_on_lock="partial")
        try:
            rc, out = ph.step("A-m7", "--no-analyze")
            self.assertEqual(rc, 20, out)
            run = ph.run_dir("A-m7")
            ph.ctl(locked=False, awake=True)
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 26, out)
            self.assertIn("PARTIELLE", out)
            self.assertEqual(len(ph.sets()), 1, "jeu partiel jamais supprimé sans décision")
            rc, out = ph.labrun("--finish", run, "--accept-partial")
            self.assertIn(rc, (0, 1), out)  # check_run.py : ÉCHEC attendu (jeu partiel)
            self.assertEqual(ph.sets(), [])
            setname = rjson(run + "/run.json")["set"]
            pj = rjson(run + "/capture/" + setname + "/pull.json")
            self.assertTrue(pj["verified_sha256"])
            self.assertFalse(pj["capture_ok"])
            self.assertTrue(os.path.exists(run + "/capture/" + setname + "/meta.partial.json"))
        finally:
            ph.cleanup()

    def test_jeu_ecourte_rapatrie_par_finish(self):
        """Verrouillage en enregistrement (comportement de CaptureEngine.pause()) : jeu complet écourté."""
        ph = Phone("ecourte", freeze_burst=True, capture_seconds=30)
        try:
            rc, out = ph.step("A-m7", "--no-analyze")
            self.assertEqual(rc, 20, out)
            ph.ctl(locked=False, awake=True)
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 0, out)
            self.assertIn("ÉCOURTÉE", out)
            self.assertEqual(ph.sets(), [])
        finally:
            ph.cleanup()

    def test_commande_jamais_executee_etape_close(self):
        """Capture « à vérifier » sans aucun jeu sur le téléphone : étape close (code 1), plus reprise."""
        ph = Phone("absent", fail_match={"lab.CAPTURE": 1})  # envoi de CAPTURE en échec (adb)
        try:
            rc, out = ph.step("A-m7", "--no-analyze")
            self.assertEqual(rc, 20, out)
            self.assertIn("envoi de la commande CAPTURE impossible", out)
            run = ph.run_dir("A-m7")
            self.assertTrue(os.path.exists(run + "/run.json"))
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 1, out)
            self.assertIn("AUCUN jeu", out)
            self.assertIn("capture_absent", rjson(run + "/finish.json")["stages"])
            self.assertEqual(rjson(run + "/run.json")["pull_state"], "aucun jeu enregistré")
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 0, out)
            self.assertIn("aucune étape à terminer", out)
            rc, out = ph.step("A-m7", "--no-analyze", "--suffix", "bis")  # refaite
            self.assertEqual(rc, 0, out)
        finally:
            ph.cleanup()

    def test_discard_puis_finish_codes(self):
        """Constat 4 : une étape abandonnée n'est jamais reprise par --finish --codes / --offload."""
        ph = Phone("discard2")
        try:
            for s in ("A-m7", "A-m6"):
                rc, out = ph.step(s, "--no-analyze")
                self.assertEqual(rc, 0, out)
            run = ph.run_dir("A-m7")
            rc, out = ph.labrun("--discard", run)
            self.assertEqual(rc, 0, out)
            for _ in range(2):
                rc, out = ph.labrun("--finish", ph.sess, "--codes", "--no-analyze")
                self.assertEqual(rc, 0, out)
                self.assertNotIn("--finish A-m7 ", out)
            self.assertEqual(rjson(run + "/run.json")["pull_state"], "abandonné")
            rc, out = ph.labrun("--finish", run)
            self.assertEqual(rc, 0, out)
            self.assertIn("étape CLOSE", out)
            self.assertEqual(rjson(run + "/run.json")["pull_state"], "abandonné")
            rc, out = ph.labrun("--discard", run)
            self.assertEqual(rc, 0, out)
            self.assertIn("déjà close", out)
        finally:
            ph.cleanup()

    def test_liste_illisible_jamais_prise_pour_absence(self):
        """Constat 9 : un adb en échec pendant le contrôle de suppression ne vaut pas « déjà supprimé »."""
        ph = Phone("listefail")
        try:
            rc, out = ph.step("A-m7", "--no-analyze")
            self.assertEqual(rc, 0, out)
            run = ph.run_dir("A-m7")
            # 1er appel (place sur le PC) servi ; 2e (contrôle avant suppression) en échec.
            ph.ctl(fail_match={"stat -c \"%n %s\" *; echo __FIN__": [1, 1]})
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 22, out)
            self.assertIn("illisible", out)
            self.assertEqual(len(ph.sets()), 1)
            st = rjson(run + "/finish.json")["stages"]
            self.assertNotIn("phone_deleted", st)
            self.assertIn("phone_delete_pending", st)
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 0, out)
            self.assertEqual(ph.sets(), [])
        finally:
            ph.cleanup()

    def test_multires_interrompu_refait(self):
        """Constat 8 : rejeux multires, étape distincte de finish.json, refaits s'ils manquent."""
        ph = Phone("multires")
        try:
            rc, out = ph.step("A-m6", "--multires", "2")
            self.assertEqual(rc, 0, out)
            run = ph.run_dir("A-m6")
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertNotIn(rc, (20, 21, 22), out)
            fin = rjson(run + "/finish.json")
            if "multires" not in fin["stages"]:
                self.skipTest("vqlab multires en échec sur ce petit jeu : " + out[-400:])
            # Interruption simulée APRÈS l'analyse, pendant le rejeu.
            shutil.rmtree(run + "/multires")
            fin["stages"].pop("multires")
            wjson(run + "/finish.json", fin)
            rc, out = ph.labrun("--status")
            self.assertIn("1 étape(s) à terminer", out)
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertNotIn(rc, (20, 21, 22), out)
            self.assertIn("analyse déjà faite", out)
            self.assertIn("rejeux multires (2) absents ou interrompus : refaits", out)
            self.assertTrue(os.path.isdir(run + "/multires"))
            self.assertIn("multires", rjson(run + "/finish.json")["stages"])
        finally:
            ph.cleanup()


class T10PlayFauxEmetteur(unittest.TestCase):
    """Chemin --play de bout en bout avec un FAUX lab-tx (fakephone/fake_labtx.py, AUCUNE fenêtre)."""

    def play(self, ph, *args, **env):
        e = {"FAKE_TX_PLAY": "1"}
        e.update({k: str(v) for k, v in env.items()})
        return ph.labrun("--step", "A-m7", "--iso", "100", "--frames", "30", "--play", "--defer-pull", "--no-analyze",
                         *args, extra_env=e)

    def test_signe_d_affichage_couvert(self):
        ph = Phone("play-signe", capture_seconds=2.5)
        try:
            rc, out = self.play(ph, FAKE_TX_MODE="new", FAKE_TX_START=3)
            self.assertEqual(rc, 0, out)
            self.assertIn("affichage constaté", out)
            run = ph.run_dir("A-m7")
            self.assertEqual(rjson(run + "/tx_check.json")["verdict"], "COUVERT", out)
            rj = rjson(run + "/run.json")
            self.assertEqual((rj["tx_wait"], rj["tx_check"], rj["pull_state"]), ("signe", "COUVERT", "en attente"))
        finally:
            ph.cleanup()

    def test_emetteur_en_retard_code_23(self):
        """Journal tamponné (lab-tx de la séance 1) et émetteur à 11 s > --tx-delay 6 : NON COUVERT."""
        ph = Phone("play-retard", capture_seconds=2.5)
        try:
            rc, out = self.play(ph, FAKE_TX_MODE="old", FAKE_TX_START=11)
            self.assertEqual(rc, 23, out)
            run = ph.run_dir("A-m7")
            self.assertEqual(rjson(run + "/tx_check.json")["verdict"], "NON COUVERT", out)
            self.assertTrue(os.path.exists(run + "/PULL_PENDING"))
            self.assertIn("tx_not_covered", rjson(run + "/finish.json")["stages"])
            self.assertIn("--tx-delay 9", out)
        finally:
            ph.cleanup()

    def test_tx_margin_allonge_l_attente_apres_le_signe(self):
        """Constat 6 : --tx-margin agit avec un lab-tx qui donne le signe (--tx-delay n'y agit plus)."""
        ph = Phone("play-marge", capture_seconds=2.5)
        try:
            rc, out = self.play(ph, "--tx-margin", "2", FAKE_TX_MODE="new", FAKE_TX_START=2)
            self.assertEqual(rc, 0, out)
            self.assertIn("+ 2 s de marge", out)
            tc = rjson(ph.run_dir("A-m7") + "/tx_check.json")
            self.assertGreater(tc["avance_s"], 2.0, tc)
            self.assertEqual(rjson(ph.run_dir("A-m7") + "/run.json")["tx_margin_s"], 2.0)
        finally:
            ph.cleanup()

    def test_emetteur_qui_n_affiche_rien(self):
        ph = Phone("play-rien")
        try:
            rc, out = self.play(ph, "--tx-max", "3", FAKE_TX_MODE="new", FAKE_TX_NOSHOW=1)
            self.assertNotEqual(rc, 0, out)
            self.assertNotIn("CAPTURE", ph.commands(), "aucune capture sans affichage")
        finally:
            ph.cleanup()

    def test_emetteur_lent_a_s_arreter_borne(self):
        """Constat 3 : run.json consigné dès la rafale ; lab-tx bloqué arrêté après --seconds + délai."""
        ph = Phone("play-lent", capture_seconds=2.5)
        try:
            t0 = time.time()
            rc, out = self.play(ph, FAKE_TX_MODE="new", FAKE_TX_START=2, FAKE_TX_OVERRUN=600, VQ_TX_GRACE=3)
            self.assertEqual(rc, 0, out)
            self.assertIn("ARRÊTÉ (kill)", out)
            self.assertLess(time.time() - t0, 120)
            self.assertTrue(os.path.exists(ph.run_dir("A-m7") + "/PULL_PENDING"))
        finally:
            ph.cleanup()

    def test_interruption_pendant_l_attente_de_lab_tx(self):
        """Constat 3 : lab-run.sh tué après la rafale, lab-tx encore en marche : le jeu reste suivi."""
        ph = Phone("play-tue", capture_seconds=2.5)
        try:
            env = dict(ph.env)
            env.update({"FAKE_TX_PLAY": "1", "FAKE_TX_MODE": "new", "FAKE_TX_START": "2"})
            p = subprocess.Popen([BASH, LABRUN, "--session", ph.sess, "--serial", SERIAL, "--step", "A-m7", "--iso", "100",
                                  "--frames", "30", "--play", "--defer-pull", "--no-analyze", "--tx-tail", "40"],
                                 env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            run = ph.run_dir("A-m7")
            t0 = time.time()
            while time.time() - t0 < 90 and not ph.sets():
                time.sleep(0.3)
            time.sleep(3)
            sets = ph.sets()
            self.assertEqual(len(sets), 1)
            self.assertTrue(os.path.exists(run + "/run.json"))
            self.assertTrue(os.path.exists(run + "/PULL_PENDING"))
            p.kill()
            p.wait()
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 0, out)
            self.assertEqual(ph.sets(), [])
            self.assertTrue(rjson(run + "/capture/" + sets[0] + "/pull.json")["verified_sha256"])
        finally:
            ph.cleanup()


CADRAGE_PY = HERE + "/seance1/cadrage.py"
# Cadrages SIMULÉS (fake_phone.py, état « view » : géométrie du canal typical de vq-sim). Échelle en
# 1920 × 1080 = occupation × min(1920 / 3200, 1080 / 2000) = occupation × 0,54.
VIEW_DROITE = {"rotation_deg": 0, "yaw_deg": 0, "pitch_deg": 0, "offset_x_px": 0, "offset_y_px": 0}
VIEW_BON = dict(VIEW_DROITE, occupancy=0.95)           # 0,513 en 1080p = 1,026 en 4K : dans la cible
VIEW_TROP_PRES = dict(VIEW_DROITE, occupancy=1.0)      # 0,540 = 1,080 en 4K : au-dessus de 1,05
VIEW_COIN = dict(VIEW_DROITE, occupancy=0.93, yaw_deg=8, offset_y_px=30)  # marqueur bas-droit hors champ


class T11CadrageEtGardeFous(unittest.TestCase):
    """Leçons du 2026-12-03 : cadrage rapide (--cadrage), garde-fou des rafales non rapatriées
    (--max-unpulled-gib, code 27) et compte à rebours (--countdown). Faux téléphone, cadrages
    SIMULÉS : aucune mesure physique."""

    def cadrage(self, ph, *args, **env):
        rc, out = ph.labrun("--cadrage", *args, extra_env=env)
        runs = [d for d in os.listdir(ph.sess) if d.startswith("A-reglage-cadrage-")]
        self.assertEqual(len(runs), 1, out)
        return rc, out, ph.run_dir(runs[0])

    def consigne(self, out):
        lines = [ln for ln in out.splitlines() if ln.startswith("CONSIGNE : ")]
        self.assertEqual(len(lines), 1, out)
        self.assertEqual(out.rstrip().splitlines()[-1], lines[0], "la consigne est la dernière ligne")
        return lines[0]

    def test_cadrage_bon(self):
        ph = Phone("cadrage-bon", view=VIEW_BON)
        try:
            rc, out, run = self.cadrage(ph)
            self.assertEqual(rc, 0, out)
            c = self.consigne(out)
            self.assertTrue(c.startswith("CONSIGNE : bon"), c)
            cj = rjson(run + "/cadrage.json")
            self.assertEqual(cj["verdict"], "bon")
            self.assertAlmostEqual(cj["echelle_cible_taille"], 1.026, delta=0.01)
            self.assertEqual((cj["dimension_limitante"], cj["capture"]), ("hauteur", "1920x1080"))
            self.assertIn("SIMULATION", cj["nature"])
            rj = rjson(run + "/run.json")
            self.assertEqual((rj["frames"], rj["size"], rj["step"], rj["deferred_pull"]), (32, "1920x1080", "A-reglage", False))
            self.assertEqual(rj["cadrage"], {"target_size": "3840x2160", "distance_cm": 32.0})
            self.assertEqual(ph.sets(), [], "jeu de cadrage rapatrié puis supprimé du téléphone")
            self.assertNotIn("== A-reglage :", out, "check.txt n'est pas affiché en mode cadrage")
            self.assertTrue(os.path.exists(run + "/check.txt"))
        finally:
            ph.cleanup()

    def test_cadrage_rapprochez(self):
        ph = Phone("cadrage-loin")  # canal typical : occupation 0,85 → 0,457 en 1080p (0,914 en 4K)
        try:
            rc, out, run = self.cadrage(ph)
            self.assertEqual(rc, 28, out)
            c = self.consigne(out)
            self.assertRegex(c, r"rapprochez le téléphone de l'écran d'environ 3,5 cm")
            self.assertIn("ESTIMATION : distance actuelle supposée 32 cm", c)
            # Même analyse, autre distance supposée : estimation proportionnelle (7 cm pour 64 cm).
            p = subprocess.run([sys.executable, "-I", "-B", "-X", "utf8", CADRAGE_PY, run, "--distance-cm", "64"],
                               capture_output=True, text=True, encoding="utf-8")
            self.assertEqual(p.returncode, 1, p.stdout)
            self.assertIn("d'environ 7 cm", p.stdout)
        finally:
            ph.cleanup()

    def test_cadrage_eloignez(self):
        ph = Phone("cadrage-pres", view=VIEW_TROP_PRES)
        try:
            rc, out, run = self.cadrage(ph)
            self.assertEqual(rc, 28, out)
            c = self.consigne(out)
            self.assertRegex(c, r"éloignez le téléphone de l'écran d'environ 1,5 cm")
            self.assertEqual(rjson(run + "/cadrage.json")["verdict"], "trop près")
        finally:
            ph.cleanup()

    def test_cadrage_marqueur_coupe(self):
        ph = Phone("cadrage-coin", view=VIEW_COIN)
        try:
            rc, out, run = self.cadrage(ph)
            self.assertEqual(rc, 28, out)
            c = self.consigne(out)
            self.assertIn("marqueur coupé en bas à droite", c)
            self.assertIn("décalez le téléphone vers le bas et vers la droite", c)
            self.assertEqual(rjson(run + "/cadrage.json")["marqueurs_vus"]["bas-droit"], 0)
        finally:
            ph.cleanup()

    def test_cadrage_refus_des_options_incompatibles(self):
        ph = Phone("cadrage-opts")
        try:
            for extra in (["--defer-pull"], ["--codes"], ["--step", "A-r1"], ["--target-size", "800x600"]):
                rc, out = ph.labrun("--cadrage", *extra)
                self.assertEqual(rc, 1, (extra, out))
            self.assertEqual(os.listdir(ph.sess), [])
            self.assertNotIn("CAPTURE", ph.commands())
            # Séance neuve : --status rappelle quand même le volume non rapatrié (suivi seul, téléphone non relu).
            rc, out = ph.labrun("--status")
            self.assertEqual(rc, 0, out)
            self.assertIn("aucune étape (run.json)", out)
            self.assertIn("téléphone : 0.00 Gio de rafales non rapatriées d'après le suivi (0 étape(s))", out)
            self.assertIn("téléphone non relu", out)
            # À blanc : la commande de cadrage est affichée, rien n'est envoyé.
            rc, out = ph.labrun("--cadrage", "--play", "--dry-run")
            self.assertEqual(rc, 0, out)
            self.assertIn("cadrage.py", out)
            self.assertIn("--es frames 32", out)
            self.assertNotIn("CAPTURE", ph.commands())
            # Cible 4:3 : capture 4:3 de la ligne A-r0b (32 images), jugée pour 4080 × 3060.
            rc, out = ph.labrun("--cadrage", "--target-size", "4080x3060", "--play", "--dry-run")
            self.assertEqual(rc, 0, out)
            self.assertIn("== étape A-r0b", out)
            self.assertIn("capture 4080x3060", out)
            self.assertIn("--target-size 4080x3060", out)
            self.assertNotIn("CAPTURE", ph.commands())
        finally:
            ph.cleanup()

    def test_garde_fou_rafales_non_rapatriees(self):
        ph = Phone("gardefou")
        try:
            rc, out = ph.step("A-m7", "--no-analyze", "--max-unpulled-gib", "0.03")  # 15,6 Mo ≤ 32,2 Mo
            self.assertEqual(rc, 0, out)
            cap0 = ph.state()["cap_bytes"]
            # 15,6 Mo non rapatriés + 27,6 Mo prévus (A-m6, 30 images 1280 × 720) > 0,03 Gio : refus.
            rc, out = ph.step("A-m6", "--no-analyze", "--max-unpulled-gib", "0.03")
            self.assertEqual(rc, 27, out)
            self.assertIn("RAFALES NON RAPATRIÉES", out)
            self.assertIn("--finish", out)
            self.assertIn("--allow-unpulled", out)
            self.assertFalse(os.path.exists(ph.run_dir("A-m6")), "rien n'est créé ni filmé")
            self.assertEqual(ph.commands().count("lab.CAPTURE"), 1)
            self.assertEqual(ph.state()["cap_bytes"], cap0, "plafond non touché avant le refus")
            # --status : rappel (volume du suivi : 0,01 Gio prévus pour A-m7, au-delà de 80 % du seuil).
            rc, out = ph.labrun("--status", "--max-unpulled-gib", "0.012")
            self.assertIn("Gio de rafales non rapatriées d'après le suivi (1 étape(s))", out)
            self.assertIn("RAPPEL", out)
            self.assertIn("code 27", out)
            self.assertIn("dernier relevé de status.json", out)
            # Variable d'environnement : même seuil.
            rc, out = ph.labrun("--step", "A-m6", "--iso", "100", "--frames", "30", "--defer-pull", "--no-analyze",
                                extra_env={"VQ_MAX_UNPULLED_GIB": "0.03"})
            self.assertEqual(rc, 27, out)
            # Décision contraire explicite : la rafale part, la décision est consignée.
            used0 = sum(os.path.getsize(f) for f in glob.glob(ph.phone + "/data/files/captures/*/*"))
            self.assertGreater(used0, 960 * 540 * 30)
            rc, out = ph.step("A-m6", "--no-analyze", "--max-unpulled-gib", "0.03", "--allow-unpulled")
            self.assertEqual(rc, 0, out)
            self.assertIn("ATTENTION (--allow-unpulled", out)
            rj = rjson(ph.run_dir("A-m6") + "/run.json")
            self.assertTrue(rj["unpulled_override"])
            self.assertEqual(rj["phone_used_bytes_before"], used0)
            self.assertEqual(rj["max_unpulled_gib"], 0.03)
            # Après --finish, le téléphone est vidé : la même rafale passe sans décision.
            rc, out = ph.labrun("--finish", ph.sess, "--no-analyze")
            self.assertEqual(rc, 0, out)
            self.assertEqual(ph.sets(), [])
            rc, out = ph.step("A-m6", "--no-analyze", "--max-unpulled-gib", "0.03", "--suffix", "bis")
            self.assertEqual(rc, 0, out)
            self.assertFalse(rjson(ph.run_dir("A-m6-bis") + "/run.json")["unpulled_override"])
        finally:
            ph.cleanup()

    def test_compte_a_rebours_avant_l_emetteur(self):
        ph = Phone("decompte", capture_seconds=2.5)
        try:
            t0 = time.time()
            # « 08 » : lu en base 10 (l'arithmétique de bash le prendrait pour de l'octal invalide).
            rc, out = ph.labrun("--step", "A-m7", "--iso", "100", "--frames", "30", "--play", "--defer-pull",
                                "--no-analyze", "--countdown", "08",
                                extra_env={"FAKE_TX_PLAY": "1", "FAKE_TX_MODE": "new", "FAKE_TX_START": "2",
                                           "VQ_COUNTDOWN_TICK": "0.4"})
            self.assertEqual(rc, 0, out)
            self.assertGreaterEqual(time.time() - t0, 3.2)
            i = [out.index(s) for s in ("COMPTE À REBOURS", "rafale dans 8 s", "… 8", "… 2", "… 1", "PARTEZ",
                                        "émetteur : lab-tx PLEIN ÉCRAN", "DONE_OK")]
            self.assertEqual(i, sorted(i), out)
            self.assertEqual(rjson(ph.run_dir("A-m7") + "/run.json")["countdown_s"], 8)
            rc, out = ph.labrun("--step", "A-m7", "--countdown", "500")
            self.assertEqual(rc, 1, out)
            self.assertIn("--countdown", out)
        finally:
            ph.cleanup()

    def test_compte_a_rebours_interrompu_rien_n_est_envoye(self):
        """Vrai Ctrl-C (SIGINT envoyé par le kill de MSYS au bash de lab-run.sh, comme le terminal) :
        le piège du décompte efface l'inventaire des écrans et sort en 130 ; puis lab-run.sh tué
        brutalement (sans piège) : rien d'envoyé non plus."""
        ph = Phone("decompte-ctrlc")
        try:
            args = ["--session", ph.sess, "--serial", SERIAL, "--step", "A-m7", "--iso", "100", "--frames", "30",
                    "--defer-pull", "--no-analyze", "--countdown", "60"]
            # « exec » : le bash de lab-run.sh garde le numéro de processus MSYS imprimé.
            p = subprocess.Popen([BASH, "-c", 'echo "MSYSPID $$"; exec bash "$@"', "bash", LABRUN, *args],
                                 env=ph.env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            pid = p.stdout.readline().decode("utf-8", "replace").split()[1]
            seen = b""
            t0 = time.time()
            while b"COMPTE" not in seen and time.time() - t0 < 120:
                seen += p.stdout.readline()
            self.assertIn("COMPTE À REBOURS", seen.decode("utf-8", "replace"))
            self.assertTrue(glob.glob(ph.sess + "/.displays-*.json"), "inventaire des écrans lu avant le décompte")
            rc, out = ph.bash(f"kill -INT {pid}")
            self.assertEqual(rc, 0, out)
            rest = p.communicate(timeout=60)[0].decode("utf-8", "replace")
            self.assertEqual(p.returncode, 130, rest)
            self.assertIn("compte à rebours interrompu", rest)
            self.assertNotIn("PARTEZ", rest)
            self.assertEqual(glob.glob(ph.sess + "/.displays-*.json"), [], "inventaire effacé à l'interruption")
            self.assertNotIn("CAPTURE", ph.commands())
            self.assertFalse(os.path.exists(ph.run_dir("A-m7")), "aucun dossier d'étape pendant le décompte")
            self.assertEqual(ph.sets(), [])
            # lab-run.sh tué sans piège (TerminateProcess) : toujours rien d'envoyé.
            p = subprocess.Popen([BASH, LABRUN, *args], env=ph.env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            seen = b""
            t0 = time.time()
            while b"COMPTE" not in seen and time.time() - t0 < 120:
                seen += p.stdout.readline()
            p.kill()
            p.wait()
            p.stdout.close()
            self.assertNotIn("CAPTURE", ph.commands())
            self.assertFalse(os.path.exists(ph.run_dir("A-m7")))
            self.assertEqual(ph.sets(), [])
        finally:
            ph.cleanup()

    def test_cadrage_garde_fou_et_etape_en_erreur(self):
        """--cadrage : sa propre capture n'est pas comptée par le garde-fou (rapatriée et supprimée
        aussitôt), le volume déjà présent l'arrête ; étape en erreur (suppression non faite, code 22) :
        l'avertissement précède la consigne, qui reste la dernière ligne."""
        ph = Phone("cadrage-garde")
        try:
            rc, out = ph.step("A-m7", "--no-analyze")             # 15,6 Mo laissés sur le téléphone
            self.assertEqual(rc, 0, out)
            # Déjà 15,6 Mo > 0,01 Gio (10,7 Mo) : refus, rien de filmé.
            rc, out = ph.labrun("--cadrage", "--max-unpulled-gib", "0.01")
            self.assertEqual(rc, 27, out)
            self.assertIn("cadrage : capture non comptée", out)
            self.assertEqual([d for d in os.listdir(ph.sess) if "cadrage" in d], [])
            # 15,6 Mo + 66,4 Mo de cadrage > 0,03 Gio (32,2 Mo), mais 15,6 Mo seuls ≤ 0,03 Gio : accepté.
            ph.ctl(drop_deletes=10)
            rc, out, run = self.cadrage(ph, "--max-unpulled-gib", "0.03")
            c = self.consigne(out)
            self.assertIn("rapprochez", c)
            self.assertEqual(rc, 22, out)
            w = out.index("étape en erreur (code 22")
            self.assertLess(w, out.index("CONSIGNE : "), "avertissement avant la consigne")
            self.assertFalse(rjson(run + "/run.json")["unpulled_override"])
        finally:
            ph.cleanup()


class T12CadrageSortiesFabriquees(unittest.TestCase):
    """seance1/cadrage.py seul, sur des sorties de `vqlab analyze` FABRIQUÉES (frames.csv, report.json,
    check.json, run.json ; colonnes et remarques d'analyze.rs) : cas qu'un cadrage simulé par vq-sim
    ne produit pas (recalages rejetés, faux marqueur écarté), écran non localisé, verrouillage
    insuffisant, 4:3, exposition. Rapide : ni faux téléphone ni vqlab."""

    REJ = "recalage rejeté (résidu 85.3 px écran > 12)"
    DROP2 = "faux marqueur 2 écarté (résidu sur 4 marqueurs 74.1 px écran)"

    def make(self, rows, size="1920x1080", facts=None):
        """rows : (verrouillée, masque, échelle, remarque) par image."""
        d = tempfile.mkdtemp(prefix="cadrage-u-", dir=WORK).replace("\\", "/")
        os.makedirs(d + "/analyse")
        wjson(d + "/run.json", {"size": size, "screen_wh": "3200x2000", "mode": "capture"})
        wjson(d + "/analyse/report.json", {"frames_analyzed": len(rows),
                                           "frames_locked": sum(1 for r in rows if r[0])})
        with open(d + "/analyse/frames.csv", "w", encoding="utf-8", newline="\n") as fh:
            fh.write("index,locked,markers,rms_px,scale,note\n")
            for i, (lk, m, s, nt) in enumerate(rows):
                fh.write(f"{i},{int(lk)},{m},{1.7 if lk else 0},{s},{nt}\n")
        loc = [r[2] for r in rows if r[0]]
        f = {"nature": "TEST (sorties fabriquées)", "ramp_white_y": 200.0, "ramp_black_y": 12.0, "iso_median": 110,
             "exposure_ns_median": 8000000, "focus_distance_median_dpt": 2.04}
        if loc:
            f["sensor_px_per_screen_px"] = sorted(loc)[len(loc) // 2]
        f.update(facts or {})
        wjson(d + "/check.json", {"verdict": "OK", "facts": {k: v for k, v in f.items() if v is not None}})
        return d

    def run_cadrage(self, d, *args):
        p = subprocess.run([sys.executable, "-I", "-B", "-X", "utf8", CADRAGE_PY, d, *args],
                           capture_output=True, text=True, encoding="utf-8")
        last = p.stdout.rstrip().splitlines()[-1]
        self.assertTrue(last.startswith("CONSIGNE : "), p.stdout + p.stderr)
        return p.returncode, last, rjson(d + "/cadrage.json")

    def test_ecran_non_localise(self):
        d = self.make([(1, 15, 0.513, "")] * 2 + [(0, 0, 0, "écran non localisé")] * 8)
        rc, c, cj = self.run_cadrage(d)
        self.assertEqual((rc, cj["verdict"]), (1, "non localisé"))
        self.assertIn("écran non localisé sur 8 image(s) sur 10", c)
        self.assertIn("éloignez un peu le téléphone", c)
        d = self.make([])
        rc, c, cj = self.run_cadrage(d)
        self.assertEqual((rc, cj["verdict"]), (1, "non localisé"))

    def test_verrouillage_insuffisant(self):
        d = self.make([(1, 15, 0.513, "")] * 17 + [(0, 0, 0, "écran non localisé")] * 3)
        rc, c, cj = self.run_cadrage(d)
        self.assertEqual((rc, cj["verdict"]), (1, "verrouillage insuffisant"))
        self.assertIn("17 image(s) verrouillée(s) sur 20 : reflets, flou", c)

    def test_recalages_rejetes_ne_comptent_pas_comme_localises(self):
        """Constat du correcteur : un marqueur hors champ, la détection permissive prend un motif de
        données pour lui, le recalage est rejeté. Le masque de ces images (4 marqueurs) ne doit pas
        faire croire à un écran localisé (avant : « distance bonne, mais … reflets, flou »)."""
        d = self.make([(1, 15, 0.513, "")] * 4 + [(0, 15, 0.61, self.REJ)] * 16)
        rc, c, cj = self.run_cadrage(d)
        self.assertEqual((rc, cj["verdict"]), (1, "marqueur coupé"))
        self.assertIn("marqueur coupé, lequel : inconnu - recalage rejeté sur 16 image(s) sur 20", c)
        self.assertNotIn("reflets", c)
        self.assertEqual(cj["images_recalage_rejete"], 16)
        self.assertEqual(cj["marqueurs_vus"]["bas-droit"], 4, "images verrouillées seulement")

    def test_faux_marqueur_ecarte_designe_le_marqueur_coupe(self):
        # Verrouillées après avoir écarté le faux marqueur 2 (bas-droit) : masque 0b1011 = 11.
        d = self.make([(1, 11, 0.52, self.DROP2)] * 10 + [(1, 15, 0.52, "")] * 4 + [(0, 15, 0.6, self.REJ)] * 6)
        rc, c, cj = self.run_cadrage(d)
        self.assertEqual((rc, cj["verdict"]), (1, "marqueur coupé"))
        self.assertIn("marqueur coupé en bas à droite (bas-droit absent de 10 image(s) verrouillée(s) sur 14 ; "
                      "6 autre(s) au recalage rejeté)", c)
        self.assertIn("décalez le téléphone vers le bas et vers la droite", c)
        self.assertEqual(cj["faux_marqueurs_ecartes"], {"bas-droit": 10})

    def test_marqueur_au_bord(self):
        d = self.make([(1, 15, 0.513, "")] * 18 + [(0, 15, 0.6, self.REJ)] * 2)
        rc, c, cj = self.run_cadrage(d)
        self.assertEqual((rc, cj["verdict"]), (1, "marqueur au bord"))
        self.assertIn("recalage rejeté sur 2 image(s) sur 20", c)

    def test_quatre_tiers(self):
        # Capture 4080 × 3060, cible 4:3 : la LARGEUR limite, cible 1,18 à 1,24, sans conversion.
        d = self.make([(1, 15, 1.21, "")] * 32, size="4080x3060")
        rc, c, cj = self.run_cadrage(d, "--target-size", "4080x3060")
        self.assertEqual((rc, cj["verdict"]), (0, "bon"), c)
        self.assertEqual((cj["dimension_limitante"], cj["conversion"]), ("largeur", 1.0))
        self.assertEqual(cj["cible"], [1.1806, 1.2396])
        self.assertAlmostEqual(cj["occupation_largeur_pct"], 94.9, delta=0.05)
        # Capture 16:9 jugée pour une cible 4:3 : conversion par le rapport MESURÉ 1,071, signalée.
        d = self.make([(1, 15, 0.52, "")] * 32)
        rc, c, cj = self.run_cadrage(d, "--target-size", "4080x3060")
        self.assertEqual((rc, cj["verdict"]), (1, "trop loin"))
        self.assertAlmostEqual(cj["echelle_cible_taille"], 0.52 * 2 * 1.071, delta=0.001)
        self.assertTrue(any("1.071" in m for m in cj["manques"]), cj["manques"])

    def test_alerte_exposition(self):
        d = self.make([(1, 15, 0.513, "")] * 32, facts={"ramp_white_y": 252.4})
        rc, c, cj = self.run_cadrage(d)
        self.assertEqual((rc, cj["verdict"]), (0, "bon"), "le cadrage reste bon")
        self.assertIn("ALERTE exposition : blanc écrêté (Y(255) = 252,4 ≥ 250) : baisser l'ISO", c)
        d = self.make([(1, 15, 0.513, "")] * 32, facts={"ramp_white_y": 70.0})
        rc, c, cj = self.run_cadrage(d)
        self.assertIn("ALERTE exposition : dynamique noir → blanc 58,0 < 80", c)
        d = self.make([(1, 15, 0.513, "")] * 32, facts={"ramp_white_y": None, "ramp_black_y": None})
        rc, c, cj = self.run_cadrage(d)
        self.assertEqual(rc, 0)
        self.assertNotIn("ALERTE", c)
        self.assertTrue(any("exposition non mesurée" in m for m in cj["manques"]))


REAL_FF1_TXLOG = os.path.join(os.path.dirname(os.path.dirname(LAB)), "research", "reports", "data", "ff1_L5", "txlog_extrait_paced_c3_t8.jsonl")


class T13TxcheckFF1(unittest.TestCase):
    """sessiontool.py txcheck sur des journaux `vorqalux-ff1-txlog-1` SYNTHÉTIQUES (champs du journal réel
    de vorqalux-tx, lot L5 : start, first_present, une ligne state par état présenté, end) : couverture,
    états prolongés, cadence d'états, ancres d'horloge, journaux incomplets. Aucune mesure."""
    U0 = 1_800_000_000_000_000_000   # temps Unix du PC (ns)
    T0 = 5_000_000_000_000           # instant du journal (ns QPC) correspondant à U0

    def make(self, d, lead_s, burst_s, tail_s, hold=8, prolong_every=0, gap_at=None, gap_s=0.0, end=True,
             error=None, anchor="clock", nature="ecran", drop_seq=(), samples=True):
        def tq(pc_ns):
            return self.T0 + (int(pc_ns) - self.U0)

        period = 1e9 / 120
        f0 = self.U0 + 10 * 10**9
        f1 = f0 + int(burst_s * 1e9)
        p0, p_end = f0 - int(lead_s * 1e9), f1 + 8_000_000 + int(tail_s * 1e9)
        ref = p0 - 10**9
        start = {"type": "start", "format": "vorqalux-ff1-txlog-1", "nature": nature, "hold": hold, "refresh_hz": 120.0,
                 "nominal_states_per_s": 120 / hold, "t_ns_ref": tq(ref),
                 "utc_ref": (time.strftime("%Y-%m-%dT%H:%M:%S", time.gmtime(ref // 10**9))
                             + f".{(ref // 10**6) % 1000:03d}Z") if anchor == "utc" else None,
                 "emission": {"file_sha256": "ab" * 32, "format": {"code": 3}}}
        fp = {"type": "first_present", "present": 0, "t_acquired_ns": tq(p0), "t_presented_ns": tq(p0) + 200_000, "seq": 0}
        if anchor == "fp":
            fp["unix_ms"] = (p0 + 200_000) // 10**6
        recs, t, seq, prol, n_states = [start, fp], float(p0), 0, 0, 0
        while t < p_end:
            n = 2 * hold if prolong_every and seq % prolong_every == prolong_every - 1 else hold
            if gap_at is not None and f0 + gap_at * 1e9 <= t < f0 + (gap_at + gap_s) * 1e9:
                t = f0 + (gap_at + gap_s) * 1e9   # émetteur gelé : aucune présentation pendant gap_s
            tl = t + (n - 1) * period
            if seq not in drop_seq:
                recs.append({"type": "state", "seq": seq, "counter": 7 + seq, "hold": hold, "presents": n,
                             "prolonged": n > hold, "prolonged_uncertain": False, "truncated": False,
                             "t_first_ns": tq(t), "t_last_ns": tq(tl)})
            prol += int(n > hold)
            n_states += 1
            t, seq = tl + period, seq + 1
        if end:
            recs.append({"type": "end", "stopped_by": "durée de 46 s atteinte", "error": error,
                         "presents": {"states_prolonged": prol, "prolonged_ratio": prol / n_states}})
        with open(d + "/tx_log.jsonl", "w", encoding="utf-8") as fh:
            fh.write("\n".join(json.dumps(r) for r in recs) + "\n")
        boot = lambda pc: pc - self.U0 + 1000 * 10**9  # horloge du téléphone (elapsedRealtime)
        with open(d + "/frames.jsonl", "w", encoding="utf-8") as fh:
            for k in range(int(burst_s * 30) + 1):
                fh.write(json.dumps({"index": k, "sensor_timestamp_ns": boot(f0 + k * 33_333_333),
                                     "exposure_ns": 8_000_000}) + "\n")
        pc = self.U0 + 80 * 10**9
        wjson(d + "/clock.json", {
            "phone_samples": [{"pc_before_ns": pc, "pc_after_ns": pc + 20_000_000,
                               "uptime": f"{boot(pc + 10_000_000) / 1e9:.2f} 1.0"}] if samples else [],
            "status_elapsed_ms": boot(pc) // 10**6, "status_pc_ns": pc + 30_000_000,
            # QPC à 10 MHz : instant du journal = qpc × 10⁹ / fréquence (win32::qpc_ns).
            "qpc_anchor": {"qpc": tq(pc) // 100, "qpc_frequency": 10_000_000, "unix_ns": pc, "uncertainty_ns": 1000}
            if anchor == "clock" else {}})

    def txcheck(self, d):
        p = subprocess.run([sys.executable, "-I", "-B", "-X", "utf8", ST, "txcheck", "--txlog", d + "/tx_log.jsonl",
                            "--frames", d + "/frames.jsonl", "--clock", d + "/clock.json", "--out", d + "/tx_check.json"],
                           capture_output=True, text=True, encoding="utf-8")
        return p.returncode, rjson(d + "/tx_check.json")

    def setUp(self):
        os.makedirs(WORK, exist_ok=True)
        self.d = tempfile.mkdtemp(prefix="txff1-", dir=WORK)

    def tearDown(self):
        shutil.rmtree(self.d, ignore_errors=True)

    def test_couvert_cadence_et_ancre_qpc(self):
        self.make(self.d, 2.0, 31.0, 4.0)
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (0, "COUVERT"), tc)
        self.assertEqual(tc["journal"], "vorqalux-ff1-txlog-1")
        self.assertEqual(tc["ancre"], "clock.json (QPC du PC)")
        self.assertAlmostEqual(tc["avance_s"], 2.0, delta=0.05)
        self.assertAlmostEqual(tc["cadence_etats_mesuree"], 15.0, delta=0.05)
        self.assertEqual((tc["etats_prolonges_rafale"], tc["part_prolongee_rafale"]), (0, 0.0))
        self.assertGreaterEqual(tc["etats_rafale"], 465)
        self.assertLess(tc["trou_max_ms"], 9.0)

    def test_tenue_6_et_etats_prolonges_comptes(self):
        self.make(self.d, 2.0, 20.0, 4.0, hold=6, prolong_every=10)
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (0, "COUVERT"), tc)   # un état prolongé reste affiché : couvert
        self.assertAlmostEqual(tc["part_prolongee_rafale"], 0.1, delta=0.01)
        self.assertAlmostEqual(tc["cadence_etats_mesuree"], 20.0 / 1.1, delta=0.2)
        self.assertTrue(any("critère L5" in r for r in tc["raisons"]), tc["raisons"])

    def test_arret_avant_la_fin_non_couvert(self):
        self.make(self.d, 2.0, 20.0, -3.0)
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (1, "NON COUVERT"), tc)
        self.assertIn("AVANT la fin de la rafale", " ".join(tc["raisons"]))

    def test_demarrage_en_retard(self):
        self.make(self.d, -1.2, 31.0, 4.0)
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (3, "PARTIEL"), tc)   # 1,2 s sur 31 s : ≤ 5 %
        self.make(self.d, -3.0, 31.0, 4.0)
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (1, "NON COUVERT"), tc)

    def test_trou_pendant_la_rafale(self):
        self.make(self.d, 2.0, 1.0, 2.0, gap_at=0.3, gap_s=0.4)
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (1, "NON COUVERT"), tc)
        self.assertGreater(tc["trou_max_ms"], 300)

    def test_ancres_du_journal(self):
        self.make(self.d, 2.0, 5.0, 2.0, anchor="fp")
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"], tc["ancre"]), (0, "COUVERT", "journal (first_present.unix_ms)"), tc)
        self.make(self.d, 2.0, 5.0, 2.0, anchor="utc")
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"], tc["ancre"]), (0, "COUVERT", "journal (start.utc_ref)"), tc)
        self.make(self.d, 2.0, 5.0, 2.0, anchor="aucune")
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (2, "INDÉTERMINÉ"), tc)

    def test_jamais_couvert_sans_preuve(self):
        # Journal hors écran (horloge simulée) : aucune image affichée, même avec des lignes parfaites.
        self.make(self.d, 2.0, 5.0, 2.0, nature="simulation, sans écran")
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (2, "INDÉTERMINÉ"), tc)
        # Lignes state perdues pendant la rafale : intervalle inconnu.
        self.make(self.d, 2.0, 5.0, 2.0, drop_seq=(60, 61))
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (2, "INDÉTERMINÉ"), tc)
        self.assertEqual(tc["lignes_state_manquantes"], 2)
        # Horloges du téléphone non reliées.
        self.make(self.d, 2.0, 5.0, 2.0, samples=False)
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (2, "INDÉTERMINÉ"), tc)

    def test_fin_anormale_apres_la_rafale(self):
        # Pas de ligne end (émetteur tué après la rafale) : les lignes state prouvent la couverture.
        self.make(self.d, 2.0, 5.0, 3.0, end=False)
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (0, "COUVERT"), tc)
        self.assertIn("sans enregistrement end", " ".join(tc["raisons"]))
        self.make(self.d, 2.0, 5.0, 3.0, error="périphérique perdu")
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"]), (0, "COUVERT"), tc)
        self.assertIn("émetteur en erreur", " ".join(tc["raisons"]))

    @unittest.skipUnless(os.path.isfile(REAL_FF1_TXLOG), "extrait du journal réel du lot L5 absent")
    def test_extrait_du_journal_reel(self):
        """Extrait d'un VRAI journal de vorqalux-tx (lot L5, hors écran cadencé) : format reconnu, jamais
        « couvert » (aucune image affichée) ; même relu comme un journal d'écran, ses lignes manquantes
        (extrait) laissent la couverture INDÉTERMINÉE."""
        self.make(self.d, 2.0, 5.0, 2.0)
        shutil.copy(REAL_FF1_TXLOG, self.d + "/tx_log.jsonl")
        rc, tc = self.txcheck(self.d)
        self.assertEqual((rc, tc["verdict"], tc["journal"]), (2, "INDÉTERMINÉ", "vorqalux-ff1-txlog-1"), tc)
        self.assertIn("hors écran", " ".join(tc["raisons"]))
        with open(REAL_FF1_TXLOG, encoding="utf-8") as fh:
            recs = [json.loads(x) for x in fh if x.strip()]
        recs[0]["nature"] = "ecran"
        with open(self.d + "/tx_log.jsonl", "w", encoding="utf-8") as fh:
            fh.write("\n".join(json.dumps(r) for r in recs) + "\n")
        rc, tc = self.txcheck(self.d)
        self.assertNotEqual(tc["verdict"], "COUVERT", tc)


# Faux émetteur et faux récepteur du PRODUIT (aucune fenêtre, aucun décodage réel).
FAKE_VQTX = """#!/usr/bin/env bash
# Faux vorqalux-tx des tests (fakephone/fake_vorqalux_tx.py) : AUCUNE fenêtre.
exec "${PYTHON:-python}" -I -B -X utf8 "$FAKE_VQTX_PY" "$@"
"""
FAKE_VQRX = """#!/usr/bin/env bash
# Faux vorqalux des tests (fakephone/fake_vorqalux.py) : fast-decode sans décodage.
exec "${PYTHON:-python}" -I -B -X utf8 "$FAKE_VQRX_PY" "$@"
"""


def sha256_of(p):
    import hashlib
    h = hashlib.sha256()
    with open(p, "rb") as fh:
        for b in iter(lambda: fh.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


class T14SeanceBFF1(unittest.TestCase):
    """Séance B (rafales FF1) de bout en bout SANS téléphone ni fenêtre : `lab-run.sh --step F-rN --ff1
    <fichier>` avec un FAUX vorqalux-tx (journal vorqalux-ff1-txlog-1 au QPC réel), le faux téléphone
    (jeu vq-sim : SIMULATION) et un FAUX vorqalux (fast-decode). Plan de test : celui du dépôt, étapes
    F-r* ramenées en 960 × 540 (petits jeux) ; --dry-run sur le plan réel."""

    @classmethod
    def setUpClass(cls):
        os.makedirs(WORK, exist_ok=True)
        cls.plan = WORK + "/plan_ff1_test.tsv"
        with open(LAB + "/campaigns/seance1/plan.tsv", encoding="utf-8") as fh:
            lines = fh.read().split("\n")
        out = [ln.replace("\t3840x2160\t", "\t960x540\t") if ln.startswith("F-r") else ln for ln in lines]
        with open(cls.plan, "w", encoding="utf-8", newline="\n") as fh:
            fh.write("\n".join(out))

    def phone(self, name, plan=True, **state):
        state.setdefault("capture_seconds", 2.5)
        ph = Phone(name, **state)
        for nm, text in (("vorqalux-tx", FAKE_VQTX), ("vorqalux", FAKE_VQRX)):
            with open(f"{ph.root}/{nm}", "w", encoding="utf-8", newline="\n") as fh:
                fh.write(text)
        ph.files = {}
        for nm, seed in (("f24m.bin", 24), ("f30m.bin", 30)):
            p = f"{ph.root}/{nm}"
            with open(p, "wb") as fh:
                fh.write(bytes((i * 131 + seed * 7 + (i >> 8)) % 256 for i in range(65536)))
            ph.files[nm] = (p, sha256_of(p))
        ph.env.update({"VQ_TX": ph.root + "/vorqalux-tx", "VQ_RX": ph.root + "/vorqalux",
                       "FAKE_VQTX_PY": FAKE + "/fake_vorqalux_tx.py", "FAKE_VQRX_PY": FAKE + "/fake_vorqalux.py",
                       "FAKE_RX_ARGS": ph.root + "/rx_args.json"})
        if plan:
            ph.env["VQ_PLAN"] = self.plan
        return ph

    def ff1(self, ph, step, *args, defer=True, file=None, **env):
        f = file or ph.files["f24m.bin" if step == "F-r1" else "f30m.bin"][0]
        # PC chargé (constat du 2026-12-04 pendant l'écriture de ces tests : 13 s entre le signe d'affichage
        # et la première image du faux téléphone, 2,3 s d'incertitude sur l'horloge) : marge avant la
        # capture de 3 s et fin d'émission 20 s après la rafale, pour ne tester que la logique.
        a = ["--step", step, "--iso", "100", "--frames", "30", "--ff1", f, "--tx-delay", "1", "--tx-margin", "3",
             "--tx-tail", "20"]
        a += (["--defer-pull"] if defer else []) + list(args)
        return ph.labrun(*a, extra_env={k: str(v) for k, v in env.items()})

    def test_rafale_nominale_finish_decodage_et_dechargement(self):
        ph = self.phone("ff1-nominale")
        try:
            rc, out = self.ff1(ph, "F-r2")
            self.assertEqual(rc, 0, out)
            self.assertIn("affichage constaté", out)
            run = ph.run_dir("F-r2")
            rj = rjson(run + "/run.json")
            path, sha = ph.files["f30m.bin"]
            self.assertEqual((rj["profile"], rj["campaign"], rj["campaign_rel"], rj["conditions"]), ("ff1", None, None, []))
            self.assertFalse(rj["analyze"])
            self.assertNotIn("profil_rapide", json.dumps(rj))
            ff = rj["ff1"]
            self.assertEqual((ff["sha256"], ff["size"], ff["file_name"], ff["code"], ff["hold"], ff["experimental"]),
                             (sha, 65536, "f30m.bin", 3, 8, False))
            self.assertFalse(ff["override"])
            self.assertTrue(ff["file_name_matches_plan"])
            self.assertEqual(ff["tx_version"], "vorqalux-tx 0.0.0-faux")
            self.assertRegex(ff["tx_binary_sha256"], r"^[0-9a-f]{64}$")
            ta = ff["tx_args"]
            self.assertEqual(ta[:8], ["send", path, "--profile", "fast", "--code", "3", "--hold", "8"])
            for x in ("--loop", "--duration", "--display", "--txlog", "--report"):
                self.assertIn(x, ta)
            self.assertNotIn("--experimental-codes", ta)
            self.assertEqual((rj["tx_program"], rj["tx_rc"], rj["tx_wait"], rj["pull_state"]),
                             ("vorqalux-tx", 0, "signe", "en attente"))
            tc = rjson(run + "/tx_check.json")
            self.assertEqual((tc["verdict"], tc["journal"]), ("COUVERT", "vorqalux-ff1-txlog-1"), tc)
            self.assertAlmostEqual(tc["cadence_etats_mesuree"], 15.0, delta=1.0)
            self.assertEqual(tc["fichier_sha256"], sha)
            with open(run + "/commands.log", encoding="utf-8") as fh:
                self.assertIn("--profile fast", fh.read())
            self.assertEqual(ph.commands().count("lab.CAPTURE"), 1)
            self.assertTrue(os.path.exists(run + "/PULL_PENDING"))
            rc, out = ph.labrun("--status")
            self.assertIn("sans objet (FF1)", out)
            self.assertIn("fast-decode à faire", out)
            # --finish SANS analyse lab-frame : rapatriement vérifié, suppression contrôlée, contrôle.
            rc, out = ph.labrun("--finish", run)
            self.assertEqual(rc, 0, out)
            self.assertNotIn("vqlab analyze", out)
            self.assertFalse(os.path.exists(run + "/analyse"))
            self.assertEqual(ph.sets(), [])
            pj = rjson(run + "/capture/" + rj["set"] + "/pull.json")
            self.assertTrue(pj["verified_sizes"] and pj["verified_sha256"])
            chk = rjson(run + "/check.json")
            crit = {i["critere"]: i["verdict"] for i in chk["criteria"]}
            self.assertNotEqual(chk["verdict"], "ÉCHEC", chk)
            for k in ("fichier émis consigné", "analyse lab-frame", "émetteur pendant la rafale",
                      "états prolongés (émetteur)", "horodatages capteur", "rapatriement", "état HDR de l'écran"):
                self.assertEqual(crit.get(k), "OK", (k, chk["criteria"]))
            self.assertEqual(chk["facts"]["ff1_sha256"], sha)
            self.assertIn("non fait", chk["facts"]["decodage"])
            fin = rjson(run + "/finish.json")
            for k in ("captured", "pulled", "phone_deleted", "checked"):
                self.assertIn(k, fin["stages"])
            self.assertNotIn("analyzed", fin["stages"])
            # Décodage facultatif, après coup : code 0 (PASS) consigné.
            rc, out = ph.labrun("--finish", run, "--ff1-decode", "--ff1-decode-arg", "--progress-every",
                                "--ff1-decode-arg", "100", extra_env={"FAKE_RX_RC": "0"})
            self.assertEqual(rc, 0, out)
            dj = rjson(run + "/decode.json")
            self.assertEqual((dj["rc"], dj["status"]), (0, "PASS"), dj)
            self.assertTrue(dj["summary_txt"].endswith("decode/rapport/summary.txt"), dj)
            self.assertEqual(dj["version"], "vorqalux 0.0.0-faux")
            args = rjson(ph.root + "/rx_args.json")
            self.assertEqual(args[0], "fast-decode")
            self.assertEqual(args[args.index("--expect-sha256") + 1], sha)
            self.assertTrue(args[args.index("--capture") + 1].endswith("capture/" + rj["set"]))
            self.assertEqual(args[-2:], ["--progress-every", "100"])
            self.assertNotIn("--experimental-codes", args)
            crit = {i["critere"]: i["verdict"] for i in rjson(run + "/check.json")["criteria"]}
            self.assertEqual(crit["décodage fast-decode"], "OK")
            self.assertIn("decoded", rjson(run + "/finish.json")["stages"])
            rc, out = ph.labrun("--status")
            self.assertIn("fast-decode PASS (code 0)", out)
            rc, out = ph.labrun("--finish", run, "--ff1-decode")
            self.assertEqual(rc, 0, out)
            self.assertIn("déjà fait", out)
            # Déchargement SANS analyse : brut local supprimé seulement après vérification des SHA-256.
            luma = run + "/capture/" + rj["set"] + "/luma.raw"
            orig = sha256_of(luma)
            dest = ph.root + "/dest"
            rc, out = ph.labrun("--finish", run, "--offload", extra_env={
                "OFFLOAD_SSH": "local", "OFFLOAD_DIR": dest, "OFFLOAD_MARGIN_GIB": "0",
                # vorqalux-tx.exe d'un autre travail en cours sur ce PC ne doit pas bloquer le test.
                "OFFLOAD_ALLOW_TX": "1"})
            self.assertEqual(rc, 0, out)
            oj = rjson(run + "/offload.json")
            self.assertTrue(oj["verified"])
            ent = {f["path"]: f for f in oj["files"]}
            rel = f"capture/{rj['set']}/luma.raw"
            self.assertEqual(ent[rel]["sha256"], orig)
            self.assertIn("tx_bilan.json", ent)
            self.assertFalse(any(p.startswith("campaign/") for p in ent))
            self.assertFalse(os.path.exists(luma))
            self.assertEqual(sha256_of(os.path.join(dest, os.path.basename(ph.sess), "F-r2", *rel.split("/"))), orig)
            self.assertIn("offloaded", rjson(run + "/finish.json")["stages"])
        finally:
            ph.cleanup()

    def test_rafale_experimentale_non_differee_decodage_incomplet(self):
        """F-r4 : code expérimental 4 fixé par le plan ; étape NON différée avec --ff1-decode : capture,
        rapatriement, contrôle et décodage d'affilée ; code 2 (INCOMPLETE) consigné, étape valide."""
        ph = self.phone("ff1-exp")
        try:
            rc, out = self.ff1(ph, "F-r4", "--ff1-decode", defer=False, FAKE_RX_RC=2)
            self.assertEqual(rc, 0, out)
            run = ph.run_dir("F-r4")
            rj = rjson(run + "/run.json")
            self.assertTrue(rj["ff1"]["experimental"])
            self.assertEqual(rj["ff1"]["code"], 4)
            self.assertIn("--experimental-codes", rj["ff1"]["tx_args"])
            dj = rjson(run + "/decode.json")
            self.assertEqual((dj["rc"], dj["status"]), (2, "INCOMPLETE"), dj)
            self.assertIn("--experimental-codes", rjson(ph.root + "/rx_args.json"))
            chk = rjson(run + "/check.json")
            crit = {i["critere"]: i["verdict"] for i in chk["criteria"]}
            self.assertEqual(crit["décodage fast-decode"], "ALERTE")
            self.assertNotEqual(chk["verdict"], "ÉCHEC")
            self.assertEqual(ph.sets(), [])
        finally:
            ph.cleanup()

    def test_emetteur_qui_meurt_avant_la_fin(self):
        ph = self.phone("ff1-mort")
        try:
            rc, out = self.ff1(ph, "F-r2", FAKE_VQTX_DIE_AFTER=1.0)
            self.assertEqual(rc, 23, out)
            self.assertIn("N'AFFICHAIT PAS PENDANT TOUTE LA RAFALE", out)
            run = ph.run_dir("F-r2")
            tc = rjson(run + "/tx_check.json")
            self.assertEqual(tc["verdict"], "NON COUVERT", tc)
            self.assertIn("périphérique graphique perdu", tc["erreur_emetteur"])
            rj = rjson(run + "/run.json")
            self.assertEqual(rj["tx_rc"], 1)
            self.assertIn("tx_not_covered", rjson(run + "/finish.json")["stages"])
            self.assertTrue(os.path.exists(run + "/PULL_PENDING"), "le jeu filmé reste suivi")
            rc, out = ph.labrun("--finish", run)
            self.assertEqual(rc, 1, out)
            self.assertEqual(rjson(run + "/check.json")["verdict"], "ÉCHEC")
            self.assertEqual(ph.sets(), [], "rapatrié puis supprimé du téléphone (vérifié) malgré l'ÉCHEC")
        finally:
            ph.cleanup()

    def test_emetteur_qui_plante_sans_journal(self):
        """Arrêt brutal 0,5 s après la première image (tampon perdu, aucune ligne end) : jamais « couvert ».
        Deux issues correctes selon la charge du PC (constat du 2026-12-04) : l'émetteur meurt avant que
        lab-run.sh n'ait lu son signe d'affichage → rien n'est filmé (code 1, aucune CAPTURE, dossier mis
        de côté) ; ou après → rafale filmée sans émetteur → code 23."""
        ph = self.phone("ff1-plante")
        try:
            rc, out = self.ff1(ph, "F-r2", FAKE_VQTX_CRASH_AFTER=0.5)
            self.assertIn(rc, (1, 23), out)
            if rc == 1:
                self.assertIn("AVANT la capture", out)
                self.assertNotIn("CAPTURE", ph.commands())
                self.assertFalse(os.path.exists(ph.run_dir("F-r2")))
                return
            tc = rjson(ph.run_dir("F-r2") + "/tx_check.json")
            self.assertIn(tc["verdict"], ("NON COUVERT", "INDÉTERMINÉ"), tc)
            self.assertEqual(rjson(ph.run_dir("F-r2") + "/run.json")["tx_rc"], 3)
        finally:
            ph.cleanup()

    def test_emetteur_plante_tampon_du_journal_perdu(self):
        """Arrêt brutal 6 s après la première image : le tampon de 64 Kio du journal (comme le vrai
        écrivain) n'a encore rien écrit des lignes state → couverture INDÉTERMINÉE avec un vorqalux-tx
        sorti seul en erreur : lab-run.sh rend 23, le consigne dans tx_check.json (a_refaire), et
        --finish classe l'étape en ÉCHEC (ni déchargement ni suppression locale), sans contredire le
        code 23 (constat de la relecture)."""
        ph = self.phone("ff1-tampon")
        try:
            rc, out = self.ff1(ph, "F-r2", FAKE_VQTX_CRASH_AFTER=6)
            self.assertEqual(rc, 23, out)
            self.assertIn("SORTI EN ERREUR", out)
            run = ph.run_dir("F-r2")
            with open(run + "/tx_log.jsonl", encoding="utf-8") as fh:
                kinds = [json.loads(ln)["type"] for ln in fh if ln.strip()]
            self.assertEqual(kinds, ["start", "first_present"], "lignes state restées dans le tampon")
            tc = rjson(run + "/tx_check.json")
            self.assertEqual(tc["verdict"], "INDÉTERMINÉ", tc)
            self.assertTrue(tc["a_refaire"], tc)
            self.assertTrue(tc["verdict_lab_run"].startswith("INDÉTERMINÉ, vorqalux-tx sorti en erreur"), tc)
            rj = rjson(run + "/run.json")
            self.assertEqual(rj["tx_rc"], 3)
            self.assertTrue(rj["tx_check"].startswith("INDÉTERMINÉ, vorqalux-tx sorti en erreur"), rj["tx_check"])
            self.assertIn("tx_not_covered", rjson(run + "/finish.json")["stages"])
            rc, out = ph.labrun("--finish", run)
            self.assertEqual(rc, 1, out)
            chk = rjson(run + "/check.json")
            crit = {i["critere"]: i["verdict"] for i in chk["criteria"]}
            self.assertEqual(crit["émetteur pendant la rafale"], "ÉCHEC", chk["criteria"])
            self.assertEqual(chk["verdict"], "ÉCHEC")
        finally:
            ph.cleanup()

    def test_rafale_aux_marges_par_defaut(self):
        """Marges PAR DÉFAUT de lab-run.sh (celles de la séance : --tx-delay 6, --tx-margin 0,5, --tx-tail 4),
        sans aucun forçage (constat de la relecture : les autres tests T14 forcent --tx-margin 3 et
        --tx-tail 20). TEST sur doublures : le PC peut le faire échouer s'il est très chargé (≈ 10 s de
        marge de fin ; voir la procédure de la séance B, §2), ce qui serait alors un vrai signal."""
        ph = self.phone("ff1-defaut")
        try:
            f = ph.files["f30m.bin"][0]
            rc, out = ph.labrun("--step", "F-r2", "--iso", "100", "--frames", "30", "--ff1", f, "--defer-pull")
            self.assertEqual(rc, 0, out)
            run = ph.run_dir("F-r2")
            rj = rjson(run + "/run.json")
            self.assertEqual((rj["tx_delay_s"], rj["tx_margin_s"]), (6.0, 0.5), rj)
            tc = rjson(run + "/tx_check.json")
            self.assertEqual(tc["verdict"], "COUVERT", tc)
            self.assertGreater(tc["avance_s"], 0, tc)
            self.assertGreater(tc["marge_fin_s"], 0, tc)
            print(f"\n   [marges par défaut] avance {tc['avance_s']} s, marge de fin {tc['marge_fin_s']} s",
                  file=sys.stderr)
        finally:
            ph.cleanup()

    def test_ecran_hdr_refuse(self):
        ph = self.phone("ff1-hdr")
        try:
            # 1. HDR actif d'après `vorqalux-tx displays` : refus AVANT tout (aucun dossier, aucune capture).
            ph.set_hdr(True)
            rc, out = self.ff1(ph, "F-r2")
            self.assertEqual(rc, 25, out)
            self.assertIn("Win + Alt + B", out)
            self.assertIn("lu dans vorqalux-tx displays", out)
            self.assertFalse(os.path.exists(ph.run_dir("F-r2")))
            self.assertNotIn("CAPTURE", ph.commands())
            # 2. Inventaire « HDR inactif » mais l'émetteur refuse l'écran (HDR rétabli entre-temps).
            ph.set_hdr(False)
            rc, out = self.ff1(ph, "F-r2", FAKE_VQTX_HDR=1)
            self.assertEqual(rc, 25, out)
            self.assertIn("REFUSE", out)
            self.assertNotIn("CAPTURE", ph.commands())
            self.assertFalse(os.path.exists(ph.run_dir("F-r2")), "dossier mis de côté")
            self.assertEqual(len(glob.glob(ph.sess + "/F-r2-avant-capture-*")), 1)
            # 3. La MÊME commande, HDR coupé : la rafale part.
            rc, out = self.ff1(ph, "F-r2")
            self.assertEqual(rc, 0, out)
            self.assertEqual(ph.commands().count("lab.CAPTURE"), 1)
        finally:
            ph.cleanup()

    def test_refus_avant_tout_et_dry_run_sur_le_plan_reel(self):
        ph = self.phone("ff1-refus", plan=False)
        try:
            cases = [
                (["--step", "F-r2", "--iso", "100", "--ff1", ph.root + "/absent.bin"], "introuvable"),
                (["--step", "F-r2", "--iso", "100"], "--ff1 <fichier> requis"),
                (["--step", "A-m7", "--iso", "100", "--ff1", ph.files["f30m.bin"][0]], "étape FF1 attendue"),
                (["--step", "F-r2", "--iso", "100", "--ff1", ph.files["f30m.bin"][0], "--ff1-code", "4"], "EXPÉRIMENTAL"),
                (["--step", "F-r2", "--iso", "100", "--ff1", ph.files["f30m.bin"][0], "--codes"], "sans objet"),
                (["--step", "F-r2", "--iso", "100", "--ff1", ph.files["f30m.bin"][0], "--simulate"], "sans objet"),
                (["--step", "F-r2", "--iso", "100", "--ff1", ph.files["f30m.bin"][0], "--defer-pull", "--ff1-decode"],
                 "se donne à --finish"),
                (["--step", "A-m7", "--iso", "100", "--ff1-code", "3"], "avec --ff1 <fichier> seulement"),
                (["--finish", ph.sess, "--offload", "--no-analyze"], "rafale FF1 : --finish <étape> --offload"),
            ]
            for args, msg in cases:
                rc, out = ph.labrun(*args)
                self.assertNotEqual(rc, 0, (args, out))
                self.assertIn(msg, out, args)
            self.assertNotIn("CAPTURE", ph.commands())
            self.assertEqual([d for d in os.listdir(ph.sess) if d.startswith(("F-", "A-"))], [])
            # Plan RÉEL : étapes F-r1 à F-r4, commande exacte de l'émetteur (rien n'est lancé).
            rc, out = ph.labrun("--list")
            for s in ("F-r1", "F-r2", "F-r3", "F-r4"):
                self.assertIn(s, out)
            # (--defer-pull : pas de contrôle de la place sur le PC pour 7,2 Gio dans le dossier de test)
            rc, out = ph.labrun("--step", "F-r2", "--iso", "100", "--ff1", ph.files["f30m.bin"][0], "--defer-pull",
                                "--dry-run")
            self.assertEqual(rc, 0, out)
            self.assertIn("--profile fast --code 3 --hold 8 --loop --duration", out)
            self.assertIn("capture 3840x2160, 30 i/s, 932 images", out)
            rc, out = ph.labrun("--step", "F-r4", "--iso", "100", "--ff1", ph.files["f30m.bin"][0], "--defer-pull",
                                "--dry-run")
            self.assertEqual(rc, 0, out)
            self.assertIn("--code 4 --hold 8 --experimental-codes", out)
            rc, out = ph.labrun("--step", "F-r1", "--iso", "100", "--ff1", ph.files["f30m.bin"][0], "--ff1-hold", "6",
                                "--defer-pull", "--dry-run")
            self.assertEqual(rc, 0, out)
            self.assertIn("variante DIFFÉRENTE du plan", out)
            self.assertIn("≠ « f24m.bin » prévu par le plan", out)
            self.assertNotIn("CAPTURE", ph.commands())
        finally:
            ph.cleanup()

    def test_garde_fou_des_rafales_non_rapatriees(self):
        ph = self.phone("ff1-gardefou")
        try:
            rc, out = self.ff1(ph, "F-r1", "--max-unpulled-gib", "0.02")   # 15,6 Mo ≤ 21,5 Mo
            self.assertEqual(rc, 0, out)
            rc, out = self.ff1(ph, "F-r2", "--max-unpulled-gib", "0.02")   # 15,6 + 15,6 Mo > 21,5 Mo
            self.assertEqual(rc, 27, out)
            self.assertIn("RAFALES NON RAPATRIÉES", out)
            self.assertFalse(os.path.exists(ph.run_dir("F-r2")), "ni émetteur ni capture")
            self.assertNotIn("émetteur : vorqalux-tx PLEIN ÉCRAN", out)
            self.assertEqual(ph.commands().count("lab.CAPTURE"), 1)
            rc, out = ph.labrun("--finish", ph.sess)
            self.assertEqual(rc, 0, out)
            rc, out = self.ff1(ph, "F-r2", "--max-unpulled-gib", "0.02")
            self.assertEqual(rc, 0, out)
        finally:
            ph.cleanup()


# ==================================================================================== séance G (T15, T16)
SEANCEG = HERE + "/seanceG"
CONDUITE_G = SEANCEG + "/conduite_G.sh"
PLAN_G = LAB + "/campaigns/seanceG/plan_G.tsv"
GC_PROG = "c2:3x4,c2:2x3,c4:3x4,c8:0x5"
# Tailles des prises ramenées à de petits jeux (faux téléphone, vq-sim) ; 640 × 360 gardée telle quelle.
G_TAILLES = {"3840x2160": "960x540", "2560x1440": "960x540", "1920x1080": "640x360", "1280x720": "640x360",
             "640x360": "640x360"}
S24_SIZES = ["4080x3060", "4000x3000", "4000x2252", "2992x2992", "3840x2160", "4000x1848", "2560x1440", "1920x1440",
             "2336x1080", "1920x1080", "1920x886", "1440x1080", "1232x1008", "1088x1088", "1280x720", "960x720",
             "720x480", "640x480", "640x360", "352x288", "320x240", "256x144", "176x144"]


def g_plan(path, fps=None):
    """Plan de la séance G du dépôt, prises ramenées à 30 images de petite taille (fps : cadence imposée
    à GC-E6, pour les refus)."""
    out = []
    with open(PLAN_G, encoding="utf-8") as fh:
        for ln in fh.read().split("\n"):
            f = ln.split("\t")
            if len(f) == 16 and f[0] != "step" and not ln.startswith("#"):
                f[4] = G_TAILLES.get(f[4], f[4])
                f[9], f[11] = "1.0", "30"
                if fps and f[0] == "GC-E6":
                    f[5] = str(fps)
                ln = "\t".join(f)
            out.append(ln)
    with open(path, "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(out))


class GBanc:
    """Banc de la séance G : faux téléphone (Phone), FAUX vorqalux-tx en émission continue détachée,
    FAUX vorqalux (images.csv fabriqué pour le cadrage), séance préparée par preparer_seance ; chaque
    commande de l'opérateur est un `bash -c ". env_G.sh && <fonction>"` autonome, comme à la conduite de la séance."""

    def __init__(self, name, fps=None, **state):
        state.setdefault("capture_seconds", 2.5)
        self.ph = Phone(name, **state)
        ph = self.ph
        for nm, text in (("vorqalux-tx", FAKE_VQTX), ("vorqalux", FAKE_VQRX)):
            with open(f"{ph.root}/{nm}", "w", encoding="utf-8", newline="\n") as fh:
                fh.write(text)
        self.plan = ph.root + "/plan_G_test.tsv"
        g_plan(self.plan, fps)
        self.close = ph.root + "/close-vqtx"
        self.crash = ph.root + "/crash-vqtx"
        ph.env.update({"VQ_TX": ph.root + "/vorqalux-tx", "VQ_RX": ph.root + "/vorqalux",
                       "FAKE_VQTX_PY": FAKE + "/fake_vorqalux_tx.py", "FAKE_VQRX_PY": FAKE + "/fake_vorqalux.py",
                       "FAKE_RX_ARGS": ph.root + "/rx_args.json", "VQ_BASH": BASH, "VQ_PLAN": self.plan,
                       "FAKE_VQTX_CLOSEFILE": self.close, "VQ_G_CLOSE_FILE": self.close,
                       "FAKE_VQTX_CRASHFILE": self.crash, "VQ_COUNTDOWN_TICK": "0.05", "VQ_G_COUNTDOWN": "1",
                       "VQ_G_VOIX": "0",          # aucune synthèse vocale dans les tests (VQ_G_VOIX_FICHIER : texte)
                       "FAKE_TX_STOPFILE": ph.root + "/stop-labtx"})
        # Écran A = index 1 (3200 × 2000) dans l'inventaire du banc ; pose de séance (pas d'étape de réglage).
        with open(ph.sess + "/session.env", "w", encoding="utf-8", newline="\n") as fh:
            fh.write(f"SERIAL={SERIAL}\nEXPOSURE_US=8000\nISO=100\nDISPLAY_A=1\n")
        for nm, n in (("gC_512k.bin", 65536), ("gA_12m.bin", 98304)):
            with open(f"{ph.sess}/{nm}", "wb") as fh:
                fh.write(os.urandom(n))
        self.log = []
        rc, out = self.op(f'. "{CONDUITE_G}" && preparer_seance "{ph.sess}" 32', env_g=False)
        assert rc == 0, out

    def op(self, cmd, env_g=True, **env):
        e = dict(self.ph.env)
        e.update({k: str(v) for k, v in env.items()})
        full = (f'. "{self.ph.sess}/env_G.sh" && ' if env_g else "") + cmd
        t0 = time.time()
        p = subprocess.run([BASH, "-c", full], env=e, capture_output=True, text=True, encoding="utf-8",
                           errors="replace", timeout=900)
        dt = time.time() - t0
        out = p.stdout + p.stderr
        self.log.append((cmd, p.returncode, dt))
        if os.environ.get("VQ_TEST_VERBOSE"):
            print(f"\n$ {cmd}  → {p.returncode} ({dt:.1f} s)\n{out}")
        return p.returncode, out

    def em(self):
        with open(self.ph.sess + "/emission_courante", encoding="utf-8") as fh:
            eid = fh.read().strip()
        return rjson(f"{self.ph.sess}/emissions/{eid}/emission.json")

    def run(self, step):
        return rjson(self.ph.sess + "/" + step + "/run.json")

    def cleanup(self):
        with open(self.close, "w", encoding="utf-8") as fh:   # faux émetteur encore vivant : arrêt propre
            fh.write("close\n")
        time.sleep(1.0)
        self.ph.cleanup()


class T15SeanceGFactice(unittest.TestCase):
    """Séance G FACTICE complète contre les faux (aucun téléphone, aucune fenêtre, aucune mesure) :
    émission continue G-C détachée, cadrages sur le signal, GC-E4, GC-E1, GC-E3, fin de groupe, GC-E5p
    (640 × 360, tailles annoncées du S24+), émission arrêtée, émission G-A, GA-E1, GA-E3, fin. Chronomètre
    la durée d'OUTIL (hors captures simulées et rapatriements)."""

    def test_seance_factice_complete(self):
        g = GBanc("g-factice", announced_sizes=S24_SIZES + ["960x540"])
        try:
            t_start = time.time()
            # Sans « go » : avertissement, rien n'est lancé.
            rc, out = g.op("emission_demarrer GC")
            self.assertEqual(rc, 3, out)
            self.assertIn("scintiller", out)
            self.assertFalse(os.path.exists(g.ph.sess + "/emissions"), out)
            rc, out = g.op("emission_demarrer GC go")
            self.assertEqual(rc, 0, out)
            self.assertRegex(out.splitlines()[-1], r"^emission_demarrer GC : .* ; code 0$")
            em = g.em()
            self.assertEqual((em["etat"], em["program"], em["hold"], em["file"]["name"]), ("vivante", GC_PROG, 6, "gC_512k.bin"))
            rc, out = g.op("emission_etat")
            self.assertEqual(rc, 0, out)
            self.assertIn("VIVANTE depuis", out)
            prises = []
            for step, scale in (("GC-E4", 0.95 / 6), ("GC-E1", 0.95 / 4), ("GC-E3", 0.95 / 6)):
                rc, out = g.op(f"cadrer {step}", FAKE_RX_IMAGES=json.dumps({"echelle": scale}))
                self.assertEqual(rc, 0, out)
                self.assertIn("CONSIGNE : bon", out)
                rc, out = g.op(f"cap {step}")
                self.assertEqual(rc, 0, out)
                prises.append(step)
                if step == "GC-E1":
                    rc, out = g.op("fin")      # fin du groupe 1
                    self.assertEqual(rc, 0, out)
                    self.assertIn("SANS déchargement", out)
                    self.assertEqual(g.ph.sets(), [])
            rc, out = g.op("fin")
            self.assertEqual(rc, 0, out)
            rc, out = g.op("cadrer GC-E5p", FAKE_RX_IMAGES=json.dumps({"echelle": 0.158}))
            self.assertEqual(rc, 0, out)
            rc, out = g.op("cap GC-E5p")
            self.assertEqual(rc, 0, out)
            prises.append("GC-E5p")
            rc, out = g.op("fin")
            self.assertEqual(rc, 0, out)
            gc_id = g.em()["id"]
            rc, out = g.op("emission_arreter")
            self.assertEqual(rc, 0, out)
            self.assertIn("arrêt propre", out)
            emj = rjson(f"{g.ph.sess}/emissions/{gc_id}/emission.json")
            self.assertEqual(emj["etat"], "arrêtée")
            self.assertTrue(emj["arret"]["ligne_end"])
            self.assertEqual(emj["arret"]["stopped_by"], "Échap ou fermeture de la fenêtre")
            rc, out = g.op("emission_etat")
            self.assertEqual(rc, 2, out)
            rc, out = g.op("emission_demarrer GA go")
            self.assertEqual(rc, 0, out)
            for step, scale in (("GA-E1", 0.95 / 4), ("GA-E3", 0.95 / 6)):
                rc, out = g.op(f"cadrer {step}", FAKE_RX_IMAGES=json.dumps({"echelle": scale}))
                self.assertEqual(rc, 0, out)
                rc, out = g.op(f"cap {step}")
                self.assertEqual(rc, 0, out)
                prises.append(step)
            rc, out = g.op("fin")
            self.assertEqual(rc, 0, out)
            rc, out = g.op("emission_arreter")
            self.assertEqual(rc, 0, out)
            rc, out = g.op("reste GC-E4 GC-E1 GC-E3 GC-E5p GC-E5 GA-E1 GA-E3")
            self.assertIn("NON FILMÉES : GC-E5", out)
            rc, out = g.op("groupe 2")
            self.assertEqual(rc, 0, out)
            self.assertIn("GC-E5 : à filmer", out)
            self.assertIn("GC-E3 : filmée", out)
            t_total = time.time() - t_start
            # Contrôles des prises.
            ids = {}
            for step in prises:
                rj = g.run(step)
                d = g.ph.run_dir(step)
                self.assertEqual(rj["profile"], "ff1h")
                self.assertEqual(rj["distance_cm"], 32.0)
                self.assertEqual(rj["distance_classe"], "de près")
                self.assertTrue(rj["emission"]["identite_ok"], rj["emission"])
                self.assertTrue(rj["ff1"]["continuous"])
                ids[step] = rj["emission"]["id"]
                tc = rjson(d + "/tx_check.json")
                self.assertEqual(tc["verdict"], "COUVERT", (step, tc))
                self.assertAlmostEqual(tc["cadence_etats_mesuree"], 20.0, delta=1.5)
                chk = rjson(d + "/check.json")
                crit = {i["critere"]: i["verdict"] for i in chk["criteria"]}
                self.assertNotEqual(chk["verdict"], "ÉCHEC", (step, chk["criteria"]))
                for k in ("émission continue (avant et après la prise)", "programme de l'émission = plan",
                          "plage AE (30, 30)", "cadence de capture ≥ cadence d'états", "distance de la prise consignée",
                          "émetteur pendant la rafale", "cadence d'états de l'émetteur = registre"):
                    self.assertEqual(crit.get(k), "OK", (step, k, chk["criteria"]))
                pr = rjson(d + "/emission_prise.json")
                self.assertTrue(pr["couverture"]["complet"], pr["couverture"])
                with open(d + "/tx_log.jsonl", encoding="utf-8") as fh:
                    kinds = [json.loads(x)["type"] for x in fh if x.strip()]
                self.assertEqual(kinds[:2], ["start", "first_present"])
                self.assertEqual(kinds[-1], "extrait")
            self.assertEqual(len({ids[s] for s in prises if s.startswith("GC")}), 1, ids)
            self.assertEqual(len({ids[s] for s in prises if s.startswith("GA")}), 1, ids)
            self.assertNotEqual(ids["GC-E4"], ids["GA-E1"])
            self.assertEqual(g.run("GC-E5p")["size"], "640x360")
            self.assertEqual(g.ph.sets(), [])
            # Cadrages : capture rapatriée, supprimée du téléphone, brut effacé, consigne consignée.
            cads = [d for d in os.listdir(g.ph.sess) if "-cadrage-" in d]
            self.assertEqual(len(cads), 6, cads)
            for c in cads:
                cj = rjson(f"{g.ph.sess}/{c}/cadrage.json")
                self.assertEqual(cj["verdict"], "bon", cj)
                self.assertAlmostEqual(cj["echelle_eq4k_mediane"], 0.95, delta=0.01)
                self.assertFalse(glob.glob(f"{g.ph.sess}/{c}/capture/*/luma.raw"))
            self.assertIn("--types", rjson(g.ph.root + "/rx_args.json"))
            # Masque : aucun numéro de série dans les sorties de la conduite.
            rc, out = g.op("etat_seance")
            self.assertEqual(rc, 0, out)
            self.assertNotIn(SERIAL, out)
            # Chronométrage : durée d'OUTIL hors captures simulées et rapatriements (faux téléphone local).
            n_cap = len(prises) + len(cads)
            pulls = 0.0
            for d in prises + cads:
                pj = glob.glob(f"{g.ph.sess}/{d}/capture/*/pull.json")
                pulls += rjson(pj[0])["seconds"] if pj else 0.0
            cap_s = n_cap * 2.5
            outil = t_total - cap_s - pulls
            par = {}
            for cmd, _, dt in g.log:
                par.setdefault(cmd.split()[0], []).append(dt)
            lignes = [f"{k} : {len(v)} appel(s), {sum(v):.1f} s (moyenne {sum(v) / len(v):.1f} s)" for k, v in par.items()]
            rapport = (f"séance factice : {t_total:.0f} s au total, {len(prises)} prises, {len(cads)} cadrages ; captures "
                       f"simulées {cap_s:.0f} s ({n_cap} × 2,5 s), rapatriements {pulls:.1f} s ; durée d'OUTIL "
                       f"{outil:.0f} s, soit {outil / len(prises) / 60:.2f} min par prise (cadrage compris)")
            print("\n   [chrono] " + rapport + "\n   " + "\n   ".join(lignes), file=sys.stderr)
        finally:
            g.cleanup()


class T16SeanceGEchecs(unittest.TestCase):
    """Séance G, cas d'échec contre les faux : émetteur mort pendant une prise, émetteur relancé entre
    deux prises (hors des outils, puis déclaré), programme du plan différent de l'émission, garde-fou
    des 8 Gio, cadence de 15 i/s et plage AE, cadrage hors fenêtre, 640 × 360, « go », HDR, émetteur unique."""

    def test_emetteur_mort_pendant_une_prise(self):
        g = GBanc("g-mort")
        try:
            rc, out = g.op("emission_demarrer GC go")
            self.assertEqual(rc, 0, out)
            g.ph.ctl(touch_on_capture=g.crash)       # le faux émetteur meurt à l'acceptation de la CAPTURE
            rc, out = g.op("cap GC-E4")
            self.assertEqual(rc, 23, out)
            self.assertIn("ÉMISSION A ÉTÉ ROMPUE", out)
            pr = rjson(g.ph.run_dir("GC-E4") + "/emission_prise.json")
            self.assertFalse(pr["identite_ok"])
            self.assertIn("MORT pendant la prise", pr["identite"])
            self.assertTrue(rjson(g.ph.run_dir("GC-E4") + "/tx_check.json")["a_refaire"])
            rc, out = g.op("fin")
            self.assertEqual(rc, 0, out)
            self.assertIn("À REFAIRE (--suffix bis, une fois) : GC-E4", out)
            crit = {i["critere"]: i["verdict"] for i in rjson(g.ph.run_dir("GC-E4") + "/check.json")["criteria"]}
            self.assertEqual(crit["émission continue (avant et après la prise)"], "ÉCHEC")
            # Émission close : toute prise est refusée, rien n'est filmé.
            rc, out = g.op("cap GC-E1")
            self.assertEqual(rc, 29, out)
            self.assertIn("MORT", out)
            self.assertFalse(os.path.exists(g.ph.run_dir("GC-E1")))
            rc, out = g.op("emission_etat")
            self.assertEqual(rc, 1, out)
        finally:
            g.cleanup()

    def test_emetteur_relance_entre_deux_prises(self):
        g = GBanc("g-relance")
        try:
            rc, out = g.op("emission_demarrer GC go")
            self.assertEqual(rc, 0, out)
            rc, out = g.op("cap GC-E4")
            self.assertEqual(rc, 0, out)
            em = g.em()
            # Relance HORS des outils : l'émetteur est tué puis relancé sur le même journal.
            subprocess.run(["taskkill", "/F", "/T", "/PID", str(em["pid"])], capture_output=True)
            time.sleep(1.0)
            p = subprocess.Popen([BASH, g.ph.root + "/vorqalux-tx", "send", em["file"]["path"], "--profile", "fast",
                                  "--program", GC_PROG, "--hold", "6", "--loop", "--display", "1", "--txlog", em["txlog"]],
                                 env=g.ph.env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                 stderr=subprocess.DEVNULL)
            try:
                time.sleep(2.0)
                rc, out = g.op("cap GC-E1")
                self.assertEqual(rc, 29, out)
                self.assertIn("MORT ou a été relancé hors des outils", out)
                self.assertFalse(os.path.exists(g.ph.run_dir("GC-E1")))
            finally:
                with open(g.close, "w", encoding="utf-8") as fh:
                    fh.write("close\n")
                p.wait(timeout=60)
                os.remove(g.close)
            # Relance DÉCLARÉE : nouvelle émission ; la prise passe, la relance est signalée et consignée.
            rc, out = g.op("emission_arreter")
            self.assertEqual(rc, 1, out)                # émetteur déjà mort : pas d'arrêt propre
            rc, out = g.op("emission_demarrer GC go")
            self.assertEqual(rc, 0, out)
            rc, out = g.op("cap GC-E1")
            self.assertEqual(rc, 0, out)
            self.assertIn("AUTRE émission : GC-E4", out)
            self.assertNotEqual(g.run("GC-E1")["emission"]["id"], g.run("GC-E4")["emission"]["id"])
            rc, out = g.op("etat_seance")
            self.assertIn("prises : GC-E4", out)
            self.assertIn("prises : GC-E1", out)
        finally:
            g.cleanup()

    def test_programme_du_plan_different_et_emetteur_unique(self):
        g = GBanc("g-programme")
        try:
            rc, out = g.op("emission_demarrer GA go")
            self.assertEqual(rc, 0, out)
            rc, out = g.op("cap GC-E4")
            self.assertEqual(rc, 29, out)
            self.assertIn("DIFFÉRENTE du plan", out)
            self.assertIn("c2:3x10,c2:0x6", out)
            self.assertFalse(os.path.exists(g.ph.run_dir("GC-E4")))
            self.assertNotIn("CAPTURE", g.ph.commands())
            rc, out = g.op("cadrer GC-E4")
            self.assertEqual(rc, 29, out)
            # Une seconde émission, ou une étape qui lancerait un autre émetteur, est refusée.
            rc, out = g.op("emission_demarrer GC go")
            self.assertEqual(rc, 29, out)
            rc, out = g.op(f'bash "$R" --step GT-r3 --ff1 "$VQLAB_SESSION/gA_12m.bin" --defer-pull')
            self.assertEqual(rc, 29, out)
            self.assertIn("second émetteur", out)
            # Options propres à --ff1 refusées sur une étape ff1h ; distance exigée.
            rc, out = g.op('bash "$R" --step GA-E1 --defer-pull')
            self.assertEqual(rc, 1, out)
            self.assertIn("--distance-cm <cm> requis", out)
            rc, out = g.op('bash "$R" --step GA-E1 --distance-cm 30 --ff1-code 3 --defer-pull')
            self.assertEqual(rc, 1, out)
            self.assertIn("avec --ff1 <fichier> seulement", out)
            self.assertNotIn("CAPTURE", g.ph.commands())
        finally:
            g.cleanup()

    def test_garde_fou_8_gio_cadence_et_plage_ae(self):
        g = GBanc("g-gardes", fps=15)
        try:
            rc, out = g.op("emission_demarrer GC go")
            self.assertEqual(rc, 0, out)
            # Cadence 15 i/s < 20 états/s : refus avant tout.
            rc, out = g.op("cap GC-E6")
            self.assertEqual(rc, 1, out)
            self.assertIn("cadence de capture 15 i/s < cadence d'états 20.000 états/s", out)
            self.assertFalse(os.path.exists(g.ph.run_dir("GC-E6")))
            # Garde-fou des rafales non rapatriées (seuil réduit : 640 × 360 × 30 = 6,6 Mio par prise).
            rc, out = g.op("cap GC-E4 --max-unpulled-gib 0.01")
            self.assertEqual(rc, 0, out)
            rc, out = g.op("cap GC-E5p --max-unpulled-gib 0.01")
            self.assertEqual(rc, 27, out)
            self.assertIn("garde-fou des 8 Gio", out)
            self.assertFalse(os.path.exists(g.ph.run_dir("GC-E5p")))
            rc, out = g.op("fin")
            self.assertEqual(rc, 0, out)
            rc, out = g.op("cap GC-E5p --max-unpulled-gib 0.01")
            self.assertEqual(rc, 0, out)
            # Plage AE autre que (30, 30) rendue par le téléphone : prise en ÉCHEC au contrôle.
            g.ph.ctl(ae_range="[15,30]")
            rc, out = g.op("cap GC-E3")
            self.assertEqual(rc, 0, out)
            rc, out = g.op("fin")
            self.assertEqual(rc, 0, out)
            self.assertIn("GC-E3", out.splitlines()[-1])
            crit = {i["critere"]: i["verdict"] for i in rjson(g.ph.run_dir("GC-E3") + "/check.json")["criteria"]}
            self.assertEqual(crit["plage AE (30, 30)"], "ÉCHEC")
        finally:
            g.cleanup()

    def test_cadrage_hors_fenetre_et_640x360(self):
        g = GBanc("g-cadrage", announced_sizes=S24_SIZES + ["960x540"])
        try:
            rc, out = g.op("emission_demarrer GC go")
            self.assertEqual(rc, 0, out)
            cas = [("GC-E4", {"echelle": 0.80 / 6}, 28, "rapprochez-vous de l'écran d'environ 6,0 cm"),
                   ("GC-E4", {"echelle": 1.02 / 6}, 28, "reculez d'environ 2,0 cm"),
                   ("GC-E5", {"echelle": 0.95 / 6}, 28, "reculez d'environ 32,0 cm"),        # double distance
                   ("GC-E5", {"echelle": 0.475 / 6}, 0, "CONSIGNE : bon"),
                   ("GC-E4", {"echelle": 0.95 / 6, "quatre": 0.4, "manque": 2}, 28, "marqueur bas-droit absent"),
                   ("GC-E4", {"echelle": 0.95 / 6, "verrouillees": 0.0}, 1, "écran non localisé")]
            for step, spec, code, msg in cas:
                rc, out = g.op(f"cadrer {step}", FAKE_RX_IMAGES=json.dumps(spec))
                self.assertEqual(rc, code, (spec, out))
                self.assertIn(msg, out, spec)
                self.assertTrue(out.rstrip().splitlines()[-1].startswith(f"cadrer {step} "), out)
            # Fenêtre de double distance consignée ; 640 × 360 filmée (taille annoncée par le S24+).
            cads = sorted(d for d in os.listdir(g.ph.sess) if d.startswith("GC-E5-cadrage-"))
            self.assertEqual(rjson(f"{g.ph.sess}/{cads[0]}/run.json")["cadrage"]["fenetre_eq4k"], [0.465, 0.485])
            self.assertEqual(rjson(f"{g.ph.sess}/{cads[0]}/run.json")["distance_cm"], 64.0)
            rc, out = g.op("cap GC-E5p")
            self.assertEqual(rc, 0, out)
            rc, out = g.op("fin")
            self.assertEqual(rc, 0, out)
            self.assertEqual(rjson(g.ph.run_dir("GC-E5p") + "/check.json")["facts"]["capture"], "640×360")
            # --target-size 640x360 admise par le cadrage sur mire ; 800x600 toujours refusée.
            rc, out = g.op('bash "$R" --cadrage --target-size 640x360 --play --dry-run')
            self.assertEqual(rc, 29, out)              # émission continue vivante : pas de lab-tx
            rc, out = g.op("emission_arreter")
            self.assertEqual(rc, 0, out)
            rc, out = g.op('bash "$R" --cadrage --target-size 640x360 --play --dry-run')
            self.assertEqual(rc, 0, out)
            self.assertIn("--target-size 640x360", out)
            rc, out = g.op('bash "$R" --cadrage --target-size 800x600 --dry-run')
            self.assertEqual(rc, 1, out)
            self.assertIn("640x360", out)
        finally:
            g.cleanup()

    def test_go_hdr_et_masque(self):
        g = GBanc("g-go")
        try:
            g.ph.set_hdr(True)
            rc, out = g.op("emission_demarrer GC go")
            self.assertEqual(rc, 25, out)
            self.assertIn("Win + Alt + B", out)
            self.assertFalse(os.path.exists(g.ph.sess + "/emissions"))
            g.ph.set_hdr(False)
            rc, out = g.op("emission_demarrer GZ go")
            self.assertEqual(rc, 2, out)
            rc, out = g.op("cap GC-E4")
            self.assertEqual(rc, 29, out)
            self.assertIn("aucune émission continue en cours", out)
            rc, out = g.op("printf '%s\\n' 'téléphone R0ZZZ99999Q à 192.0.2.10, C:\\Users\\quelquun\\x /home/quelquun/y' | masque")
            self.assertEqual(out.strip(), "téléphone <série> à <ip>, <compte>\\x <compte>/y")
        finally:
            g.cleanup()


class T17OutilsSeanceGUnitaires(unittest.TestCase):
    """Outils de la séance G sans faux téléphone : plan (volumes, groupes ≤ 7,90 Gio), cadrage_g.py sur
    des images.csv FABRIQUÉES, extraction de la portion du journal d'une émission continue."""

    def test_plan_g_a_jour_et_groupes(self):
        p = subprocess.run([sys.executable, "-I", "-B", "-X", "utf8", SEANCEG + "/plan_g.py", "--check"],
                           capture_output=True, text=True, encoding="utf-8")
        self.assertEqual(p.returncode, 0, p.stdout)
        p = subprocess.run([sys.executable, "-I", "-B", "-X", "utf8", SEANCEG + "/plan_g.py", "--groupes"],
                           capture_output=True, text=True, encoding="utf-8")
        # Décision D4 du 2026-12-06 (plan R-9) : GC-E1 et GC-E1b à 19 s, groupes 1 et 7 révisés.
        self.assertIn("groupe 1 (émission G-C) : 5.91 Gio", p.stdout)
        self.assertIn("groupe 7 (seconde émission G-C (réplication)) : 7.78 Gio", p.stdout)
        with open(PLAN_G, encoding="utf-8") as fh:
            rows = [ln.split("\t") for ln in fh.read().split("\n") if ln and not ln.startswith(("#", "step"))]
        by = {r[0]: r for r in rows}
        for e in ("GC-E1", "GC-E1b"):
            self.assertEqual((by[e][9], by[e][11], by[e][12]), ("19.0", "572", "4.42"), e)
        self.assertEqual(by["GC-E4"][2], "ff1h:program=c2:3x4+c2:2x3+c4:3x4+c8:0x5,hold=6,file=gC_512k.bin")
        self.assertEqual((by["GC-E5p"][4], by["GC-E5p"][11], by["GC-E5p"][12]), ("640x360", "1742", "0.37"))
        self.assertEqual(by["GA-E3"][2], "ff1h:program=c2:3x10+c2:0x6,hold=6,file=gA_12m.bin")
        self.assertTrue(all(r[5] == "30" and r[6] == "-" for r in rows if r[2].startswith("ff1")))
        self.assertEqual({r[0] for r in rows if r[0].endswith("b")}, {"GA-E1b", "GA-E3b", "GC-E1b", "GC-E3b", "GC-E4b"})

    def test_extraction_du_journal_continu(self):
        """Portion du journal : attendue tant que le tampon de 64 Kio ne l'a pas écrite (journal en
        retard, code 2), complète ensuite ; lignes hors fenêtre écartées ; marque d'extrait."""
        d = tempfile.mkdtemp(prefix="g-extrait-", dir=WORK).replace("\\", "/")
        try:
            sess, run = d + "/sess", d + "/sess/GC-E4"
            os.makedirs(run)
            t13 = T13TxcheckFF1()
            t13.make(run, 2.0, 5.0, 8.0, hold=6)
            shutil.copy(run + "/frames.jsonl", run + "/phone_frames.jsonl")
            with open(run + "/tx_log.jsonl", encoding="utf-8") as fh:
                recs = [json.loads(x) for x in fh if x.strip()]
            recs = [r for r in recs if r["type"] != "end"]
            journal = d + "/journal.jsonl"
            # Journal « sur disque » coupé 0,5 s après la fin de la prise : moins d'une seconde au-delà.
            f1 = T13TxcheckFF1.T0 + 15 * 10**9
            cut = [r for r in recs if r["type"] != "state" or r["t_first_ns"] < f1 + 5 * 10**8]
            with open(journal, "w", encoding="utf-8") as fh:
                fh.write("\n".join(json.dumps(r) for r in cut) + "\n")
            os.remove(run + "/tx_log.jsonl")
            wjson(run + "/run.json", {"set": "x", "step": "GC-E4"})
            wjson(run + "/emission_prise.json", {"emission_id": "E1", "avant": {"id": "E1", "txlog": journal, "pid": 0,
                                                                              "process_creation": 0}})
            emi = [sys.executable, "-I", "-B", "-X", "utf8", SEANCEG + "/emission.py", "couverture", "--session", sess,
                   "--run", run, "--wait-max", "0"]
            p = subprocess.run(emi, capture_output=True, text=True, encoding="utf-8")
            # Émetteur « mort » (pid 0) : portion sur disque seulement, sans attente.
            self.assertEqual(p.returncode, 2, p.stdout)
            self.assertIn("émetteur arrêté", p.stdout)
            with open(journal, "w", encoding="utf-8") as fh:
                fh.write("\n".join(json.dumps(r) for r in recs) + "\n")
            p = subprocess.run(emi, capture_output=True, text=True, encoding="utf-8")
            self.assertEqual(p.returncode, 0, p.stdout)
            with open(run + "/tx_log.jsonl", encoding="utf-8") as fh:
                ext = [json.loads(x) for x in fh if x.strip()]
            st_ = [r for r in ext if r["type"] == "state"]
            self.assertEqual([r["type"] for r in ext[:2]], ["start", "first_present"])
            self.assertEqual(ext[-1]["type"], "extrait")
            self.assertLess(len(st_), len([r for r in recs if r["type"] == "state"]))
            self.assertTrue(all(r["t_last_ns"] >= T13TxcheckFF1.T0 + 7 * 10**9 for r in st_))
            p = subprocess.run([sys.executable, "-I", "-B", "-X", "utf8", ST, "txcheck", "--txlog", run + "/tx_log.jsonl",
                                "--frames", run + "/frames.jsonl", "--clock", run + "/clock.json", "--out",
                                run + "/tx_check.json"], capture_output=True, text=True, encoding="utf-8")
            tc = rjson(run + "/tx_check.json")
            self.assertEqual((p.returncode, tc["verdict"]), (0, "COUVERT"), tc)
            self.assertTrue(any("émission continue" in r for r in tc["raisons"]), tc["raisons"])
        finally:
            shutil.rmtree(d, ignore_errors=True)

    def test_env_g_avec_espace(self):
        """Relecture du lot G0 (constat d'outil 12) : un dossier de séance dont le chemin contient une espace
        donnait un env_G.sh cassé (code 127 à chaque appel) annoncé « prêt » : valeurs entre guillemets."""
        d = tempfile.mkdtemp(prefix="g-espace-", dir=WORK).replace("\\", "/") + "/seance G espace"
        os.makedirs(d)
        try:
            for nm in ("gC_512k.bin", "gA_12m.bin"):
                with open(f"{d}/{nm}", "wb") as fh:
                    fh.write(b"x" * 64)
            env = dict(os.environ, VQ_PLAN=PLAN_G, MSYS_NO_PATHCONV="1")
            env.pop("VQLAB_SESSION", None)
            p = subprocess.run([BASH, "-c", f'. "{CONDUITE_G}" && preparer_seance "{d}" 32'], env=env, capture_output=True,
                               text=True, encoding="utf-8", errors="replace", timeout=120)
            self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
            p = subprocess.run([BASH, "-c", f'. "{d}/env_G.sh" && emission_etat'], env=env, capture_output=True,
                               text=True, encoding="utf-8", errors="replace", timeout=120)
            self.assertEqual(p.returncode, 2, p.stdout + p.stderr)
            self.assertIn("aucune émission en cours", p.stdout)
        finally:
            shutil.rmtree(os.path.dirname(d), ignore_errors=True)


class T18SeanceGRelecture(unittest.TestCase):
    """Non-régression des défauts d'outil relevés par la relecture adverse du lot G0 (2026-12-06), contre
    les faux : prise sans jeu passée pour filmée ; prise « à vérifier » jamais jugée pour la continuité de
    l'émission ; rapatriement de fin concurrent d'une prise (verrou de séance, code 30) ; écran à 60 Hz ;
    journal réécrit vu « vivant » ; fichier émis ≠ registre ; double lancement ; arrêt après --duration."""

    def test_prise_sans_jeu_reprise_bis(self):
        g = GBanc("g-sansjeu")
        try:
            rc, out = g.op("emission_demarrer GC go")
            self.assertEqual(rc, 0, out)
            g.ph.ctl(fail_match={"CAPTURE": 1})        # envoi de CAPTURE en échec : aucun jeu sur le téléphone
            rc, out = g.op("cap GC-E4")
            self.assertEqual(rc, 20, out)
            self.assertIn("capture À VÉRIFIER", out.splitlines()[-1])
            self.assertIn("NE PAS relancer la même cap", out)
            rc, out = g.op("cap GC-E4")                # « la même cap » : refus explicite, consigne -bis
            self.assertEqual(rc, 1, out)
            self.assertIn("existe déjà", out)
            self.assertIn("cap GC-E4 --suffix bis", out)
            rc, out = g.op("reste GC-E4")
            self.assertIn("À VÉRIFIER : GC-E4", out)
            rc, out = g.op("fin")
            self.assertEqual(rc, 0, out)
            last = out.rstrip().splitlines()[-1]
            self.assertIn("À REFAIRE (--suffix bis, une fois) : GC-E4 (aucun jeu enregistré)", last)
            self.assertNotIn("tout est rapatrié", out)
            rc, out = g.op("reste GC-E4")
            self.assertIn("À REPRENDRE EN « -bis » : GC-E4", out)
            self.assertNotIn("toutes filmées", out)
            rc, out = g.op("a_refaire")
            self.assertIn("GC-E4 (aucun jeu enregistré)", out)
            rc, out = g.op("groupe 1")
            self.assertIn("GC-E4 : sans jeu", out)
            rc, out = g.op("cap GC-E4 --suffix bis")
            self.assertEqual(rc, 0, out)
            rc, out = g.op("fin")
            self.assertEqual(rc, 0, out)
            self.assertNotIn("À REFAIRE", out.rstrip().splitlines()[-1])
            rc, out = g.op("reste GC-E4")
            self.assertIn("reste : toutes filmées", out)
            self.assertIn("GC-E4-bis", out)
            rc, out = g.op("a_refaire")
            self.assertEqual(out.strip(), "", out)
        finally:
            g.cleanup()

    def test_a_verifier_continuite_jugee_a_posteriori(self):
        g = GBanc("g-averifier")
        try:
            rc, out = g.op("emission_demarrer GC go")
            self.assertEqual(rc, 0, out)
            # 1. adb hors ligne jusqu'au délai, émetteur VIVANT : « à vérifier », puis continuité établie par fin.
            g.ph.ctl(offline_during_burst=[0.3, 3600])
            rc, out = g.op("cap GC-E4", VQ_BURST_LIMIT="6")
            self.assertEqual(rc, 20, out)
            self.assertIn("À VÉRIFIER", out)
            self.assertFalse(os.path.exists(g.ph.run_dir("GC-E4") + "/emission_prise.json"))
            g.ph.ctl(_offline_win=None)
            rc, out = g.op("fin")
            self.assertEqual(rc, 0, out)
            self.assertIn("continuité établie a posteriori", out)
            pr = rjson(g.ph.run_dir("GC-E4") + "/emission_prise.json")
            self.assertTrue(pr["identite_ok"], pr)
            self.assertIn("a posteriori", pr["jugement"])
            crit = {i["critere"]: i["verdict"] for i in rjson(g.ph.run_dir("GC-E4") + "/check.json")["criteria"]}
            self.assertEqual(crit["émission continue (avant et après la prise)"], "OK", crit)
            # 2. même chose, mais l'émetteur MEURT pendant la rafale : continuité NON établie, prise en ÉCHEC.
            g.ph.ctl(offline_during_burst=[0.3, 3600], touch_on_capture=g.crash)
            rc, out = g.op("cap GC-E1", VQ_BURST_LIMIT="6")
            self.assertEqual(rc, 20, out)
            g.ph.ctl(_offline_win=None)
            rc, out = g.op("fin")
            self.assertEqual(rc, 0, out)
            self.assertIn("À REFAIRE (--suffix bis, une fois) : GC-E1 (contrôle en ÉCHEC)", out.rstrip().splitlines()[-1])
            pr = rjson(g.ph.run_dir("GC-E1") + "/emission_prise.json")
            self.assertFalse(pr["identite_ok"], pr)
            self.assertIn("NON ÉTABLIE", pr["identite"])
            crit = {i["critere"]: i["verdict"] for i in rjson(g.ph.run_dir("GC-E1") + "/check.json")["criteria"]}
            self.assertEqual(crit["émission continue (avant et après la prise)"], "ÉCHEC", crit)
            self.assertIn("emission_rompue", rjson(g.ph.run_dir("GC-E1") + "/finish.json")["stages"])
            rc, out = g.op("a_refaire")
            self.assertIn("GC-E1 (contrôle en ÉCHEC)", out)
        finally:
            g.cleanup()

    def test_verrou_de_seance(self):
        g = GBanc("g-verrou")
        try:
            rc, out = g.op("emission_demarrer GC go")
            self.assertEqual(rc, 0, out)
            # 1. Verrou tenu par un processus VIVANT (un « fin » en arrière-plan) : cadrer, cap et fin refusés (30).
            holder = subprocess.Popen([BASH, "-c", 'echo "$$"; read -r x'], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                      text=True)
            pid = holder.stdout.readline().strip()
            lock = g.ph.sess + "/.lab-run.verrou"
            os.makedirs(lock)
            with open(lock + "/info", "w", encoding="utf-8", newline="\n") as fh:
                fh.write(f"{pid}\n2026-12-06T12:00:00\n--finish sess\n")
            try:
                for cmd in ("cap GC-E4", "cadrer GC-E4", "fin"):
                    rc, out = g.op(cmd, FAKE_RX_IMAGES=json.dumps({"echelle": 0.95 / 6}))
                    self.assertEqual(rc, 30, (cmd, out))
                    self.assertIn("ATTENDRE", out)
                self.assertFalse(os.path.exists(g.ph.run_dir("GC-E4")))
                self.assertNotIn("CAPTURE", g.ph.commands())
            finally:
                holder.stdin.close()
                holder.wait(timeout=30)
                holder.stdout.close()
            # 2. Verrou orphelin (processus disparu) : repris ; libéré à la sortie.
            rc, out = g.op("cap GC-E4")
            self.assertEqual(rc, 0, out)
            self.assertFalse(os.path.exists(lock))
            # 3. Deux lab-run.sh réels : « fin » lancé pendant une prise est refusé (30), la prise aboutit.
            e = dict(g.ph.env)
            p = subprocess.Popen([BASH, "-c", f'. "{g.ph.sess}/env_G.sh" && cap GC-E1'], env=e, stdout=subprocess.PIPE,
                                 stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
            t0 = time.time()
            while not os.path.exists(lock) and time.time() - t0 < 60:
                time.sleep(0.1)
            rc, out = g.op("fin")
            self.assertEqual(rc, 30, out)
            cap_out = p.communicate(timeout=600)[0]
            self.assertEqual(p.returncode, 0, cap_out)
            rc, out = g.op("fin")
            self.assertEqual(rc, 0, out)
            self.assertEqual(g.ph.sets(), [])
        finally:
            g.cleanup()

    def test_ecran_a_60_hz_refuse(self):
        g = GBanc("g-60hz")
        try:
            g.ph.set_hdr(False, hz=60.0)                # écran annoncé à 60 Hz : refus avant tout lancement
            rc, out = g.op("emission_demarrer GC go")
            self.assertEqual(rc, 25, out)
            self.assertIn("120 Hz", out)
            self.assertFalse(os.path.exists(g.ph.sess + "/emissions"))
            g.ph.set_hdr(False)                         # annoncé à 120 Hz, mais l'émetteur tourne à 60 Hz
            rc, out = g.op("emission_demarrer GC go", FAKE_VQTX_HZ="60")
            self.assertEqual(rc, 25, out)
            self.assertIn("ARRÊTÉE aussitôt", out)
            rc, out = g.op("emission_etat")
            self.assertEqual(rc, 2, out)
            ems = os.listdir(g.ph.sess + "/emissions")
            self.assertEqual(len(ems), 1, ems)
            em = rjson(f"{g.ph.sess}/emissions/{ems[0]}/emission.json")
            self.assertEqual(em["etat"], "refusée (cadence)")
            rc, out = g.op("emission_demarrer GC go")
            self.assertEqual(rc, 0, out)
            rc, out = g.op("emission_etat")
            self.assertEqual(rc, 0, out)
            self.assertIn("cadence nominale 20/s, ligne start", out)
            # Consignes dites à voix haute (écran unique couvert par l'émission) : texte dans un fichier ici.
            voix = g.ph.root + "/voix.txt"
            rc, out = g.op("cadrer GC-E4", FAKE_RX_IMAGES=json.dumps({"echelle": 0.80 / 6}), VQ_G_VOIX_FICHIER=voix)
            self.assertEqual(rc, 28, out)
            out_cadrer = out
            rc, out = g.op("cap GC-E4", VQ_G_VOIX_FICHIER=voix)
            self.assertEqual(rc, 0, out)
            with open(voix, encoding="utf-8") as fh:
                dit = fh.read()
            # Voix : seulement l'action, arrondie au centimètre ; la consigne complète reste écrite.
            self.assertIn("Approchez-vous de 6 centimètres.", dit)
            self.assertNotIn("chelle", dit)
            self.assertIn("CONSIGNE : rapprochez-vous de l'écran d'environ 6,0 cm (échelle", out_cadrer)
            self.assertIn("Ne bougez plus. Je filme, jusqu'au mot fini.", dit)   # annonce courte (ac2114f)
            self.assertIn("Fini. Vous pouvez bouger.", dit)
            rc, out = g.op("fin")
            self.assertEqual(rc, 0, out)
            crit = {i["critere"]: i["verdict"] for i in rjson(g.ph.run_dir("GC-E4") + "/check.json")["criteria"]}
            self.assertEqual(crit.get("cadence d'états de l'émetteur = registre"), "OK", crit)
        finally:
            g.cleanup()

    def test_integrite_registre_journal_et_arret_seul(self):
        g = GBanc("g-integrite")
        try:
            gc = g.ph.sess + "/gC_512k.bin"
            with open(g.ph.sess + "/fichiers_sha256.txt", "w", encoding="utf-8", newline="\n") as fh:
                fh.write("0" * 64 + "  gC_512k.bin\n")
            rc, out = g.op("emission_demarrer GC go")   # fichier ≠ registre : rien n'est lancé
            self.assertEqual(rc, 2, out)
            self.assertIn("≠ registre", out)
            self.assertFalse(os.path.exists(g.ph.sess + "/emissions"))
            with open(g.ph.sess + "/fichiers_sha256.txt", "w", encoding="utf-8", newline="\n") as fh:
                fh.write(sha256_of(gc) + "  gC_512k.bin\n")
            rc, out = g.op("emission_demarrer GC go")
            self.assertEqual(rc, 0, out)
            # Journal réécrit par un tiers : prise refusée ET émission déclarée inutilisable (plus de boucle sur 29).
            em = g.em()
            time.sleep(1.0)
            with open(em["txlog"], "r+b") as fh:
                fh.truncate(0)
            rc, out = g.op("cap GC-E4")
            self.assertEqual(rc, 29, out)
            rc, out = g.op("emission_etat")
            self.assertEqual(rc, 1, out)
            self.assertIn("INUTILISABLE", out)
            rc, out = g.op("emission_arreter")
            self.assertIn(rc, (0, 1), out)
            # Émetteur arrêté SEUL (--duration atteinte) : emission_arreter rend 0, « fin constatée ».
            rc, out = g.op('_g _g_py "$G_EMI" start --session "$VQLAB_SESSION" --program c2:3x4,c2:2x3,c4:3x4,c8:0x5 '
                           '--hold 6 --file "$VQLAB_SESSION/gC_512k.bin" --display 1 --label GC --countdown 0 '
                           '--duration-max 2 --go')
            self.assertEqual(rc, 0, out)
            time.sleep(5.0)
            rc, out = g.op("emission_arreter")
            self.assertEqual(rc, 0, out)
            self.assertIn("fin constatée", out)
        finally:
            g.cleanup()

    def test_double_lancement(self):
        g = GBanc("g-double")
        try:
            e = dict(g.ph.env)
            ps = [subprocess.Popen([BASH, "-c", f'. "{g.ph.sess}/env_G.sh" && emission_demarrer GC go'], env=e,
                                   stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8",
                                   errors="replace") for _ in range(2)]
            outs = [p.communicate(timeout=300)[0] for p in ps]
            self.assertEqual(sorted(p.returncode for p in ps), [0, 29], outs)
            self.assertFalse(any("Traceback" in o for o in outs), outs)
            vivantes = [x for x in os.listdir(g.ph.sess + "/emissions")
                        if rjson(f"{g.ph.sess}/emissions/{x}/emission.json")["etat"] == "vivante"]
            self.assertEqual(len(vivantes), 1, os.listdir(g.ph.sess + "/emissions"))
            self.assertFalse(os.path.exists(g.ph.sess + "/.emission-lancement"))
            rc, out = g.op("emission_arreter")
            self.assertEqual(rc, 0, out)
        finally:
            g.cleanup()


class T19AnalyseG(unittest.TestCase):
    """Analyse d'APRÈS la séance G (research/reports/data/g_seance/analyse_G.py, research/tools/ff1h_croise_bilan.py) sur
    des résumés fast-decode FABRIQUÉS (TEST de la chaîne, aucune mesure ; relecture du lot G0) : première
    prise valide de chaque récepteur (reprise « -bis »), point 4 de G-C sur les types admis, cohérence du
    registre. Décisions du 2026-12-06 (D1 à D5, plan R-9) : contiguïté par RANG (E5' et E5 de même rang),
    P en lecture retenue ET en lecture stricte avec la phrase de D3, clause (a) sur la GMI AVEC égaliseur
    (ff1run_eq ; absente : « non jugeable (a) », jamais admis), GC-E1 à 19 s, décisions tranchées."""
    DEPOT = os.path.dirname(os.path.dirname(LAB)).replace("\\", "/")
    GSEANCE = DEPOT + "/research/reports/data/g_seance"
    BILAN = DEPOT + "/research/tools/ff1h_croise_bilan.py"
    NET = {"c2:3": (400.3, 4), "c2:2": (254.3, 3), "c4:3": (94.1, 4), "c8:0": (11.3, 5)}
    GMI_HAUTE = {"c2:3": 0.95, "c2:2": 0.95, "c4:3": 0.95, "c8:0": 0.95}

    def typ(self, t, blocs, perdus):
        n, k = self.NET[t]
        c, code = t[1:].split(":")
        return {"type": t, "cell_px": int(c), "code": int(code), "known": True, "loss_pct": 100.0 * perdus / blocs,
                "net_d5_kio_s": n, "residues": k, "period": 16, "blocks_4_markers": blocs, "lost_4_markers": perdus,
                "blocks_decoded": blocs - perdus, "states_shown": 1, "blocks_shown": blocs, "delivered_kio_s": n}

    @staticmethod
    def rejeu(dossier, gmi, colonne=None, egaliseur=False, verdict=None):
        """types_rejeu.csv FABRIQUÉ au format de ff1-run (colonnes de ff1run.rs ; --neighbor-eq : GMI sans
        égaliseur, GMI des cellules codées (clause (a)) et son nombre de cellules, puis egaliseur = oui) ;
        colonne : nom donné à la colonne de GMI jugée (renommage simulé) ; verdict : verdict.json écrit à côté."""
        os.makedirs(dossier, exist_ok=True)
        with open(dossier + "/types_rejeu.csv", "w", encoding="utf-8", newline="\n") as fh:
            if egaliseur:
                fh.write("type,cellule,code,etats_evalues,blocs_affiches,produit_decodes,produit_pertes_pct,reel_corrects,"
                         f"coset_corrects,gmi_bits,cellules_gmi,gmi_sans_egaliseur_bits,"
                         f"{colonne or 'gmi_cellules_codees_bits'},cellules_codees_gmi,egaliseur\n")
            else:
                fh.write("type,cellule,code,etats_evalues,blocs_affiches,produit_decodes,produit_pertes_pct,reel_corrects,"
                         f"coset_corrects,{colonne or 'gmi_bits'},cellules_gmi\n")
            for t, g in gmi.items():
                c, code = t[1:].split(":")
                fh.write(f"{t},{c},{code},10,100,100,0.0,100,100,"
                         + (f"{g + 5e-5:.6f},1000,0.700000,{g:.6f},900,oui" if egaliseur else f"{g:.6f},1000") + "\n")
        if verdict is not None:
            wjson(dossier + "/verdict.json", verdict)

    @staticmethod
    def verdict_eq(x, **change):
        """verdict.json FABRIQUÉ de ff1-run --neighbor-eq --fast-decode <x>/dec_eq/rapport (champs de ff1run.rs) :
        concordant par défaut ; change : exit_code, states_disagree, identical, neighbor_eq, rapport."""
        v = {"egaliseur": "oui", "exit_code": change.get("exit_code", 0), "verdict": "RÉFÉRENCE COHÉRENTE",
             "agreement": {"states": 40, "states_disagree": change.get("states_disagree", 0), "calib_diff": 0},
             "fast_decode": {"compared": 40, "identical": change.get("identical", 40),
                             "neighbor_eq": change.get("neighbor_eq", True),
                             "rapport": change.get("rapport", f"{x}/dec_eq/rapport")}}
        return v

    def seance(self, bis, gmi_eq="haute", colonne=None, marque=True, changer=None, verdicts=None):
        """Séance fabriquée (SIMULATION au flou 0,4 recopiée : E5' refuse c8:0, 60 / 1 089 ; E5 l'admet) ;
        gmi_eq : « haute » (toutes les prises), None (aucun ff1run_eq), ou {type : GMI} pour E1 seul ;
        changer(prises) : modifie les prises fabriquées (scénarios de contiguïté) ; verdicts : {récepteur :
        {champ : valeur}} écarts du verdict.json de ff1run_eq (concordant sinon)."""
        S = tempfile.mkdtemp(prefix="g-analyse-", dir=WORK).replace("\\", "/")
        shutil.copy(self.GSEANCE + "/registre_G.json", S)
        reg = rjson(S + "/registre_G.json")
        sha = reg["fichiers"]["gC_512k.bin"]["sha256"]
        os.makedirs(S + "/emissions/EM1")
        tx = S + "/emissions/EM1/txlog.jsonl"
        with open(tx, "w", encoding="utf-8") as fh:
            fh.write(json.dumps({"type": "start"}) + "\n")
        wjson(S + "/emissions/EM1/emission.json", {"etat": "arrêtée", "program": GC_PROG, "file": {"sha256": sha},
                                                   "txlog": tx})
        tous = [self.typ("c2:3", 5000, 0), self.typ("c2:2", 4000, 0), self.typ("c4:3", 1200, 0), self.typ("c8:0", 1089, 0)]
        prises = {"GC-E1": ("3840x2160", "PASS", "OK", tous, 10),
                  "GC-E3": ("1920x1080", "PASS", "OK", [self.typ("c4:3", 4060, 0), self.typ("c8:0", 1089, 0)], 20),
                  "GC-E4": ("1280x720", "PASS", "OK", [self.typ("c4:3", 4060, 14), self.typ("c8:0", 1089, 0)], 30),
                  # SIMULATION au flou 0,4 : E5' refuse c8:0 (60 / 1 089) ; E5 l'admet.
                  "GC-E5p": ("640x360", "PASS", "OK", [self.typ("c8:0", 1089, 60)], 40),
                  "GC-E5": ("1280x720", "PASS", "OK", [self.typ("c8:0", 1089, 0)], 50)}
        if bis:
            prises["GC-E3"] = ("1920x1080", "FAIL", "ÉCHEC", prises["GC-E3"][3], 20)
            prises["GC-E3-bis"] = ("1920x1080", "PASS", "OK", prises["GC-E3"][3], 60)
        if changer:
            changer(prises)
        for nom, (taille, statut, ctl, types, t) in prises.items():
            d = f"{S}/{nom}"
            os.makedirs(f"{d}/capture/j1")
            wjson(f"{d}/capture/j1/meta.json", {})
            wjson(f"{d}/run.json", {"profile": "ff1h", "size": taille, "emission": {"id": "EM1"}, "captured_unix": t})
            wjson(f"{d}/check.json", {"verdict": ctl})
            open(f"{d}/tx_log.jsonl", "w").close()
        py = [sys.executable, "-I", "-B", "-X", "utf8"]
        p = subprocess.run(py + [self.GSEANCE + "/analyse_G.py", "--seance", S, "--emission", "EM1"], capture_output=True,
                           text=True, encoding="utf-8")
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        A = f"{S}/analyse/EM1"
        rec = rjson(A + "/recepteurs.json")
        for x in rec["recepteurs"]:
            nom = x["etape"]
            for sous in ("dec_eq", "dec"):
                os.makedirs(f"{A}/{x['dossier']}/{sous}/rapport", exist_ok=True)
                wjson(f"{A}/{x['dossier']}/{sous}/rapport/summary.json",
                      {"status": prises[nom][1], "sha_match": prises[nom][1] == "PASS", "types": prises[nom][3],
                       "useful_kio_s": 100.0, "seconds_useful_to_complete": 10.0})
            if prises[nom][0] == "1920x1080":
                os.makedirs(f"{A}/{x['dossier']}/dec_xd/rapport", exist_ok=True)
                wjson(f"{A}/{x['dossier']}/dec_xd/rapport/summary.json",
                      {"status": prises[nom][1], "sha_match": True, "types": prises[nom][3]})
            tps = {t["type"] for t in prises[nom][3]}
            ver = self.verdict_eq(x["dossier"], **(verdicts or {}).get(x["nom"], {})) if marque else None
            if gmi_eq == "haute":
                self.rejeu(f"{A}/{x['dossier']}/ff1run_eq", {t: g for t, g in self.GMI_HAUTE.items() if t in tps}, colonne,
                           egaliseur=marque, verdict=ver)
            elif isinstance(gmi_eq, dict):
                g = gmi_eq if x["nom"] == "E1" else self.GMI_HAUTE
                self.rejeu(f"{A}/{x['dossier']}/ff1run_eq", {t: v for t, v in g.items() if t in tps}, colonne,
                           egaliseur=marque, verdict=ver)
            # GMI du produit (sans égaliseur), publiée : plus basse, jamais jugée.
            self.rejeu(f"{A}/{x['dossier']}/ff1run", {t: 0.70 for t in tps})
        p = subprocess.run(py + [self.BILAN, "--work", A], capture_output=True, text=True, encoding="utf-8")
        return S, rec, p

    def test_ordre_de_l_echelle_et_reprise_bis(self):
        for bis in (False, True):
            S, rec, p = self.seance(bis)
            try:
                self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
                self.assertEqual([x["nom"] for x in rec["recepteurs"]], ["E1", "E3", "E4", "E5p", "E5"])
                # Décision D3 : E5' et E5 de même rang (5), rangs du registre.
                self.assertEqual([x["rang"] for x in rec["recepteurs"]], [1, 3, 4, 5, 5])
                self.assertEqual(rec["predits_lecteurs"], ["E1", "E2", "E3", "E4", "E5p", "E5"])
                self.assertEqual(rec["regles"]["ordre_E5p_E5"]["choix"], "meme_rang")
                # E5' refuse c8:0 : lecture retenue, E5 compte (P 67,3, r_min E5) ; lecture stricte, le rang 5 ne
                # compte pas (P 7,2, r_min E4). Les deux sont écrites.
                for v in ("types admis SIMULATION", "types admis D-k2, clause (a) avec égaliseur"):
                    self.assertIn(f"plage dynamique SIMULATION ({v}), lecture retenue : P = D(E1) / D(E5) = 760.0 / 11.3 "
                                  "= 67.3", p.stdout)
                    self.assertIn(f"plage dynamique SIMULATION ({v}), lecture stricte : P = D(E1) / D(E4) = 760.0 / "
                                  "105.4 = 7.2", p.stdout)
                self.assertIn("point 2 (E1 et E3 reconstruisent) oui", p.stdout)
                self.assertIn("point 4 (D admis D-k2 (E3) 105.4 ≤ ½ D admis D-k2 (E1) 760.0", p.stdout)
                self.assertIn("point 5 (E3 --types exclude-densest : PASS", p.stdout)
                self.assertIn("ABSENTS du bilan (non filmés ou sans prise valide) : E2 ;", p.stdout)        # E2 non filmé : écrit, verdict incomplet
                e3 = next(x for x in rec["recepteurs"] if x["nom"] == "E3")
                if bis:
                    self.assertEqual(e3["etape"], "GC-E3-bis")
                    self.assertEqual([(x["etape"], x["raison"]) for x in rec["autres_prises"]], [("GC-E3", "contrôle ÉCHEC")])
                    self.assertIn("hors bilan (publiée à part) : GC-E3", p.stdout)
                    with open(f"{S}/analyse/EM1/decoder.sh", encoding="utf-8") as fh:
                        self.assertIn("rx/GC-E3/dec_eq", fh.read())   # publiée : décodée aussi
                else:
                    self.assertEqual(e3["etape"], "GC-E3")
            finally:
                shutil.rmtree(S, ignore_errors=True)

    def test_deux_lectures_et_phrase_D3_dans_le_bilan_json(self):
        S, rec, p = self.seance(False)
        try:
            self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
            b = rjson(f"{S}/analyse/EM1/bilan.json")
            pl = b["plages"]["0"]["types admis D-k2, clause (a) avec égaliseur"]
            self.assertEqual((pl["lecture"], pl["r_min"], round(pl["P"], 1)), ("retenue", "E5", 67.3))
            self.assertEqual((pl["stricte"]["r_min"], round(pl["stricte"]["P"], 1)), ("E4", 7.2))
            e5p = next(r for r in b["recepteurs"] if r["nom"] == "E5p")
            e5 = next(r for r in b["recepteurs"] if r["nom"] == "E5")
            v = "types admis D-k2, clause (a) avec égaliseur"
            self.assertEqual(e5p["comptes_D_k7"][v], {"retenue": False, "stricte": False})
            self.assertEqual(e5["comptes_D_k7"][v], {"retenue": True, "stricte": False})
            # Phrase de la décision D3, identique dans le registre, le script de gel et le bilan (texte et JSON).
            reg = rjson(self.GSEANCE + "/registre_G.json")
            d3 = next(d for d in reg["decisions"] if d["cle"] == "ordre_E5p_E5")
            self.assertEqual(b["lectures_P"]["decision"], d3["raison"])
            self.assertEqual(b["lectures_P"]["precision"], d3["precision"])
            self.assertIn(d3["raison"], p.stdout)
            self.assertIn("2026-12-06 après la SIMULATION au flou 0,4, où E5' refuse c8:0 et E5 l'admet", p.stdout)
            self.assertIn("lecture stricte : le rang ne compte que si TOUS ses récepteurs filmés comptent", p.stdout)
            # GMI publiée sans égaliseur : affichée, jamais jugée.
            self.assertIn("GMI par type sans égaliseur", p.stdout)
            self.assertEqual(e5["types"][0]["gmi_produit"], 0.7)
        finally:
            shutil.rmtree(S, ignore_errors=True)

    def test_clause_a_non_jugeable_sans_gmi_egaliseur(self):
        """D1 : sans ff1run_eq, aucun type n'est admis par D-k2 (« non jugeable (a) ») ; la plage D-k2 est non
        calculable ; la lecture sans la clause (a) reste publiée à côté."""
        S, rec, p = self.seance(False, gmi_eq=None)
        try:
            self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
            b = rjson(f"{S}/analyse/EM1/bilan.json")
            for r in b["recepteurs"]:
                for t in r["types"]:
                    self.assertNotEqual(t["admis_D_k2"], "oui", (r["nom"], t))
                    if t["admis_simulation"] == "oui":
                        self.assertEqual(t["admis_D_k2"], "non jugeable (a)", (r["nom"], t))
                self.assertEqual(r["D_admis_D_k2"], 0.0)
            self.assertIn("plage dynamique SIMULATION (types admis D-k2, clause (a) avec égaliseur), lecture retenue : "
                          "non calculable", p.stdout)
            self.assertIn("plage dynamique SIMULATION (types admis SIMULATION), lecture retenue : P = D(E1) / D(E5)",
                          p.stdout)
            self.assertIn("GMI avec égaliseur absente ; admis D-k2 non jugeable (a)", p.stdout)
            self.assertIn("point 4 (D admis D-k2 (E3) 0.0", p.stdout)
        finally:
            shutil.rmtree(S, ignore_errors=True)

    def test_clause_a_refuse_c2_3_et_colonne_absente(self):
        # GMI avec égaliseur de c2:3 en E1 : 0,80 → R / GMI = 0,833 > 0,80 : c2:3 refusé par D-k2, admis sans (a).
        S, rec, p = self.seance(False, gmi_eq={"c2:3": 0.80, "c2:2": 0.95, "c4:3": 0.95, "c8:0": 0.95})
        try:
            self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
            b = rjson(f"{S}/analyse/EM1/bilan.json")
            e1 = next(r for r in b["recepteurs"] if r["nom"] == "E1")
            c23 = next(t for t in e1["types"] if t["type"] == "c2:3")
            self.assertEqual((c23["clause_a"], c23["admis_D_k2"], c23["admis_simulation"]), ("non", "non", "oui"))
            self.assertAlmostEqual(c23["R_sur_gmi_egaliseur"], (2 / 3) / 0.80, places=6)
            self.assertAlmostEqual(e1["D_admis_D_k2"], 254.3 + 94.1 + 11.3, places=6)
        finally:
            shutil.rmtree(S, ignore_errors=True)
        # Colonne de GMI renommée : le bilan s'arrête (code 2) et nomme le point unique d'ajustement.
        S, rec, p = self.seance(False, colonne="gmi")
        try:
            self.assertEqual(p.returncode, 2, p.stdout + p.stderr)
            self.assertIn("POINT UNIQUE D'AJUSTEMENT", p.stderr)
        finally:
            shutil.rmtree(S, ignore_errors=True)
        # ff1run_eq sans la marque « egaliseur = oui » (ff1-run lancé sans --neighbor-eq) : arrêt, jamais admis.
        S, rec, p = self.seance(False, marque=False)
        try:
            self.assertEqual(p.returncode, 2, p.stdout + p.stderr)
            self.assertIn("SANS --neighbor-eq", p.stderr)
        finally:
            shutil.rmtree(S, ignore_errors=True)

    def test_clause_a_non_recevable_si_le_rejeu_n_est_pas_la_chaine_du_verdict(self):
        """D1, relecture du lot G0-bis : ff1-run au code 4 (rejeu ≠ produit) écrit types_rejeu.csv avec egaliseur =
        oui ; le bilan lit ff1run_eq/verdict.json et rend toute la prise « non jugeable (a) », motif publié."""
        cas = {"code 4": {"exit_code": 4, "states_disagree": 30},
               "fast-decode non identique": {"identical": 30},
               "rapport sans égaliseur": {"neighbor_eq": False},
               "autre rapport": {"rapport": "rx/GC-E1/dec/rapport"}}
        for quoi, chg in cas.items():
            S, rec, p = self.seance(False, verdicts={"E1": chg})
            try:
                self.assertEqual(p.returncode, 0, quoi + p.stdout + p.stderr)     # verdict de fichier : inchangé
                b = rjson(f"{S}/analyse/EM1/bilan.json")
                e1 = next(r for r in b["recepteurs"] if r["nom"] == "E1")
                self.assertFalse(e1["gmi_egaliseur_recevable"], quoi)
                self.assertIn("NON RECEVABLE", e1["gmi_egaliseur_motif"], quoi)
                for t in e1["types"]:
                    self.assertEqual((t["clause_a"], t["admis_D_k2"]), ("non jugeable (a)", "non jugeable (a)"), (quoi, t))
                    self.assertEqual(t["admis_simulation"], "oui", (quoi, t))
                self.assertEqual(e1["D_admis_D_k2"], 0.0, quoi)
                self.assertIn("clause (a) non jugeable pour toute la prise : GMI avec égaliseur NON RECEVABLE", p.stdout)
                # Sans E1 admis par D-k2 : plage D-k2 non calculable ; la lecture sans (a) reste publiée.
                self.assertIn("plage dynamique SIMULATION (types admis D-k2, clause (a) avec égaliseur), lecture retenue "
                              ": non calculable", p.stdout)
                self.assertIn("plage dynamique SIMULATION (types admis SIMULATION), lecture retenue : P = D(E1) / D(E5) "
                              "= 760.0 / 11.3 = 67.3", p.stdout)
                # Les autres prises restent jugées.
                e3 = next(r for r in b["recepteurs"] if r["nom"] == "E3")
                self.assertTrue(e3["gmi_egaliseur_recevable"])
            finally:
                shutil.rmtree(S, ignore_errors=True)
        # verdict.json absent : non recevable aussi.
        S, rec, p = self.seance(False)
        try:
            A = f"{S}/analyse/EM1"
            e1 = next(x for x in rec["recepteurs"] if x["nom"] == "E1")
            os.remove(f"{A}/{e1['dossier']}/ff1run_eq/verdict.json")
            p = subprocess.run([sys.executable, "-I", "-B", "-X", "utf8", self.BILAN, "--work", A], capture_output=True,
                               text=True, encoding="utf-8")
            b = rjson(f"{A}/bilan.json")
            r1 = next(r for r in b["recepteurs"] if r["nom"] == "E1")
            self.assertIn("verdict.json absent ou illisible", r1["gmi_egaliseur_motif"])
            self.assertEqual(r1["D_admis_D_k2"], 0.0)
        finally:
            shutil.rmtree(S, ignore_errors=True)
        # GMI « sans égaliseur » marquée egaliseur = oui (ff1-run lancé avec --neighbor-eq dans ff1run/) : arrêt.
        S, rec, p = self.seance(False)
        try:
            A = f"{S}/analyse/EM1"
            e1 = next(x for x in rec["recepteurs"] if x["nom"] == "E1")
            self.rejeu(f"{A}/{e1['dossier']}/ff1run", {"c2:3": 0.7}, egaliseur=True)
            p = subprocess.run([sys.executable, "-I", "-B", "-X", "utf8", self.BILAN, "--work", A], capture_output=True,
                               text=True, encoding="utf-8")
            self.assertEqual(p.returncode, 2, p.stdout + p.stderr)
            self.assertIn("AVEC --neighbor-eq", p.stderr)
        finally:
            shutil.rmtree(S, ignore_errors=True)

    def _plages(self, p, S):
        """(P, r_min) des deux lectures de la variante D-k2 complète (bilan.json), et le texte."""
        b = rjson(f"{S}/analyse/EM1/bilan.json")
        pl = b["plages"]["0"]["types admis D-k2, clause (a) avec égaliseur"]
        arrondi = (lambda v: None if v is None else round(v, 1))
        return (arrondi(pl["P"]), pl["r_min"]), (arrondi(pl["stricte"]["P"]), pl["stricte"]["r_min"]), b

    def test_contiguite_bout_en_bout_filmes_sans_prise_valide(self):
        """Relecture du lot G0-bis (constats 6, 11, 12) : contiguïté de D-k7 par le BILAN, de bout en bout, sur les
        scénarios de la relecture (E5' refuse c8:0 dans la séance fabriquée de base). Un récepteur FILMÉ sans prise
        valide compte comme filmé ne comptant pas (jamais retiré) ; sans E1 valide, P non calculable."""
        def echec(nom, taille, t):
            return lambda pr: pr.__setitem__(nom, (taille, "FAIL", "ÉCHEC", pr[nom][3], t))

        def ko(nom, taille, t):
            return lambda pr: pr.__setitem__(nom, (taille, "PASS", "OK", [self.typ("c8:0", 1089, 60)], t))
        scenarios = {
            # nom : (changer, (P retenue, r_min), (P stricte, r_min), filmés sans prise valide)
            "base (E5' refusé, E5 admis)": (None, (67.3, "E5"), (7.2, "E4"), []),
            "E4 refusé": (ko("GC-E4", "1280x720", 30), (7.2, "E3"), (7.2, "E3"), []),
            "E4 en ÉCHEC seul": (echec("GC-E4", "1280x720", 30), (7.2, "E3"), (7.2, "E3"), ["E4"]),
            "E5' en ÉCHEC seul": (echec("GC-E5p", "640x360", 40), (67.3, "E5"), (7.2, "E4"), ["E5p"]),
            "E5' non filmé": (lambda pr: pr.pop("GC-E5p"), (67.3, "E5"), (67.3, "E5"), []),
            "E1 en ÉCHEC seul": (echec("GC-E1", "3840x2160", 10), (None, None), (None, None), ["E1"]),
            "E1 non filmé": (lambda pr: pr.pop("GC-E1"), (None, None), (None, None), []),
        }
        for quoi, (chg, retenue, stricte, sp) in scenarios.items():
            S, rec, p = self.seance(False, changer=chg)
            try:
                self.assertIn(p.returncode, (0, 1), quoi + p.stdout + p.stderr)
                self.assertEqual([x["nom"] for x in rec.get("filmes_sans_prise_valide", [])], sp, quoi)
                r, s, b = self._plages(p, S)
                self.assertEqual((r, s), (retenue, stricte), quoi + "\n" + p.stdout)
                for x in sp:
                    rx = next(y for y in b["recepteurs"] if y["nom"] == x)
                    self.assertEqual(rx["statut"], "ÉCHEC", quoi)
                    for v in rx["comptes_D_k7"].values():
                        self.assertEqual(v, {"retenue": False, "stricte": False}, quoi)
                    self.assertIn(f"filmé sans prise valide, ne compte pas : {x}", p.stdout, quoi)
                if retenue[0] is None:
                    self.assertIn("(types admis D-k2, clause (a) avec égaliseur), lecture retenue : non calculable (le "
                                  "récepteur de rang 1 (E1) est absent du bilan ou sans prise valide", p.stdout, quoi)
                    self.assertIsNone(b["plages"]["0"]["types admis SIMULATION"]["P"], quoi)
            finally:
                shutil.rmtree(S, ignore_errors=True)

    def test_decoder_sh_gmi_avec_et_sans_egaliseur(self):
        S, rec, p = self.seance(False)
        try:
            with open(f"{S}/analyse/EM1/decoder.sh", encoding="utf-8") as fh:
                txt = fh.read()
            for x in rec["recepteurs"]:
                d = x["dossier"]
                self.assertRegex(txt, re.escape(f"--out {d}/ff1run_eq --neighbor-eq --codes affiche --fast-decode "
                                                f"{d}/dec_eq/rapport >"))
                self.assertRegex(txt, re.escape(f"--out {d}/ff1run --codes affiche >"))
                # Le rapport du verdict (dec_eq) est décodé AVANT le ff1-run qui s'y compare.
                self.assertLess(txt.index(f"d {d}/dec_eq "), txt.index(f"--out {d}/ff1run_eq "))
            self.assertEqual(subprocess.run([BASH, "-n", f"{S}/analyse/EM1/decoder.sh"]).returncode, 0)
            # Mêmes sous-dossiers dans analyse_G.py et dans le bilan (point unique d'ajustement).
            with open(self.BILAN, encoding="utf-8") as fh:
                b = fh.read()
            self.assertIn('FF1RUN_EGALISEUR = "ff1run_eq"', b)
            self.assertIn('FF1RUN_PRODUIT = "ff1run"', b)
        finally:
            shutil.rmtree(S, ignore_errors=True)

    def test_contiguite_par_rang_unitaire(self):
        """Lectures retenue et stricte sur des cas fabriqués (fonctions du registre et du bilan)."""
        sys.path.insert(0, self.GSEANCE)
        try:
            import importlib
            gel = importlib.import_module("geler_registre_G")
        finally:
            sys.path.pop(0)
        ordre = ["E1", "E2", "E3", "E4", "E5'", "E5", "E6"]
        rang = gel.RANG_ATTENDU
        tous = {e: True for e in ordre}
        c = gel.compter_par_rang(ordre, rang, dict(tous, E6=False))
        self.assertEqual([c["retenue"][e] for e in ordre], [True] * 6 + [False])
        self.assertEqual(c["retenue"], c["stricte"])
        c = gel.compter_par_rang(ordre, rang, dict(tous, **{"E5'": False}))
        self.assertEqual((c["retenue"]["E5"], c["retenue"]["E5'"], c["retenue"]["E6"]), (True, False, False))
        self.assertEqual((c["stricte"]["E5"], c["stricte"]["E5'"], c["stricte"]["E6"]), (False, False, False))
        c = gel.compter_par_rang(ordre, rang, dict(tous, E3=False))        # trou : rien après E3
        self.assertEqual([c["retenue"][e] for e in ordre], [True, True, False, False, False, False, False])
        # r_min à rang égal : D le plus grand (P la plus petite).
        d = {"E1": 760.0, "E2": 359.8, "E3": 105.5, "E4": 105.4, "E5'": 20.0, "E5": 11.3, "E6": 0.0}
        rmin, autres = gel.r_min_de(ordre, rang, dict(tous, E6=False), d)
        self.assertEqual((rmin, autres), ("E5'", ["E5"]))
        d["E5'"] = 11.3
        self.assertEqual(gel.r_min_de(ordre, rang, dict(tous, E6=False), d), ("E5", ["E5'"]))
        # Mêmes cas par les fonctions du BILAN (deux écritures de la contiguïté : équivalence ; relecture du lot
        # G0-bis, constat 12) ; r_min jamais E1 (rang 1) dans les deux.
        import importlib.util
        spec = importlib.util.spec_from_file_location("ff1h_croise_bilan_t19", self.BILAN)
        bil = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(bil)
        rr = [{"nom": e} for e in ordre]
        rg = {id(r): rang[r["nom"]] for r in rr}
        cas = [dict(tous, E6=False), dict(tous, **{"E5'": False}), dict(tous, E3=False), dict(tous, E4=False),
               dict(tous, E5=False), {e: e == "E1" for e in ordre}, {e: False for e in ordre}, tous]
        for propre in cas:
            g = gel.compter_par_rang(ordre, rang, propre)
            b = bil.compter_par_rang(rr, rg, {id(r): propre[r["nom"]] for r in rr})
            for lecture in ("retenue", "stricte"):
                self.assertEqual({r["nom"]: b[lecture][id(r)] for r in rr}, g[lecture], (propre, lecture))
                for dd in (d, dict(d, E5=20.0), {e: 1.0 for e in ordre}):
                    rg_, au = gel.r_min_de([e for e in ordre if e != "E1"], rang, g[lecture], dd)
                    if rg_ is not None and not g[lecture]["E1"]:
                        rg_, au = None, []
                    rb, ab = bil.r_min_de(rr, rg, b[lecture], {id(r): dd[r["nom"]] for r in rr})
                    self.assertEqual((rb and rb["nom"], [x["nom"] for x in ab]), (rg_, au), (propre, lecture, dd))
        # Seul E1 compte : aucun r_min (P non calculable), dans les deux écritures.
        seul = {e: e == "E1" for e in ordre}
        self.assertEqual(bil.r_min_de(rr, rg, {id(r): seul[r["nom"]] for r in rr}, {id(r): 1.0 for r in rr}), (None, []))

    def test_registre_coherent_et_decisions(self):
        reg = rjson(self.GSEANCE + "/registre_G.json")
        attendus = {"gmi_clause_a": ("D1", "egaliseur"), "definition_4_marqueurs": ("D2", "produit"),
                    "ordre_E5p_E5": ("D3", "meme_rang"), "duree_GC_E1": ("D4", "19"), "type_admis_E5p": ("D5", "garder")}
        self.assertEqual({d["cle"] for d in reg["decisions"]}, set(attendus))
        for dcs in reg["decisions"]:
            # Toutes TRANCHÉES (--figer ne refuse plus pour décision ouverte), datées, motivées.
            self.assertEqual((dcs["nom"], dcs["choix"]), attendus[dcs["cle"]], dcs)
            self.assertIn(dcs["choix"], dcs["options"], dcs)
            self.assertEqual(dcs["date"], "2026-12-06", dcs)
            self.assertTrue(dcs["raison"] and dcs["application"], dcs)
        # Registre figé : il nomme le chemin du commit de la séance G, d'avant le rangement du dépôt
        # (le script est aujourd'hui sous research/tools/) ; check_links.py exempte ce passage.
        self.assertIn("tools/ff1h_croise_bilan.py", reg["git"]["chemins_suivis"])
        self.assertIn("conclusion_imposee", reg["critere_G_complements"])
        # D1 : commande de GMI de la clause (a) avec égaliseur ; GMI du produit publiée.
        self.assertIn("--neighbor-eq", reg["decodage"]["gmi_par_type"])
        self.assertIn("ff1run_eq", reg["decodage"]["gmi_par_type"])
        # Relecture du lot G0-bis : commande reliée au verdict, colonne et recevabilité écrites.
        self.assertIn("--fast-decode <d>/dec_eq/rapport", reg["decodage"]["gmi_par_type"])
        self.assertIn("gmi_cellules_codees_bits", reg["admission_D_k2"]["a_colonne"])
        for champ in ("exit_code 0 ou 6", "agreement.states_disagree = 0", "fast_decode.neighbor_eq"):
            self.assertIn(champ, reg["admission_D_k2"]["a_recevabilite"])
        # Conclusion : les DEUX lectures de P, même égales, puis la phrase de D3 (constat 8).
        cl = reg["critere_G_complements"]["conclusion_clause_P_D3"]
        self.assertIn("MÊME QUAND X = Y", cl["regle"])
        for morceau in ("(lecture retenue, r_min = {r_min_retenue}", "(lecture stricte, r_min = {r_min_stricte}"):
            self.assertIn(morceau, cl["gabarit"])
        d3 = next(d for d in reg["decisions"] if d["cle"] == "ordre_E5p_E5")
        self.assertTrue(cl["gabarit"].endswith(d3["raison"]))
        # Égalité de rang : précision d'application de D3 RETENUE (plus « soumise »), datée, avant le gel.
        retenue = "retenue le 2026-12-06, avant le gel et avant toute capture, par délégation du propriétaire"
        regle = ("à rang égal (E5' et E5), r_min est le récepteur de plus grand D(r) (lecture prudente : elle ne "
                 "gonfle jamais P), l'autre récepteur étant publié à côté")
        egalite = [x for x in d3["precisions_application"] if x.startswith("à rang égal (E5' et E5)")]
        self.assertEqual(len(egalite), 1, d3["precisions_application"])
        for texte in (egalite[0], reg["planchers_D_k7"]["lectures_P"]["r_min_a_rang_egal"], d3["application"]):
            for morceau in (regle, "précision d'application de D3", retenue):
                self.assertIn(morceau, texte)
        self.assertFalse(any("soumise" in x for x in d3["precisions_application"]))
        self.assertNotIn("soumise", reg["planchers_D_k7"]["lectures_P"]["r_min_a_rang_egal"])
        # Textes qui font foi depuis le 2026-12-06, avec l'empreinte de leur section (constat 9).
        self.assertTrue(any("R-9" in t for t in reg["textes"]) and any("Rév. j" in t for t in reg["textes"]))
        self.assertEqual(set(reg["textes_empreintes"]), {"ARCHITECTURES_plan.md R-9", "ADR 0013 Rév. j"})
        self.assertIn("révisé par R-9", reg["plan"]["lignes_R5"])
        # ff1-labreplay gelé : ff1-run --neighbor-eq sondé (TEST, constat 10).
        lr = (reg.get("binaires") or {}).get("ff1-labreplay.exe")
        if lr:
            self.assertTrue(lr["ff1_run_neighbor_eq"]["present"], lr)
        self.assertNotIn("--neighbor-eq", reg["decodage"]["gmi_par_type_publiee"])
        self.assertIn("non jugeable (a)", reg["admission_D_k2"]["a"])
        # D2 : définition opérationnelle de la clause (c).
        self.assertIn("SANS condition sur les cellules observées", reg["admission_D_k2"]["c_definition_operationnelle"])
        # D3 : rangs, deux lectures de P.
        self.assertEqual({e["recepteur"]: e["rang"] for e in reg["echelle_recepteurs"]},
                         {"E1": 1, "E2": 2, "E3": 3, "E4": 4, "E5'": 5, "E5": 5, "E6": 6})
        gc = reg["programmes"]["G-C"]["predictions_0_95"]
        self.assertEqual((gc["lectures_P"]["retenue"]["P"], gc["lectures_P"]["stricte"]["P"]), (67.0, 67.0))
        self.assertEqual(gc["lectures_P"]["retenue"]["r_min"], "E5")
        self.assertEqual(gc["lectures_P"]["retenue"]["meme_rang_comptent"], ["E5'"])
        # D4 : GC-E1 (et GC-E1b) à 19 s ; place exigée révisée ; groupe 1.
        for r in reg["rafales"]:
            if r["etape"] in ("GC-E1", "GC-E1b"):
                self.assertEqual((r["secondes"], r["images"], r["gio"], r["duree_fonction_s"], r["duree_retenue_s"]),
                                 (19.0, 572, 4.42, 17, 19), r)
        self.assertEqual(reg["place_exigee_gio"], {"priorite_1": 17.44, "priorite_le_2": 21.37, "tout": 41.65})
        self.assertEqual({g["groupe"]: g["gio"] for g in reg["groupes"]}[1], 5.91)
        self.assertEqual(next(e for e in reg["echelle_recepteurs"] if e["recepteur"] == "E1")["durees_rafale_s"]["G-C"], 19)
        # D5 : prédiction d'E5' gardée, note de SIMULATION à côté.
        e5p = gc["recepteurs"]["E5'"]
        self.assertEqual(e5p["types_admis_predits"], ["c8:0"])
        self.assertIn("60 / 1 089", e5p["note_D5"])
        # geler_registre_G.py est une pièce versée, figée : elle lit l'arbre d'avant le rangement du
        # dépôt (chemins de son époque). On la rejoue donc sur les fichiers qu'elle lit, extraits de
        # l'objet git du commit cité par le registre (commit_base), le registre et la pièce étant
        # ceux de l'arbre courant. Sans ce commit (export sans historique), NOT RUN dit tel quel.
        commit = reg["git"]["commit_base"]
        depot_git = os.path.dirname(os.path.dirname(LAB))
        if subprocess.run(["git", "-C", depot_git, "cat-file", "-e", commit + "^{commit}"],
                          capture_output=True).returncode != 0:
            self.skipTest(f"geler_registre_G.py --verifier : commit {commit[:12]} du registre absent de ce "
                          "dépôt (export sans historique) : NOT RUN")
        lus = ["docs/reports", "docs/adr/0013-comparaison-des-architectures-multiresolution.md",
               "lab/campaigns/seanceG", "tools/ff1h_croise_bilan.py"]
        with tempfile.TemporaryDirectory(prefix="vq-registre-G-") as tmp:
            archive = subprocess.run(["git", "-C", depot_git, "archive", "--format=tar", commit, "--", *lus],
                                     capture_output=True, check=True).stdout
            with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
                tar.extractall(tmp, filter="data")
            piece = os.path.join(tmp, "docs", "reports", "data", "g_seance", "geler_registre_G.py")
            shutil.copyfile(self.GSEANCE + "/geler_registre_G.py", piece)
            p = subprocess.run([sys.executable, "-I", "-B", "-X", "utf8", piece, "--verifier", "--sans-binaires",
                                "--sans-sources", "--registre", self.GSEANCE + "/registre_G.json"],
                               capture_output=True, text=True, encoding="utf-8", timeout=600)
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        self.assertIn("tout concorde", p.stdout)

if __name__ == "__main__":
    unittest.main()
