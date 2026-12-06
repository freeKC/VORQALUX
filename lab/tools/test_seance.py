#!/usr/bin/env python3
"""Tests SANS TÉLÉPHONE ni plein écran des outils de séance : capturer d'abord, rapatrier ensuite.

Usage (depuis lab/ ou la racine) : python -I -B -X utf8 lab/tools/test_seance.py [-v] [Classe.test]

Un FAUX adb (lab/tools/fakephone/adb, en tête de PATH) joue l'application VORQALUX Lab Capture :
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
non rapatriées.

Environnement : VQLAB (défaut D:/dev/VORQALUX/.target/lab/release/vqlab.exe, utilisé tel quel),
VQ_TEST_TMP (dossier de base, défaut <dépôt>/../work/lab/tmp-tests-seance ; chaque lancement y crée
son propre sous-dossier run-<pid>-…, effacé à la fin),
VQ_SEANCE1_DIR (dossier de la séance 1, LU seulement ; tests sautés s'il manque), VQ_BASH (Git Bash).
"""
import glob
import json
import os
import re
import shutil
import subprocess
import sys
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
BASE = os.environ.get("VQ_TEST_TMP") or os.path.join(os.path.dirname(os.path.dirname(LAB)), "work", "lab",
                                                       "tmp-tests-seance").replace("\\", "/")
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

    def set_hdr(self, on):
        wjson(self.displays, [
            {"index": 0, "gdi_name": "\\\\.\\DISPLAY5", "width": 1920, "height": 1080, "hdr_enabled": False},
            {"index": 1, "gdi_name": "\\\\.\\DISPLAY1", "width": 3200, "height": 2000, "hdr_enabled": on}])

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
        self.assertIn("marqueur coupé, lequel : inconnu — recalage rejeté sur 16 image(s) sur 20", c)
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


REAL_FF1_TXLOG = os.path.join(os.path.dirname(LAB), "docs", "reports", "data", "ff1_L5", "txlog_extrait_paced_c3_t8.jsonl")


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


if __name__ == "__main__":
    unittest.main()
