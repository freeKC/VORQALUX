#!/usr/bin/env python3
"""Tests du déchargement vérifié (mode B) et des contrôles tolérants, SANS RÉSEAU : la destination
est un dossier local (OFFLOAD_SSH=local), les pannes (machine injoignable, transfert interrompu,
copie altérée, espace insuffisant, émetteur en cours) sont injectées dans le transport.

Usage (depuis research/lab/ ou la racine) : python -I -B -X utf8 research/lab/tools/remote/test_offload.py
Données SYNTHÉTIQUES (quelques centaines d'octets) : aucun chiffre n'est une mesure.
"""
import csv
import hashlib
import importlib.util
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stdout

sys.dont_write_bytecode = True  # pas de __pycache__ dans le dépôt
HERE = os.path.dirname(os.path.abspath(__file__))
SEANCE1 = os.path.join(os.path.dirname(HERE), "seance1")


def load(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


VR = load(os.path.join(HERE, "vqremote.py"), "vqremote_sous_test")
CR = load(os.path.join(HERE, "compare_runs.py"), "compare_runs_sous_test")
MR = load(os.path.join(SEANCE1, "multirecepteurs.py"), "multirecepteurs_sous_test")
BI = load(os.path.join(SEANCE1, "bilan.py"), "bilan_sous_test")
CHECK = os.path.join(SEANCE1, "check_run.py")
W, H, N = 8, 4, 3


def sha(p):
    with open(p, "rb") as fh:
        return hashlib.sha256(fh.read()).hexdigest()


def rjson(p):
    with open(p, encoding="utf-8") as fh:
        return json.load(fh)


def wjson(p, obj):
    with open(p, "w", encoding="utf-8") as fh:
        json.dump(obj, fh)


def make_step(session, name, verdict="ALERTE", mode="capture", chroma=False, campaign=None, txlog=False):
    """Étape synthétique : run.json, jeu de captures (luma.raw W×H×N), analyse minimale, check.json."""
    run = os.path.join(session, name)
    setname = f"s1_{name}_000000"
    cap = os.path.join(run, "capture", setname)
    os.makedirs(cap)
    os.makedirs(os.path.join(run, "analyse"))
    rj = {"format": "vqlab-run-1", "step": name.split("-r")[0], "mode": mode, "set": setname,
          "campaign": campaign, "size": f"{W}x{H}", "frames": N, "rate_hz": 30, "screen": "A",
          "screen_wh": "3200x2000", "refresh_hz": 120, "conditions": [], "analyze": True,
          "partial_tour": False, "repetition": 1, "captured_unix": 1, "exposure_us": 8000,
          "analyze_args": ["--exclude-off-target"], "codes_args": ["--interleave", "aucun,etat", "--batch", "3"],
          "txlog": os.path.join(run, "tx_log.jsonl").replace("\\", "/") if txlog else None}
    with open(os.path.join(run, "run.json"), "w", encoding="utf-8") as fh:
        json.dump(rj, fh)
    if txlog:
        with open(os.path.join(run, "tx_log.jsonl"), "w", encoding="utf-8") as fh:
            fh.write('{"k": 1}\n')
    meta = {"width": W, "height": H, "frame_count": N, "chroma": chroma}
    with open(os.path.join(cap, "meta.json"), "w", encoding="utf-8") as fh:
        json.dump(meta, fh)
    with open(os.path.join(cap, "frames.jsonl"), "w", encoding="utf-8") as fh:
        for i in range(N):
            fh.write(json.dumps({"index": i, "sensor_timestamp_ns": i * 33_333_333, "dropped_before": 0}) + "\n")
    with open(os.path.join(cap, "luma.raw"), "wb") as fh:
        fh.write(bytes((i * 37 + len(name)) % 256 for i in range(W * H * N)))
    if chroma:
        with open(os.path.join(cap, "chroma.raw"), "wb") as fh:
            fh.write(bytes((i * 11) % 256 for i in range((W // 2) * (H // 2) * 2 * N)))
    with open(os.path.join(cap, "stats.json"), "w", encoding="utf-8") as fh:
        json.dump({"ok": True}, fh)
    with open(os.path.join(cap, "pull.json"), "w", encoding="utf-8") as fh:
        json.dump({"verified_sizes": True, "bytes": W * H * N, "seconds": 1, "mib_s": 1}, fh)
    with open(os.path.join(run, "analyse", "report.json"), "w", encoding="utf-8") as fh:
        json.dump({"frames_analyzed": N, "frames_locked": N, "frames_identified": N, "warnings": []}, fh)
    with open(os.path.join(run, "analyse", "conditions.csv"), "w", encoding="utf-8", newline="") as fh:
        csv.writer(fh).writerow(["label", "modulation", "states_displayed"])
    with open(os.path.join(run, "check.json"), "w", encoding="utf-8") as fh:
        json.dump({"verdict": verdict}, fh)
    return run, os.path.join(cap, "luma.raw")


def check(run):
    p = subprocess.run([sys.executable, "-I", "-B", "-X", "utf8", CHECK, run, "--quiet"], capture_output=True)
    with open(os.path.join(run, "check.json"), encoding="utf-8") as fh:
        chk = json.load(fh)
    crit = {i["critere"]: i for i in chk["criteria"]}
    return p.returncode, chk, crit


def vr(*argv):
    buf = io.StringIO()
    with redirect_stdout(buf):
        rc = VR.main(list(argv))
    return rc, buf.getvalue()


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="vq_offload_test_")
        self.session = os.path.join(self.tmp, "seance-test")
        self.dest = os.path.join(self.tmp, "dest")
        os.makedirs(self.session)
        self.camp = os.path.join(self.tmp, "campagne.json")
        with open(self.camp, "w", encoding="utf-8") as fh:
            json.dump({"conditions": []}, fh)
        self.env = {k: os.environ.get(k) for k in ("OFFLOAD_SSH", "OFFLOAD_DIR", "OFFLOAD_MARGIN_GIB", "OFFLOAD_ALLOW_TX")}
        os.environ.update({"OFFLOAD_SSH": "local", "OFFLOAD_DIR": self.dest, "OFFLOAD_MARGIN_GIB": "0"})
        os.environ.pop("OFFLOAD_ALLOW_TX", None)
        self._tx = VR.tx_running
        VR.tx_running = lambda: False
        self._lt = VR.LocalTransport

    def tearDown(self):
        VR.tx_running = self._tx
        VR.LocalTransport = self._lt
        for k, v in self.env.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v
        shutil.rmtree(self.tmp, ignore_errors=True)

    def step(self, name="A-m6", **kw):
        kw.setdefault("campaign", self.camp)
        return make_step(self.session, name, **kw)

    def remote(self, run, rel):
        return os.path.join(self.dest, os.path.basename(self.session), os.path.basename(run), *rel.split("/"))


class OffloadTests(Base):
    def test_offload_verifies_then_deletes_and_check_accepts(self):
        run, luma = self.step()
        rc0, chk0, _ = check(run)
        self.assertEqual(rc0, 0)
        orig = sha(luma)
        rc, out = vr("offload", run)
        self.assertEqual(rc, 0, out)
        self.assertFalse(os.path.exists(luma), "brut local supprimé après vérification")
        oj = rjson(os.path.join(run, "offload.json"))
        self.assertTrue(oj["verified"])
        ent = {f["path"]: f for f in oj["files"]}
        rel = f"capture/{oj['set']}/luma.raw"
        self.assertEqual(ent[rel]["sha256"], orig)
        self.assertEqual(sha(self.remote(run, rel)), orig)
        self.assertIn("run.json", ent)
        self.assertIn("campaign/campagne.json", ent)
        self.assertEqual(oj["raw_deleted"], [rel])
        rc1, chk1, crit = check(run)
        self.assertEqual(rc1, 0)
        self.assertNotEqual(chk1["verdict"], "ÉCHEC")
        self.assertEqual(crit["volume luma.raw"]["verdict"], "OK")
        self.assertTrue(crit["volume luma.raw"]["detail"].startswith("déchargé, vérifié"))
        self.assertEqual(chk1["facts"]["brut"], "déchargé, vérifié (offload.json)")

    def test_rerun_is_idempotent(self):
        run, luma = self.step()
        self.assertEqual(vr("offload", run)[0], 0)
        rel_remote = self.remote(run, f"capture/s1_A-m6_000000/luma.raw")
        m0 = os.stat(rel_remote).st_mtime_ns
        rc, out = vr("offload", run)
        self.assertEqual(rc, 0)
        self.assertIn("déjà déchargé", out)
        rc, out = vr("offload", run, "--verify")
        self.assertEqual(rc, 0, out)
        self.assertEqual(os.stat(rel_remote).st_mtime_ns, m0, "rien n'est recopié")
        oj = rjson(os.path.join(run, "offload.json"))
        self.assertEqual(oj["history"][-1]["bytes_sent"], 0)

    def test_keep_raw_then_offload_does_not_resend(self):
        run, luma = self.step()
        self.assertEqual(vr("offload", run, "--keep-raw")[0], 0)
        self.assertTrue(os.path.exists(luma))
        self.assertEqual(vr("offload", run)[0], 0)
        self.assertFalse(os.path.exists(luma))
        oj = rjson(os.path.join(run, "offload.json"))
        self.assertEqual(oj["history"][-1]["bytes_sent"], 0)

    def test_missing_raw_without_offload_is_failure_in_capture(self):
        run, luma = self.step()
        os.remove(luma)
        rc, chk, crit = check(run)
        self.assertEqual(rc, 1)
        self.assertEqual(crit["volume luma.raw"]["verdict"], "ÉCHEC")
        self.assertIn("sans déchargement vérifié", crit["volume luma.raw"]["detail"])

    def test_unverified_or_wrong_size_offload_json_is_failure(self):
        run, luma = self.step()
        self.assertEqual(vr("offload", run)[0], 0)
        p = os.path.join(run, "offload.json")
        oj = rjson(p)
        wjson(p, dict(oj, verified=False))
        self.assertEqual(check(run)[0], 1)
        for f in oj["files"]:
            if f["path"].endswith("luma.raw"):
                f["size"] += 1
        wjson(p, oj)
        rc, chk, crit = check(run)
        self.assertEqual(rc, 1)
        self.assertIn("NON conforme", crit["volume luma.raw"]["detail"])

    def test_chroma_offloaded_too(self):
        run, luma = self.step(chroma=True)
        self.assertEqual(vr("offload", run)[0], 0)
        cp = os.path.join(os.path.dirname(luma), "chroma.raw")
        self.assertFalse(os.path.exists(cp))
        rc, chk, crit = check(run)
        self.assertEqual(rc, 0)
        self.assertTrue(crit["volume chroma.raw"]["detail"].startswith("déchargé, vérifié"))

    def test_failed_step_not_offloaded_nor_deleted(self):
        run, luma = self.step(verdict="ÉCHEC")
        rc, out = vr("offload", run)
        self.assertEqual(rc, VR.E_INELIGIBLE)
        self.assertTrue(os.path.exists(luma))
        self.assertFalse(os.path.exists(self.dest) and os.listdir(self.dest))
        rc, out = vr("offload", run, "--include-failed")
        self.assertEqual(rc, 0, out)
        self.assertTrue(os.path.exists(luma), "étape en ÉCHEC : copiée, jamais supprimée")

    def test_no_check_or_analysis_not_eligible(self):
        run, luma = self.step()
        os.remove(os.path.join(run, "check.json"))
        self.assertEqual(vr("offload", run)[0], VR.E_INELIGIBLE)
        self.assertTrue(os.path.exists(luma))

    def test_session_skips_failed_and_offloads_others(self):
        run1, l1 = self.step("A-m6")
        run2, l2 = self.step("A-m7", verdict="ÉCHEC")
        run3, l3 = self.step("A-m6-r2")
        rc, out = vr("offload", self.session)
        # relecture adverse : une étape dont le brut reste en local SANS copie vérifiée → code 8
        self.assertEqual(rc, VR.E_INELIGIBLE, out)
        self.assertFalse(os.path.exists(l1))
        self.assertTrue(os.path.exists(l2))
        self.assertFalse(os.path.exists(l3))
        self.assertIn("NON ÉLIGIBLE", out)
        self.assertIn("brut local NON déchargé : A-m7", out)
        # copie de l'étape en ÉCHEC (jamais supprimée) : plus aucun brut seulement local → 0
        rc, out = vr("offload", self.session, "--include-failed")
        self.assertEqual(rc, 0, out)
        self.assertTrue(os.path.exists(l2))
        self.assertIn("brut local, aussi déchargé : A-m7", out)

    def test_unreachable_keeps_raw(self):
        run, luma = self.step()
        orig = sha(luma)

        class Down(self._lt):
            def ping(self):
                raise VR.Fail(VR.E_UNREACHABLE, "machine de calcul injoignable (simulé)")
        VR.LocalTransport = Down
        rc, out = vr("offload", run)
        self.assertEqual(rc, VR.E_UNREACHABLE)
        self.assertIn("injoignable", out)
        self.assertEqual(sha(luma), orig)
        self.assertFalse(os.path.exists(os.path.join(run, "offload.json")))

    def test_interrupted_transfer_keeps_raw_and_resumes(self):
        run, luma = self.step()
        orig = sha(luma)
        base = self._lt

        class Cut(base):
            def put_file(self, local, remote, progress=None):
                if local.endswith("luma.raw"):
                    os.makedirs(os.path.dirname(remote), exist_ok=True)
                    with open(local, "rb") as fh, open(remote + ".part", "wb") as out:
                        out.write(fh.read(10))
                    raise VR.Fail(VR.E_TRANSFER, "transfert interrompu (simulé)")
                return base.put_file(self, local, remote, progress)
        VR.LocalTransport = Cut
        rc, out = vr("offload", run)
        self.assertEqual(rc, VR.E_TRANSFER)
        self.assertEqual(sha(luma), orig)
        self.assertFalse(os.path.exists(os.path.join(run, "offload.json")))
        rl = self.remote(run, "capture/s1_A-m6_000000/luma.raw")
        self.assertFalse(os.path.exists(rl), "seul un .part partiel existe")
        VR.LocalTransport = base
        rc, out = vr("offload", run)
        self.assertEqual(rc, 0, out)
        self.assertEqual(sha(rl), orig)
        self.assertFalse(os.path.exists(luma))

    def test_corrupted_copy_detected_never_deletes(self):
        run, luma = self.step()
        orig = sha(luma)
        base = self._lt

        class Flip(base):
            def put_file(self, local, remote, progress=None):
                n, h = base.put_file(self, local, remote, progress)
                if local.endswith("luma.raw"):
                    with open(remote + ".part", "r+b") as fh:
                        b = fh.read(1)
                        fh.seek(0)
                        fh.write(bytes([b[0] ^ 1]))
                return n, h
        VR.LocalTransport = Flip
        rc, out = vr("offload", run)
        self.assertEqual(rc, VR.E_VERIFY)
        self.assertEqual(sha(luma), orig)
        self.assertFalse(os.path.exists(os.path.join(run, "offload.json")))

    def test_remote_altered_after_offload(self):
        run, luma = self.step()
        orig = sha(luma)
        keep = luma + ".copie"
        shutil.copyfile(luma, keep)
        self.assertEqual(vr("offload", run)[0], 0)
        rl = self.remote(run, "capture/s1_A-m6_000000/luma.raw")
        with open(rl, "r+b") as fh:
            fh.seek(5)
            b = fh.read(1)
            fh.seek(5)
            fh.write(bytes([b[0] ^ 0x80]))
        rc, out = vr("verify", run)
        self.assertEqual(rc, VR.E_VERIFY)
        rc, out = vr("fetch-raw", run)
        self.assertEqual(rc, VR.E_VERIFY)
        self.assertFalse(os.path.exists(luma), "rien n'est écrit en local depuis une copie altérée")
        self.assertFalse(os.path.exists(luma + ".part"))
        rc, out = vr("offload", run, "--verify")
        self.assertEqual(rc, VR.E_VERIFY)
        self.assertIn("DIFFÉRENT", out)
        # brut local remis (sauvegarde) : le déchargement recopie la bonne version
        shutil.copyfile(keep, luma)
        self.assertEqual(vr("offload", run)[0], 0)
        self.assertEqual(sha(rl), orig)

    def test_fetch_raw_restores_identical_bytes(self):
        run, luma = self.step(chroma=True)
        orig = sha(luma)
        self.assertEqual(vr("offload", run)[0], 0)
        rc, out = vr("fetch-raw", run)
        self.assertEqual(rc, 0, out)
        self.assertEqual(sha(luma), orig)
        rc, chk, crit = check(run)
        self.assertEqual(crit["volume luma.raw"]["verdict"], "OK")
        self.assertTrue(crit["volume luma.raw"]["detail"].startswith(f"{W * H * N} octets"))
        oj = rjson(os.path.join(run, "offload.json"))
        self.assertEqual(oj["history"][-1]["action"], "fetch-raw")

    def test_not_enough_remote_space(self):
        run, luma = self.step()

        class Full(self._lt):
            def free_bytes(self, path):
                return 10
        VR.LocalTransport = Full
        rc, out = vr("offload", run)
        self.assertEqual(rc, VR.E_SPACE)
        self.assertTrue(os.path.exists(luma))

    def test_emitter_running_refused(self):
        run, luma = self.step()
        VR.tx_running = lambda: True
        rc, out = vr("offload", run)
        self.assertEqual(rc, VR.E_TX)
        self.assertTrue(os.path.exists(luma))
        os.environ["OFFLOAD_ALLOW_TX"] = "1"
        self.assertEqual(vr("offload", run)[0], 0)

    def test_undefined_destination_refused(self):
        run, luma = self.step()
        os.environ.pop("OFFLOAD_SSH")
        rc, out = vr("offload", run)
        self.assertEqual(rc, VR.E_USAGE)
        self.assertIn("OFFLOAD_SSH non défini", out)
        self.assertTrue(os.path.exists(luma))

    def test_tilde_expanded_locally_is_refused(self):
        # « --set OFFLOAD_DIR=~/… » sans apostrophes : Git Bash écrit /c/Users/… (défaut vu en TEST)
        run, luma = self.step()
        os.environ["OFFLOAD_SSH"] = "ssh -o BatchMode=yes compte@machine"
        os.environ["OFFLOAD_DIR"] = "/c/Users/quelquun/vorqalux-lab/data"
        rc, out = vr("offload", run)
        self.assertEqual(rc, VR.E_USAGE)
        self.assertIn("chemin de CE PC", out)
        self.assertTrue(os.path.exists(luma))

    def test_session_env_is_read(self):
        run, luma = self.step()
        os.environ.pop("OFFLOAD_SSH")
        os.environ.pop("OFFLOAD_DIR")
        with open(os.path.join(self.session, "session.env"), "w", encoding="utf-8") as fh:
            fh.write(f"ISO=400\nOFFLOAD_SSH=local\r\nOFFLOAD_DIR={self.dest}\n")
        self.assertEqual(vr("offload", run)[0], 0)
        self.assertFalse(os.path.exists(luma))

    def test_txlog_offloaded_and_passed(self):
        run, luma = self.step(txlog=True)
        self.assertEqual(vr("offload", run)[0], 0)
        oj = rjson(os.path.join(run, "offload.json"))
        self.assertEqual(oj["txlog"], "tx_log.jsonl")
        rj = rjson(os.path.join(run, "run.json"))
        args, notes = VR.vqlab_args(rj, oj, "/r/s/A-m6", "codes", "codes.tmp")
        self.assertEqual(args, ["codes", "/r/s/A-m6/capture/s1_A-m6_000000", "--out", "codes.tmp",
                                "--campaign", "/r/s/A-m6/campaign/campagne.json", "--screen", "3200x2000",
                                "--refresh", "120", "--txlog", "/r/s/A-m6/tx_log.jsonl",
                                "--exclude-off-target", "--interleave", "aucun,etat", "--batch", "3"])
        self.assertEqual(notes, [])
        rj.pop("analyze_args")
        rj.pop("codes_args")
        rj["refresh_hz"] = 74.97
        args, notes = VR.vqlab_args(rj, oj, "/r/s/A-m6", "analyze", "a")
        self.assertIn("74.97", args)
        self.assertNotIn("--interleave", args)
        self.assertEqual(len(notes), 1)


class RevueTests(Base):
    """Constats de la relecture adverse du lot D : chemins de perte silencieuse du brut et pannes
    hors de la table des codes (données SYNTHÉTIQUES)."""

    def raw_rel(self, run):
        return f"capture/s1_{os.path.basename(run)}_000000/luma.raw"

    def flip(self, path, pos=0):
        with open(path, "r+b") as fh:
            fh.seek(pos)
            b = fh.read(1)
            fh.seek(pos)
            fh.write(bytes([b[0] ^ 1]))

    def test_fetched_then_modified_raw_never_replaces_verified_copy(self):
        # constat bloquant : fetch-raw, brut local modifié, puis offload « pour libérer D: »
        run, luma = self.step()
        orig = sha(luma)
        self.assertEqual(vr("offload", run)[0], 0)
        self.assertEqual(vr("fetch-raw", run)[0], 0)
        self.flip(luma)
        modified = sha(luma)
        rc, out = vr("offload", run)
        self.assertEqual(rc, VR.E_VERIFY, out)
        self.assertIn(orig[:16], out)
        self.assertIn(modified[:16], out)
        self.assertIn("brut local DIFFÉRENT de la copie vérifiée (offload.json), gardé : A-m6", out)
        self.assertTrue(os.path.exists(luma), "brut local jamais supprimé")
        self.assertEqual(sha(luma), modified)
        rl = self.remote(run, self.raw_rel(run))
        self.assertEqual(sha(rl), orig, "copie distante vérifiée intacte")
        ent = {f["path"]: f for f in rjson(os.path.join(run, "offload.json"))["files"]}
        self.assertEqual(ent[self.raw_rel(run)]["sha256"], orig, "offload.json garde l'empreinte attestée")
        rc, chk, crit = check(run)
        self.assertEqual(crit["volume luma.raw"]["detail"].split(" ")[0], str(W * H * N), "brut local lu")
        # décision explicite : --replace garde l'ancienne copie distante à côté (rien n'est détruit)
        rc, out = vr("offload", run, "--replace")
        self.assertEqual(rc, 0, out)
        self.assertEqual(sha(rl), modified)
        kept = [n for n in os.listdir(os.path.dirname(rl)) if n.startswith("luma.raw.remplace-")]
        self.assertEqual(len(kept), 1, os.listdir(os.path.dirname(rl)))
        self.assertEqual(sha(os.path.join(os.path.dirname(rl), kept[0])), orig)
        oj = rjson(os.path.join(run, "offload.json"))
        self.assertEqual(oj["history"][-1]["replaced"][0]["path"], self.raw_rel(run))

    def test_kept_raw_modified_before_offload_refused(self):
        run, luma = self.step()
        self.assertEqual(vr("offload", run, "--keep-raw")[0], 0)
        self.flip(luma, 3)
        rl = self.remote(run, self.raw_rel(run))
        orig_remote = sha(rl)
        rc, out = vr("offload", run)
        self.assertEqual(rc, VR.E_VERIFY, out)
        self.assertIn("DIFFÉRENT de l'empreinte attestée", out)
        self.assertTrue(os.path.exists(luma))
        self.assertEqual(sha(rl), orig_remote)

    def test_destination_equal_to_step_is_refused(self):
        # OFFLOAD_DIR = dossier parent de la séance : $OFFLOAD_DIR/<séance>/<étape> = l'étape elle-même
        run, luma = self.step()
        orig = sha(luma)
        os.environ["OFFLOAD_DIR"] = self.tmp
        rc, out = vr("offload", run)
        self.assertEqual(rc, VR.E_USAGE, out)
        self.assertIn("la source elle-même", out)
        self.assertEqual(sha(luma), orig)
        self.assertFalse(os.path.exists(os.path.join(run, "offload.json")))
        os.environ["OFFLOAD_DIR"] = self.session  # destination DANS la séance : refusée aussi
        self.assertEqual(vr("offload", run)[0], VR.E_USAGE)
        self.assertEqual(sha(luma), orig)

    def test_destination_aliasing_source_is_detected_by_probe(self):
        # destination qui désigne le dossier d'étape par un autre chemin (jonction, lien) : la sonde
        # écrite côté destination apparaît dans l'étape locale → refus avant toute copie
        run, luma = self.step()
        orig = sha(luma)
        alias = os.path.join(self.dest, "seance-test")
        os.makedirs(self.dest)
        try:
            if os.name == "nt":
                import _winapi
                _winapi.CreateJunction(self.session, alias)
            else:
                os.symlink(self.session, alias)
        except (ImportError, AttributeError, OSError) as e:
            self.skipTest(f"lien de dossier impossible ici : {e}")
        try:
            self.assertTrue(os.path.exists(os.path.join(alias, "A-m6", "run.json")))
            rc, out = vr("offload", run)
            self.assertEqual(rc, VR.E_USAGE, out)
            self.assertIn("la source elle-même", out)
            self.assertEqual(sha(luma), orig)
            self.assertFalse(os.path.exists(os.path.join(run, "offload.json")))
            self.assertEqual([n for n in os.listdir(run) if n.startswith(".vq-sonde")], [])
        finally:
            os.rmdir(alias) if os.name == "nt" else os.unlink(alias)  # le lien seul, pas la cible

    def test_same_session_name_elsewhere_never_overwrites(self):
        run1, l1 = make_step(os.path.join(self.tmp, "essai", "seance-test"), "A-m6", campaign=self.camp)
        h1 = sha(l1)
        self.assertEqual(vr("offload", run1)[0], 0)
        run2, l2 = make_step(os.path.join(self.tmp, "reelle", "seance-test"), "A-m6", campaign=self.camp)
        self.flip(l2)
        rc, out = vr("offload", run2)
        self.assertEqual(rc, VR.E_VERIFY, out)
        self.assertIn("déjà sur la destination avec un AUTRE contenu", out)
        self.assertTrue(os.path.exists(l2), "brut de la seconde séance gardé")
        self.assertEqual(vr("verify", run1)[0], 0, "copie de la première séance intacte")
        self.assertEqual(vr("fetch-raw", run1)[0], 0)
        self.assertEqual(sha(l1), h1)

    def test_truncated_raw_refused_before_copy(self):
        run, luma = self.step()
        self.assertEqual(check(run)[0], 0)
        with open(luma, "r+b") as fh:
            fh.truncate(10)
        rc, out = vr("offload", run)
        self.assertEqual(rc, VR.E_INELIGIBLE, out)
        self.assertIn("NON conforme", out)
        self.assertTrue(os.path.exists(luma), "brut non conforme jamais supprimé")
        self.assertFalse(os.path.exists(self.remote(run, self.raw_rel(run))))
        self.assertIn("brut local NON déchargé : A-m6", out)
        rc, out = vr("offload", run, "--include-failed")
        self.assertEqual(rc, 0, out)
        self.assertTrue(os.path.exists(luma), "copié pour examen, jamais supprimé")

    def test_quoted_values_in_session_env(self):
        run, luma = self.step()
        os.environ.pop("OFFLOAD_SSH")
        os.environ.pop("OFFLOAD_DIR")
        with open(os.path.join(self.session, "session.env"), "w", encoding="utf-8", newline="\r\n") as fh:
            fh.write(f"OFFLOAD_SSH='local'\nOFFLOAD_DIR=\"{self.dest}\"\n")
        rc, out = vr("offload", run)
        self.assertEqual(rc, 0, out)
        self.assertTrue(os.path.exists(self.remote(run, self.raw_rel(run))))

    def test_os_error_becomes_documented_code(self):
        run, luma = self.step()
        orig = sha(luma)
        base = self._lt

        class Denied(base):
            def commit_parts(self, items):
                raise PermissionError(32, "fichier utilisé par un autre processus (simulé)")
        VR.LocalTransport = Denied
        rc, out = vr("offload", run)
        self.assertEqual(rc, VR.E_TRANSFER, out)
        self.assertIn("entrée-sortie", out)
        self.assertNotIn("Traceback", out)
        self.assertEqual(sha(luma), orig)

    def test_step_lock_refuses_concurrent_command(self):
        run, luma = self.step()
        with VR.step_lock(run):
            rc, out = vr("offload", run)
            self.assertEqual(rc, VR.E_LOCKED, out)
            self.assertTrue(os.path.exists(luma))
            p = subprocess.run([sys.executable, "-I", "-B", "-X", "utf8", os.path.join(HERE, "vqremote.py"),
                                "offload", run], capture_output=True, env=dict(os.environ, OFFLOAD_ALLOW_TX="1"))
            self.assertEqual(p.returncode, VR.E_LOCKED, p.stdout.decode("utf-8", "replace"))
        self.assertEqual(vr("offload", run)[0], 0)
        self.assertFalse(os.path.exists(luma))

    def test_final_file_appearing_during_transfer_is_not_overwritten(self):
        run, luma = self.step()
        orig = sha(luma)
        base = self._lt

        class Race(base):
            def put_file(self, local, remote, progress=None):
                r = base.put_file(self, local, remote, progress)
                with open(remote, "wb") as fh:  # un autre écrivain dépose le fichier final
                    fh.write(b"autre capture")
                return r

            def put_many(self, dest, items):
                base.put_many(self, dest, items)
                for lp, rel in items:
                    if rel.endswith("meta.json"):
                        with open(os.path.join(dest, rel), "wb") as fh:
                            fh.write(b"{}")
        VR.LocalTransport = Race
        rc, out = vr("offload", run)
        self.assertEqual(rc, VR.E_VERIFY, out)
        self.assertEqual(sha(luma), orig)
        with open(self.remote(run, "capture/s1_A-m6_000000/meta.json"), "rb") as fh:
            self.assertEqual(fh.read(), b"{}", "fichier final existant jamais écrasé")

    def test_fetch_raw_never_overwrites_a_different_local_raw(self):
        run, luma = self.step()
        orig = sha(luma)
        self.assertEqual(vr("offload", run, "--keep-raw")[0], 0)
        self.flip(luma)
        modified = sha(luma)
        rc, out = vr("fetch-raw", run)
        self.assertEqual(rc, VR.E_VERIFY, out)
        self.assertEqual(sha(luma), modified)
        rc, out = vr("fetch-raw", run, "--replace")
        self.assertEqual(rc, 0, out)
        self.assertEqual(sha(luma), orig)
        aside = [n for n in os.listdir(os.path.dirname(luma)) if n.startswith("luma.raw.avant-rapatriement-")]
        self.assertEqual(len(aside), 1)
        self.assertEqual(sha(os.path.join(os.path.dirname(luma), aside[0])), modified)


class FF1Tests(Base):
    """Rafale FF1 de la séance B (lab-run.sh --ff1) : AUCUNE campagne ni analyse lab-frame ; déchargement
    autorisé après le seul contrôle check_run.py, même règle de suppression (SHA-256 distants vérifiés)."""

    def ff1_step(self, name="F-r2", verdict="ALERTE"):
        run, luma = make_step(self.session, name, verdict=verdict, campaign=None)
        shutil.rmtree(os.path.join(run, "analyse"))
        p = os.path.join(run, "run.json")
        rj = rjson(p)
        rj.update({"profile": "ff1", "analyze": False, "campaign_rel": None, "analyze_args": [], "codes_args": [],
                   "ff1": {"file_name": "f30m.bin", "size": 31457280, "sha256": "ab" * 32, "code": 3, "hold": 8,
                           "experimental": False}})
        wjson(p, rj)
        wjson(os.path.join(run, "tx_bilan.json"), {"window": {"presents": {"states_complete": 690, "states_prolonged": 0,
                                                                           "prolonged_ratio": 0.0, "states_per_s": 15.0},
                                                              "error": None}})
        return run, luma

    def test_ff1_offloaded_without_analysis_then_raw_deleted(self):
        run, luma = self.ff1_step()
        rc0, chk0, crit0 = check(run)
        self.assertEqual(rc0, 0, chk0)
        self.assertEqual(crit0["analyse lab-frame"]["verdict"], "OK")
        orig = sha(luma)
        rc, out = vr("offload", run)
        self.assertEqual(rc, 0, out)
        self.assertFalse(os.path.exists(luma), "brut local supprimé après vérification")
        oj = rjson(os.path.join(run, "offload.json"))
        self.assertTrue(oj["verified"])
        ent = {f["path"]: f for f in oj["files"]}
        rel = f"capture/{oj['set']}/luma.raw"
        self.assertEqual(ent[rel]["sha256"], orig)
        self.assertEqual(sha(self.remote(run, rel)), orig)
        self.assertIn("run.json", ent)
        self.assertIn("tx_bilan.json", ent)
        self.assertFalse(any(p.startswith("campaign/") for p in ent), "aucune campagne pour une rafale FF1")
        rc1, chk1, crit = check(run)
        self.assertEqual(rc1, 0)
        self.assertTrue(crit["volume luma.raw"]["detail"].startswith("déchargé, vérifié"))

    def test_ff1_corrupted_copy_never_deletes(self):
        run, luma = self.ff1_step()
        orig = sha(luma)
        base = self._lt

        class Flip(base):
            def put_file(self, local, remote, progress=None):
                n, h = base.put_file(self, local, remote, progress)
                if local.endswith("luma.raw"):
                    with open(remote + ".part", "r+b") as fh:
                        b = fh.read(1)
                        fh.seek(0)
                        fh.write(bytes([b[0] ^ 1]))
                return n, h
        VR.LocalTransport = Flip
        rc, out = vr("offload", run)
        self.assertEqual(rc, VR.E_VERIFY)
        self.assertEqual(sha(luma), orig, "brut local intact")
        self.assertFalse(os.path.exists(os.path.join(run, "offload.json")))

    def test_ff1_failed_step_kept_and_check_required(self):
        run, luma = self.ff1_step(verdict="ÉCHEC")
        rc, out = vr("offload", run)
        self.assertEqual(rc, VR.E_INELIGIBLE)
        self.assertTrue(os.path.exists(luma))
        run2, luma2 = self.ff1_step(name="F-r1")
        os.remove(os.path.join(run2, "check.json"))
        rc, out = vr("offload", run2)
        self.assertEqual(rc, VR.E_INELIGIBLE)
        self.assertIn("check.json", out)
        self.assertTrue(os.path.exists(luma2))

    def test_ff1_codes_and_equiv_refused(self):
        run, luma = self.ff1_step()
        for fn in (lambda: VR.codes_step(None, None, run), lambda: VR.equiv_step(None, None, run)):
            with self.assertRaises(VR.Fail) as cm:
                fn()
            self.assertEqual(cm.exception.code, VR.E_INELIGIBLE)
            self.assertIn("FF1", str(cm.exception))

    def test_emitter_guard_names_both_emitters(self):
        self.assertEqual(VR.TX_IMAGES, ("lab-tx", "vorqalux-tx", "vorqalux"))
        run, luma = self.ff1_step()
        VR.tx_running = lambda: True
        rc, out = vr("offload", run)
        self.assertEqual(rc, VR.E_TX)
        self.assertIn("vorqalux-tx", out)
        self.assertTrue(os.path.exists(luma))


class ReadersTests(Base):
    def test_multirecepteurs_and_bilan_accept_offloaded_step(self):
        run, luma = self.step("A-m6")
        self.assertEqual(vr("offload", run)[0], 0)
        runs, dropped = MR.runs_of(self.session, "A-m6")
        self.assertEqual([d for _, d in runs], [run])
        self.assertEqual(dropped, [])
        rj = rjson(os.path.join(run, "run.json"))
        self.assertEqual(BI.raw_state(run, rj), "déchargé, vérifié")
        os.makedirs(os.path.join(run, "codes"))
        open(os.path.join(run, "codes", "codes_states.csv"), "w").close()
        adir = os.path.join(run, "analyse")
        self.assertEqual(MR.codes_origin(adir), "local")
        open(os.path.join(run, "codes", "remote.json"), "w").close()
        self.assertEqual(MR.codes_origin(adir), "distant")
        self.assertTrue(MR.has_codes(adir))

    def test_status_lists_states(self):
        run, luma = self.step("A-m6")
        self.step("A-m7")
        self.assertEqual(vr("offload", run)[0], 0)
        rc, out = vr("status", self.session)
        self.assertEqual(rc, 0)
        self.assertIn("déchargé, vérifié", out)
        self.assertIn("local 0.00 Gio", out)


class CompareTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="vq_compare_test_")
        self.a = os.path.join(self.tmp, "a")
        self.b = os.path.join(self.tmp, "b")
        for d in (self.a, self.b):
            os.makedirs(os.path.join(d, "sub"))

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def write(self, d, rel, obj=None, rows=None):
        p = os.path.join(d, rel)
        if obj is not None:
            wjson(p, obj)
        else:
            with open(p, "w", encoding="utf-8", newline="") as fh:
                csv.writer(fh).writerows(rows)

    def test_identical_and_excluded_fields(self):
        for d, wall, path in ((self.a, 1.5, "D:/x/y"), (self.b, 9.0, "/home/z/y")):
            self.write(d, "r.json", {"n": 3, "x": 0.25, "wall_s": wall, "out": path, "l": [1, 2.5]})
            self.write(d, "sub/c.csv", rows=[["label", "blocks_decoded", "decode_mbit_s_per_thread", "ber"],
                                             ["a", "12", str(wall), "0.001000"]])
        rep = CR.compare_trees(self.a, self.b)
        self.assertTrue(rep["identiques"])
        self.assertEqual(rep["exclues"], 3)

    def test_float_tolerance_and_integer_exactness(self):
        self.write(self.a, "codes_states.csv", rows=[["k", "blocks_decoded", "ber"], ["a", "12", "0.1"]])
        self.write(self.b, "codes_states.csv", rows=[["k", "blocks_decoded", "ber"], ["a", "12", "0.1000001"]])
        rep = CR.compare_trees(self.a, self.b, rel_tol=0.0)
        self.assertFalse(rep["identiques"])
        self.assertFalse(rep["equivalents"])
        rep = CR.compare_trees(self.a, self.b)  # tolérance du contrôle : rel 1e-9
        self.assertFalse(rep["equivalents"])
        rep = CR.compare_trees(self.a, self.b, rel_tol=1e-5)
        self.assertTrue(rep["equivalents"])
        self.assertFalse(rep["blocs_touches"])
        self.write(self.b, "codes_states.csv", rows=[["k", "blocks_decoded", "ber"], ["a", "13", "0.1"]])
        rep = CR.compare_trees(self.a, self.b, rel_tol=1e-3)
        self.assertFalse(rep["equivalents"])
        self.assertTrue(rep["blocs_touches"])

    def test_argmax_fields_have_their_own_tolerance(self):
        self.write(self.a, "codes.json", {"classes": [{"gmi_gauss": {"s_opt": 0.9590942, "gmi_bits": 0.25}}]})
        self.write(self.b, "codes.json", {"classes": [{"gmi_gauss": {"s_opt": 0.9590951, "gmi_bits": 0.25}}]})
        self.assertTrue(CR.compare_trees(self.a, self.b)["equivalents"])
        self.assertFalse(CR.compare_trees(self.a, self.b, rel_tol=0.0)["equivalents"])
        self.write(self.b, "codes.json", {"classes": [{"gmi_gauss": {"s_opt": 0.9590942, "gmi_bits": 0.2500001}}]})
        self.assertFalse(CR.compare_trees(self.a, self.b)["equivalents"], "la GMI elle-même reste à 1e-9")

    def test_structure_differences(self):
        self.write(self.a, "r.json", {"n": 1, "m": [1, 2]})
        self.write(self.b, "r.json", {"n": 1, "m": [1]})
        self.write(self.a, "seul.csv", rows=[["x"], ["1"]])
        rep = CR.compare_trees(self.a, self.b, rel_tol=1)
        self.assertFalse(rep["equivalents"])
        names = {f["fichier"]: f for f in rep["fichiers"]}
        self.assertEqual(names["seul.csv"]["hors_tolerance"], 1)


if __name__ == "__main__":
    unittest.main(verbosity=1)
