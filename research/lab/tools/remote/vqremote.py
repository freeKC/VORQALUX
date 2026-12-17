#!/usr/bin/env python3
"""VORQALUX Optical Lab - machine de calcul (mode B de PROCEDURE.md §0) : déchargement VÉRIFIÉ des
captures brutes, codes souples à distance, rapatriement du brut, build et équivalence de `vqlab`.

Usage (Git Bash : passer par research/lab/tools/remote/vqremote.sh, qui fournit le client ssh) :
  vqremote.sh build [--jobs N]              synchronise les sources SUIVIES nécessaires à vqlab
                                            (Cargo.toml racine, crates/phy|wire|sim, research/lab/ sans
                                            données) et le registre cargo local, puis construit
                                            `vqlab` en release sur la machine de calcul (hors ligne,
                                            --locked) ; écrit build.json (commit, empreinte des
                                            sources, empreinte du binaire)
  vqremote.sh check-build                   le binaire distant correspond-il aux sources locales ?
  vqremote.sh offload <étape|séance> [--keep-raw] [--include-failed] [--verify] [--replace]
                                            copie le jeu (capture/<jeu>/*, run.json, campagne,
                                            journal lab-tx) vers $OFFLOAD_DIR/<séance>/<étape>/,
                                            vérifie taille ET SHA-256 de chaque fichier des deux
                                            côtés, écrit <étape>/offload.json, PUIS SEULEMENT
                                            supprime luma.raw / chroma.raw en local. Refuse (code 5)
                                            un fichier local différent de l'empreinte attestée par
                                            offload.json, et ne remplace JAMAIS un fichier existant
                                            et différent sur la destination, sauf --replace
                                            (décision explicite : l'ancienne copie distante est
                                            gardée à côté, <fichier>.remplace-<date>). Séance :
                                            bilan par étape ; code 8 si un brut reste en local
                                            sans copie vérifiée. Rafale FF1 (lab-run.sh --ff1,
                                            run.json → profile « ff1 ») : déchargée SANS analyse
                                            lab-frame (contrôle check.json exigé, ni campagne ni
                                            analyse : run.json, journal vorqalux-tx et tx_bilan.json
                                            accompagnent le jeu) ; codes et equiv refusés (code 8)
  vqremote.sh verify <étape|séance>         revérifie la copie distante contre offload.json
  vqremote.sh codes <étape|séance> [--force] [--threads N]
                                            `vqlab codes` distant avec les options de
                                            `lab-run.sh --codes` (run.json), brut vérifié d'abord ;
                                            rapatrie <étape>/codes/ (+ codes/remote.json)
  vqremote.sh fetch-raw <étape> [--force-disk] [--replace]
                                            rapatrie le brut (vérifié par SHA-256) pour rejouer
                                            localement un autre décodeur ; n'écrase jamais un
                                            fichier local présent et différent (--replace : il est
                                            gardé à côté, <fichier>.avant-rapatriement-<date>)
  vqremote.sh equiv <étape> [--no-codes] [--rel-tol R] [--abs-tol A] [--strict] [--compare-only]
                    [--threads N]           rejoue `vqlab analyze` (et `codes`) sur la machine de
                                            calcul et compare au résultat local (compare_runs.py :
                                            entiers exacts, flottants rel 1e-9, s_opt rel 1e-5 ;
                                            --strict : égalité exacte ; --compare-only : recompare
                                            les résultats déjà rapatriés dans <étape>/equiv/remote/)
  vqremote.sh status <étape|séance>         où est le brut, où sont les codes (sans réseau)

Configuration (variable d'environnement, sinon ligne CLÉ=valeur de <séance>/session.env, écrite par
`lab-run.sh --set`) - aucune valeur privée dans le dépôt :
  OFFLOAD_SSH        commande ssh complète vers la machine de calcul (clé, options, compte@machine) ;
                     « local » (ou définie vide) = destination LOCALE (disque externe, tests) : seuls
                     offload, verify, fetch-raw et status sont alors possibles
  OFFLOAD_DIR        racine des jeux déchargés (défaut en ssh : $OFFLOAD_LAB/data) ; une étape va
                     dans $OFFLOAD_DIR/<séance>/<étape>/
  OFFLOAD_LAB        racine distante du build (src/, target/, cargo-home/, build.json ;
                     défaut ~/vorqalux-lab)
  OFFLOAD_TOOLCHAIN  dossier distant contenant rustup/ et cargo/bin (sinon cargo du PATH distant)
  OFFLOAD_THREADS    fils de vqlab / cargo distants (défaut : tous) ; si un travail prioritaire
                     (OFFLOAD_BUSY) tourne : 2 fils et `nice -n 19`, heures notées
  OFFLOAD_BUSY       motifs `pgrep -f` séparés par « | » (défaut « vorqalux-lab logical|vorqalux logical|t09_volume »)
  OFFLOAD_MARGIN_GIB espace libre exigé en plus des fichiers sur la destination (défaut 2)
  OFFLOAD_ALLOW_TX=1 autorise un transfert pendant que lab-tx tourne (jamais en séance)

Codes de sortie : 0 fait ; 2 usage, fichiers d'étape absents, destination = la source elle-même ;
3 machine injoignable ; 4 espace insuffisant sur la destination ; 5 vérification (taille ou
SHA-256) en échec, fichier local différent de l'empreinte attestée, fichier existant et différent
sur la destination ; 6 transfert interrompu, erreur d'entrée-sortie ; 7 binaire distant absent ou
construit sur d'autres sources ; 8 étape non éligible (ÉCHEC, brut non conforme, analyse ou
contrôle absents, rien à décharger, pas encore déchargée ; séance : un brut reste en local sans
copie vérifiée) ; 9 émetteur lab-tx ou vorqalux-tx en cours ; 10 espace local insuffisant ; 11 commande distante
(cargo, vqlab) en échec ; 12 équivalence hors tolérance ; 13 étape verrouillée par une autre
commande vqremote (offload, fetch-raw, codes, equiv : verrou <étape>/.vqremote.lock). Aucune
suppression locale n'a lieu sur une erreur : le brut local n'est supprimé qu'après la vérification
complète des deux côtés (et jamais pour une étape en ÉCHEC ou un brut non conforme). Banc de
mesure seulement : rien de ceci n'appartient au protocole optique, qui reste strictement
unidirectionnel.
"""
import contextlib
import datetime
import hashlib
import json
import os
import posixpath
import re
import secrets
import shlex
import shutil
import socket
import subprocess
import sys
import tarfile
import tempfile
import time

sys.dont_write_bytecode = True  # pas de __pycache__ dans le dépôt

HERE = os.path.dirname(os.path.abspath(__file__))
LAB = os.path.dirname(os.path.dirname(HERE))
REPO = os.path.dirname(os.path.dirname(LAB))
CHECK_RUN = os.path.join(LAB, "tools", "seance1", "check_run.py")

CHUNK = 8 << 20
GIB = float(1 << 30)
MIB = float(1 << 20)
OFFLOAD_FORMAT = "vqlab-offload-1"
BUILD_FORMAT = "vqlab-remote-build-1"
CODES_FORMAT = "vqlab-remote-codes-1"
RAW_NAMES = ("luma.raw", "chroma.raw")
# Entrées du build de vqlab : manifeste racine (héritage workspace des crates internes), crates
# internes autorisées, workspace du labo (lab-tx compris : membre du workspace). Fichiers SUIVIS
# (ou nouveaux non ignorés) seulement : ni données, ni target.
BUILD_PATHS = ["Cargo.toml", "crates/phy", "crates/wire", "crates/sim", "research/lab/Cargo.toml",
               "research/lab/Cargo.lock", "research/lab/crates", "research/lab/apps"]
DEFAULT_CODES_ARGS = ["--interleave", "aucun,etat", "--batch", "3"]
DEFAULT_BUSY = "vorqalux-lab logical|vorqalux logical|t09_volume"  # outil renommé vorqalux-lab à IND-I2-13
LOCAL_CARGO_HOME = "D:/dev/VORQALUX/.toolchain/cargo"

E_OK, E_USAGE, E_UNREACHABLE, E_SPACE, E_VERIFY, E_TRANSFER = 0, 2, 3, 4, 5, 6
E_BUILD, E_INELIGIBLE, E_TX, E_LOCAL_SPACE, E_REMOTE_CMD, E_EQUIV = 7, 8, 9, 10, 11, 12
E_LOCKED = 13


class Fail(Exception):
    def __init__(self, code, msg):
        super().__init__(msg)
        self.code = code


def log(msg=""):
    print(msg, flush=True)


def now_iso():
    return datetime.datetime.now().astimezone().isoformat(timespec="seconds")


def sha256_file(path):
    with open(path, "rb") as fh:
        return hashlib.file_digest(fh, "sha256").hexdigest()


def load_json(path):
    with open(path, encoding="utf-8") as fh:
        return json.load(fh)


def write_json(path, obj):
    tmp = path + ".tmp"
    with open(tmp, "w", encoding="utf-8", newline="\n") as fh:
        json.dump(obj, fh, ensure_ascii=False, indent=1)
        fh.write("\n")
    os.replace(tmp, path)


def q(s):
    return shlex.quote(s)


def fmt_num(v):
    if isinstance(v, float) and v.is_integer():
        return str(int(v))
    return str(v)


def gib(n):
    return f"{n / GIB:.2f} Gio"


def stamp():
    return time.strftime("%Y%m%d-%H%M%S")


# --------------------------------------------------------------------------- configuration

def read_env_file(path):
    """Lignes CLÉ=valeur (sans exécution de code) ; espaces de bord retirés, et guillemets ou
    apostrophes qui entourent TOUTE la valeur (session.env écrit à la main) retirés comme le
    ferait le shell."""
    d = {}
    if path and os.path.exists(path):
        with open(path, encoding="utf-8") as fh:
            for line in fh:
                line = line.rstrip("\r\n")
                if not line or line.lstrip().startswith("#") or "=" not in line:
                    continue
                k, v = line.split("=", 1)
                v = v.strip()
                if len(v) >= 2 and v[0] == v[-1] and v[0] in "\"'":
                    v = v[1:-1]
                d[k.strip()] = v
    return d


class Config:
    def __init__(self, env_file=None):
        self.env_file = env_file
        f = read_env_file(env_file)

        def get(k, default=None):
            if k in os.environ:
                return os.environ[k]
            return f.get(k, default)
        self.ssh = get("OFFLOAD_SSH")
        self.lab = get("OFFLOAD_LAB") or "~/vorqalux-lab"
        self.dir = get("OFFLOAD_DIR") or None
        self.toolchain = get("OFFLOAD_TOOLCHAIN") or ""
        th = (get("OFFLOAD_THREADS") or "").strip()
        self.threads = int(th) if th.isdigit() else 0
        self.busy = [p for p in (get("OFFLOAD_BUSY", DEFAULT_BUSY) or "").split("|") if p.strip()]
        try:
            self.margin = float(get("OFFLOAD_MARGIN_GIB") or 2) * GIB
        except ValueError:
            self.margin = 2 * GIB
        self.allow_tx = (get("OFFLOAD_ALLOW_TX") or "") == "1"

    def transport(self):
        if self.ssh is None:
            raise Fail(E_USAGE, "OFFLOAD_SSH non défini (session.env ou environnement) : commande ssh de la "
                                "machine de calcul, ou « local » pour une destination locale (OFFLOAD_DIR)")
        if self.ssh.strip() in ("", "local"):
            if not self.dir:
                raise Fail(E_USAGE, "destination locale : OFFLOAD_DIR requis")
            return LocalTransport()
        # « ~ » non protégé sur la ligne de commande : Git Bash l'a développé en dossier LOCAL
        # (/c/Users/…), qui n'existe pas sur la machine de calcul (défaut vu le 2026-12-03).
        for k, v in (("OFFLOAD_DIR", self.dir), ("OFFLOAD_LAB", self.lab), ("OFFLOAD_TOOLCHAIN", self.toolchain)):
            if v and re.match(r"^(?:/[a-zA-Z]/|[A-Za-z]:[\\/])", v):
                raise Fail(E_USAGE, f"{k}={v} est un chemin de CE PC (« ~ » développé par le shell local ?) : "
                                    f"écrire --set '{k}=~/…' entre apostrophes, ou un chemin absolu distant")
        return SshTransport(self.ssh)

    def data_root(self, t):
        d = self.dir or (self.lab.rstrip("/") + "/data")
        return t.expand(d).rstrip("/")


# --------------------------------------------------------------------------- transports

class SshTransport:
    """Machine de calcul par ssh (commandes POSIX : sha256sum, stat, df, tar, cat)."""
    kind = "ssh"

    def __init__(self, cmd):
        argv = shlex.split(cmd)
        if not argv:
            raise Fail(E_USAGE, "OFFLOAD_SSH vide")
        b = os.environ.get("VQ_SSH_BIN")
        if b and os.path.basename(argv[0]).lower() in ("ssh", "ssh.exe"):
            argv[0] = b
        self.argv = argv
        self.home = None
        self.host = None

    def label(self):
        return "machine de calcul (OFFLOAD_SSH)"

    def _popen(self, script, **kw):
        try:
            return subprocess.Popen(self.argv + [script], **kw)
        except OSError as e:
            raise Fail(E_UNREACHABLE, f"client ssh introuvable ({self.argv[0]}) : {e}")

    def sh(self, script, data=None, check=True, timeout=None, what="commande distante"):
        try:
            p = subprocess.run(self.argv + [script], input=data, stdout=subprocess.PIPE,
                               stderr=subprocess.PIPE, timeout=timeout)
        except OSError as e:
            raise Fail(E_UNREACHABLE, f"client ssh introuvable ({self.argv[0]}) : {e}")
        except subprocess.TimeoutExpired:
            raise Fail(E_UNREACHABLE, f"{what} : délai de {timeout} s dépassé")
        err = p.stderr.decode("utf-8", "replace").strip()
        if p.returncode == 255:
            raise Fail(E_UNREACHABLE, f"machine de calcul injoignable ({what}) : {err[-400:]}")
        if check and p.returncode != 0:
            raise Fail(E_REMOTE_CMD, f"{what} en échec (code {p.returncode}) : {err[-800:]}")
        return p

    def ping(self):
        p = self.sh('printf "%s\\n" "$HOME"; hostname', timeout=90, what="connexion")
        lines = p.stdout.decode("utf-8", "replace").splitlines()
        if len(lines) < 2:
            raise Fail(E_UNREACHABLE, "réponse inattendue de la machine de calcul")
        self.home, self.host = lines[0].strip(), lines[1].strip()
        return self.host

    def expand(self, path):
        if path == "~" or path.startswith("~/"):
            if self.home is None:
                self.ping()
            return self.home + path[1:]
        return path

    def free_bytes(self, path):
        p = self.sh(f"mkdir -p {q(path)} && df -Pk {q(path)} | awk 'NR == 2 {{ print $4 }}'",
                    what="espace libre distant")
        return int(p.stdout.decode().strip()) * 1024

    def stat_hash(self, paths, hashed=True, cwd=None):
        """{chemin: (taille, sha256 | None) ou None si absent}."""
        out = {}
        paths = list(paths)
        for i in range(0, len(paths), 200):
            part = paths[i:i + 200]
            h = 'h=$(sha256sum -- "$f" | cut -c1-64); ' if hashed else "h=-; "
            script = ((f"cd {q(cwd)} && " if cwd else "") + "for f in " + " ".join(q(x) for x in part)
                      + '; do if [ -f "$f" ]; then s=$(stat -c %s -- "$f"); ' + h
                      + "printf '%s\\t%s\\t%s\\n' \"$s\" \"$h\" \"$f\"; "
                      + "else printf 'MISSING\\t-\\t%s\\n' \"$f\"; fi; done")
            p = self.sh(script, what="empreintes distantes")
            for line in p.stdout.decode("utf-8", "replace").splitlines():
                s, hh, f = line.split("\t", 2)
                out[f] = None if s == "MISSING" else (int(s), None if hh == "-" else hh)
        return out

    def put_file(self, local, remote, progress=None):
        """Copie `local` vers `remote`.part (jamais directement sur `remote`) ; rend (octets, None) :
        le fichier est donné tel quel en entrée standard de ssh (un tube Python → ssh de Git Bash
        plafonnait à ≈ 40 Mio/s, TEST du 2026-12-03) ; l'empreinte est contrôlée ensuite sur la
        machine de calcul."""
        part = remote + ".part"
        err = tempfile.TemporaryFile()
        size = os.path.getsize(local)
        if progress and size > 256 * MIB:
            progress(0)
        with open(local, "rb") as fh:
            proc = self._popen(f"mkdir -p {q(posixpath.dirname(remote))} && cat > {q(part)}",
                               stdin=fh, stdout=subprocess.DEVNULL, stderr=err)
            rc = proc.wait()
        if rc != 0:
            err.seek(0)
            msg = err.read().decode("utf-8", "replace").strip()[-400:] or "liaison coupée ou copie distante tuée"
            raise Fail(E_TRANSFER, f"transfert interrompu ({os.path.basename(local)}, code ssh {rc}) : {msg}")
        return size, None

    def put_many(self, dest, items):
        """Petits fichiers [(local, chemin relatif)] envoyés en UN flux tar vers dest/<rel>.part."""
        self.tar_put(dest, [(lp, rel + ".part") for lp, rel in items])

    def commit_parts(self, items):
        """[(chemin final, taille, sha256, mode)] : en UNE commande, contrôle chaque .part (taille
        et SHA-256) et, s'il est conforme, le met en place selon `mode` : « new » = seulement si le
        chemin final n'existe pas (un fichier final apparu entre-temps n'est JAMAIS écrasé : le
        .part est supprimé ; identique, il est gardé tel quel) ; « repair » = remplace une copie
        distante altérée (le local est l'original attesté) ; « aside:<suffixe> » = l'ancien fichier
        final est renommé <final><suffixe>, puis remplacé (--replace). Rend [(chemin, raison)] des
        copies écartées (le chemin final n'est alors pas touché)."""
        bad = []
        for i in range(0, len(items), 100):
            part = items[i:i + 100]
            cmds = []
            for p, s, h, mode in part:
                same = (f"[ -f \"$d\" ] && [ \"$(stat -c %s -- \"$d\")\" = {s} ] && "
                        f"[ \"$(sha256sum -- \"$d\" | cut -c1-64)\" = {h} ]")
                if mode == "new":
                    put = (f"if [ -e \"$d\" ] || [ -L \"$d\" ]; then rm -f -- \"$f\"; {same} || "
                           f"printf '%s\\texiste\\n' \"$d\"; else mv -n -- \"$f\" \"$d\"; "
                           f"if [ -e \"$f\" ]; then rm -f -- \"$f\"; printf '%s\\texiste\\n' \"$d\"; fi; fi")
                elif mode == "repair":
                    put = "mv -f -- \"$f\" \"$d\""
                else:
                    put = (f"if [ -e \"$d\" ]; then mv -f -- \"$d\" \"$d\"{q(mode.split(':', 1)[1])}; fi; "
                           "mv -f -- \"$f\" \"$d\"")
                cmds.append(f"f={q(p + '.part')}; d={q(p)}; if [ -f \"$f\" ] && [ \"$(stat -c %s -- \"$f\")\" = {s} ] && "
                            f"[ \"$(sha256sum -- \"$f\" | cut -c1-64)\" = {h} ]; then {put}; "
                            f"else rm -f -- \"$f\"; printf '%s\\tnon conforme\\n' \"$d\"; fi")
            script = "; ".join(cmds) + "; true"
            out = self.sh(script, what="contrôle des copies distantes").stdout.decode("utf-8", "replace")
            bad += [tuple(x.rsplit("\t", 1)) for x in out.splitlines() if "\t" in x]
        return bad

    def same_file(self, local, remote):
        return False  # la sonde d'offload_step couvre une destination ssh qui serait ce PC

    def get_file(self, remote, local_part, progress=None):
        """Rapatrie `remote` dans `local_part` (sortie standard de ssh écrite directement dans le
        fichier) ; rend (octets, sha256 du fichier local)."""
        err = tempfile.TemporaryFile()
        with open(local_part, "wb") as out:
            proc = self._popen(f"cat -- {q(remote)}", stdout=out, stderr=err)
            rc = proc.wait()
        if rc != 0:
            err.seek(0)
            raise Fail(E_UNREACHABLE if rc == 255 else E_TRANSFER, f"rapatriement en échec (code {rc}) : "
                       + err.read().decode("utf-8", "replace").strip()[-400:])
        return os.path.getsize(local_part), sha256_file(local_part)

    def rename(self, src, dst):
        self.sh(f"mv -f -- {q(src)} {q(dst)}", what="renommage distant")

    def remove(self, path):
        self.sh(f"rm -f -- {q(path)}", what="suppression distante")

    def rmtree(self, path):
        self.sh(f"rm -rf -- {q(path)}", what="suppression distante")

    def read_text(self, path):
        p = self.sh(f"cat -- {q(path)}", check=False, what="lecture distante")
        return p.stdout.decode("utf-8") if p.returncode == 0 else None

    def write_text(self, path, text):
        self.sh(f"mkdir -p {q(posixpath.dirname(path))} && cat > {q(path + '.tmp')} && "
                f"mv -f -- {q(path + '.tmp')} {q(path)}", data=text.encode("utf-8"), what="écriture distante")

    def tar_put(self, dest, members):
        """Envoie [(chemin local, nom relatif)] dans le dossier distant `dest` (tar sur ssh)."""
        err = tempfile.TemporaryFile()
        proc = self._popen(f"mkdir -p {q(dest)} && tar -xf - -C {q(dest)}", stdin=subprocess.PIPE,
                           stdout=subprocess.DEVNULL, stderr=err)
        try:
            with tarfile.open(fileobj=proc.stdin, mode="w|", format=tarfile.PAX_FORMAT) as tf:
                for lp, arc in members:
                    ti = tf.gettarinfo(lp, arcname=arc)
                    ti.uid = ti.gid = 0
                    ti.uname = ti.gname = ""
                    ti.mode = 0o644
                    with open(lp, "rb") as fh:
                        tf.addfile(ti, fh)
            proc.stdin.close()
        except OSError as e:
            proc.kill()
            proc.wait()
            raise Fail(E_TRANSFER, f"envoi interrompu : {e}")
        rc = proc.wait()
        if rc != 0:
            err.seek(0)
            raise Fail(E_UNREACHABLE if rc == 255 else E_TRANSFER, f"envoi en échec (code {rc}) : "
                       + err.read().decode("utf-8", "replace").strip()[-400:])

    def tar_get(self, parent, name, local_dest):
        """Rapatrie le dossier distant parent/name dans local_dest/name (tar sur ssh)."""
        err = tempfile.TemporaryFile()
        proc = self._popen(f"tar -cf - -C {q(parent)} {q(name)}", stdout=subprocess.PIPE, stderr=err)
        try:
            with tarfile.open(fileobj=proc.stdout, mode="r|") as tf:
                try:
                    tf.extractall(local_dest, filter="data")
                except TypeError:  # Python sans filtre d'extraction
                    tf.extractall(local_dest)
        except (OSError, tarfile.TarError) as e:
            proc.kill()
            proc.wait()
            raise Fail(E_TRANSFER, f"rapatriement interrompu ({name}) : {e}")
        rc = proc.wait()
        if rc != 0:
            err.seek(0)
            raise Fail(E_UNREACHABLE if rc == 255 else E_TRANSFER, f"rapatriement en échec (code {rc}) : "
                       + err.read().decode("utf-8", "replace").strip()[-400:])

    def tree_hashes(self, parent, name):
        """{chemin relatif à parent: (taille, sha256)} de tous les fichiers de parent/name."""
        p = self.sh(f"cd {q(parent)} && find {q(name)} -type f -printf '%s\\t%p\\n' | sort -k2 | "
                    "while IFS=\"$(printf '\\t')\" read -r s f; do printf '%s\\t%s\\t%s\\n' \"$s\" "
                    "\"$(sha256sum -- \"$f\" | cut -c1-64)\" \"$f\"; done", what="empreintes distantes")
        out = {}
        for line in p.stdout.decode("utf-8", "replace").splitlines():
            s, h, f = line.split("\t", 2)
            out[f] = (int(s), h)
        return out

    def busy(self, patterns):
        """Vrai si un travail prioritaire tourne (motif `pgrep -f` ; le 1er caractère entre crochets
        pour que la commande de contrôle ne se reconnaisse pas elle-même)."""
        found = []
        for pat in patterns:
            pat = pat.strip()
            rx = f"[{pat[0]}]{pat[1:]}"
            p = self.sh(f"pgrep -f -- {q(rx)} > /dev/null && echo oui || echo non", what="charge distante")
            if p.stdout.decode().strip() == "oui":
                found.append(pat)
        return found

    def run_logged(self, script):
        """Commande longue : rend (code, sortie). Code 255 = liaison perdue."""
        p = self._popen(script, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        out = p.stdout.read()
        rc = p.wait()
        return rc, out.decode("utf-8", "replace")


class LocalTransport:
    """Destination LOCALE (disque externe, tests sans réseau) : mêmes opérations, en Python."""
    kind = "local"

    def __init__(self):
        self.host = socket.gethostname()

    def label(self):
        return "destination locale (OFFLOAD_SSH=local)"

    def ping(self):
        return self.host

    def expand(self, path):
        return os.path.expanduser(path).replace("\\", "/")

    def free_bytes(self, path):
        os.makedirs(path, exist_ok=True)
        return shutil.disk_usage(path).free

    def stat_hash(self, paths, hashed=True, cwd=None):
        out = {}
        for f in paths:
            p = os.path.join(cwd, f) if cwd else f
            if os.path.isfile(p):
                out[f] = (os.path.getsize(p), sha256_file(p) if hashed else None)
            else:
                out[f] = None
        return out

    def put_file(self, local, remote, progress=None):
        part = remote + ".part"
        os.makedirs(os.path.dirname(part), exist_ok=True)
        h, n = hashlib.sha256(), 0
        try:
            with open(local, "rb") as fh, open(part, "wb") as out:
                while True:
                    b = fh.read(CHUNK)
                    if not b:
                        break
                    h.update(b)
                    out.write(b)
                    n += len(b)
                    if progress:
                        progress(n)
        except OSError as e:
            raise Fail(E_TRANSFER, f"transfert interrompu ({os.path.basename(local)}) : {e}")
        return n, h.hexdigest()

    def put_many(self, dest, items):
        for lp, rel in items:
            self.put_file(lp, posixpath.join(dest, rel))

    def commit_parts(self, items):
        bad = []
        for p, s, h, mode in items:
            part = p + ".part"
            if not (os.path.isfile(part) and os.path.getsize(part) == s and sha256_file(part) == h):
                if os.path.exists(part):
                    os.remove(part)
                bad.append((p, "non conforme"))
                continue
            if mode == "new":
                if os.path.lexists(p):
                    os.remove(part)
                    if not (os.path.isfile(p) and os.path.getsize(p) == s and sha256_file(p) == h):
                        bad.append((p, "existe"))
                    continue
                try:
                    os.link(part, p)  # échoue si le chemin final existe : jamais écrasé
                except FileExistsError:
                    os.remove(part)
                    bad.append((p, "existe"))
                    continue
                except OSError:  # système de fichiers sans liens physiques
                    if os.path.lexists(p):
                        os.remove(part)
                        bad.append((p, "existe"))
                        continue
                    os.replace(part, p)
                    continue
                os.remove(part)
            elif mode == "repair":
                os.replace(part, p)
            else:
                if os.path.lexists(p):
                    os.replace(p, p + mode.split(":", 1)[1])
                os.replace(part, p)
        return bad

    def same_file(self, local, remote):
        try:
            return os.path.samefile(local, remote)
        except OSError:
            return False

    def get_file(self, remote, local_part, progress=None):
        h, n = hashlib.sha256(), 0
        try:
            with open(remote, "rb") as fh, open(local_part, "wb") as out:
                while True:
                    b = fh.read(CHUNK)
                    if not b:
                        break
                    h.update(b)
                    out.write(b)
                    n += len(b)
        except OSError as e:
            raise Fail(E_TRANSFER, f"rapatriement interrompu ({remote}) : {e}")
        return n, h.hexdigest()

    def rename(self, src, dst):
        os.replace(src, dst)

    def remove(self, path):
        if os.path.exists(path):
            os.remove(path)

    def rmtree(self, path):
        shutil.rmtree(path, ignore_errors=True)

    def read_text(self, path):
        try:
            with open(path, encoding="utf-8") as fh:
                return fh.read()
        except OSError:
            return None

    def write_text(self, path, text):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path + ".tmp", "w", encoding="utf-8", newline="\n") as fh:
            fh.write(text)
        os.replace(path + ".tmp", path)


def need_ssh(t, what):
    if t.kind != "ssh":
        raise Fail(E_USAGE, f"{what} exige la machine de calcul (OFFLOAD_SSH), pas une destination locale")


# --------------------------------------------------------------------------- émetteur

# Émetteurs plein écran : lab-tx, et l'application du produit (rafales FF1) : vorqalux depuis
# IND-I2-13, vorqalux-tx avant (binaires de séance antérieurs).
TX_IMAGES = ("lab-tx", "vorqalux-tx", "vorqalux")


def tx_running():
    """Vrai si un émetteur plein écran (lab-tx, ou vorqalux, ex-vorqalux-tx, des rafales FF1) tourne sur ce PC
    (aucun transfert pendant l'affichage)."""
    try:
        if os.name == "nt":
            for img in TX_IMAGES:
                p = subprocess.run(["tasklist", "/FI", f"IMAGENAME eq {img}.exe", "/FO", "CSV", "/NH"],
                                   capture_output=True, timeout=30)
                if f"{img}.exe".encode() in p.stdout.lower():
                    return True
            return False
        return any(subprocess.run(["pgrep", "-x", img], capture_output=True, timeout=30).returncode == 0
                   for img in TX_IMAGES)
    except (OSError, subprocess.TimeoutExpired):
        return False


def is_ff1(rj):
    """Rafale FF1 (lab-run.sh --ff1) : émetteur du produit, aucune campagne ni analyse lab-frame."""
    return rj.get("profile") in ("ff1", "ff1h")   # ff1h : prise FF1-H sur l'émission continue (séance G)


def tx_guard(cfg):
    if not cfg.allow_tx and tx_running():
        raise Fail(E_TX, "un émetteur plein écran (lab-tx, vorqalux-tx ou vorqalux) tourne : aucun transfert pendant "
                         "l'affichage (décharger après la capture : vqremote.sh offload <étape | séance>)")


def tx_wait(cfg, limit_s=1800):
    """Codes lancés en parallèle de la séance : attend que lab-tx soit arrêté avant de rapatrier
    les résultats (quelques Mio), pour ne jamais transférer pendant l'affichage."""
    t0 = time.time()
    said = False
    while not cfg.allow_tx and tx_running():
        if not said:
            log("   lab-tx tourne : rapatriement des résultats différé jusqu'à son arrêt")
            said = True
        if time.time() - t0 > limit_s:
            raise Fail(E_TX, "lab-tx tourne depuis plus de 30 min : résultats laissés sur la machine de "
                             "calcul, relancer vqremote.sh codes --force plus tard")
        time.sleep(5)


# --------------------------------------------------------------------------- étapes

def is_step(path):
    return os.path.isfile(os.path.join(path, "run.json"))


def natural_key(s):
    return [int(x) if x.isdigit() else x for x in re.split(r"(\d+)", s)]


def targets(path):
    """Étapes désignées : le dossier lui-même s'il contient run.json, sinon ses sous-dossiers."""
    path = os.path.normpath(path)
    if is_step(path):
        return [path]
    if not os.path.isdir(path):
        raise Fail(E_USAGE, f"dossier introuvable : {path}")
    steps = [os.path.join(path, d) for d in sorted(os.listdir(path), key=natural_key)
             if is_step(os.path.join(path, d))]
    if not steps:
        raise Fail(E_USAGE, f"aucune étape (run.json) dans {path}")
    return steps


def session_env_of(path):
    path = os.path.normpath(path)
    d = os.path.dirname(path) if is_step(path) else path
    return os.path.join(d, "session.env")


def rel_of(run):
    run = os.path.normpath(run)
    return os.path.basename(os.path.dirname(run)), os.path.basename(run)


def txlog_rel(run, rj):
    tx = rj.get("txlog")
    if not tx or not os.path.exists(tx):
        return None, None
    try:
        rel = os.path.relpath(os.path.abspath(tx), os.path.abspath(run))
    except ValueError:  # autre lecteur
        rel = ".."
    if rel.startswith(".."):
        rel = "txlog/" + os.path.basename(tx)
    return rel.replace(os.sep, "/"), tx


def step_files(run, rj):
    """[(chemin relatif « / », source locale, brut ?)] du jeu à décharger : capture/<jeu>/* (tous
    fichiers), run.json, la campagne (campaign/<nom>) et le journal lab-tx s'il a servi."""
    files = []
    cap = os.path.join(run, "capture", rj["set"])
    if not os.path.isdir(cap):
        raise Fail(E_USAGE, f"jeu de captures absent : {cap}")
    for root, dirs, names in os.walk(cap):
        dirs.sort()
        for nm in sorted(names):
            if nm.endswith((".part", ".tmp")):
                continue
            p = os.path.join(root, nm)
            rel = "capture/" + rj["set"] + "/" + os.path.relpath(p, cap).replace(os.sep, "/")
            files.append((rel, p, nm in RAW_NAMES))
    files.append(("run.json", os.path.join(run, "run.json"), False))
    if is_ff1(rj):
        # Rafale FF1 (lab-run.sh --ff1) : aucune campagne lab-frame ; le fichier émis est identifié par
        # son SHA-256 dans run.json (décodage --expect-sha256), le bilan de l'émetteur l'accompagne.
        bilan = os.path.join(run, "tx_bilan.json")
        if os.path.isfile(bilan):
            files.append(("tx_bilan.json", bilan, False))
    else:
        camp = rj.get("campaign")
        if not camp or not os.path.isfile(camp):
            raise Fail(E_USAGE, f"campagne de run.json introuvable : {camp}")
        files.append(("campaign/" + os.path.basename(camp), camp, False))
    rel, tx = txlog_rel(run, rj)
    if rel:
        files.append((rel, tx, False))
    return files


def load_offload(run):
    p = os.path.join(run, "offload.json")
    if not os.path.exists(p):
        return None
    try:
        oj = load_json(p)
    except (OSError, ValueError):
        return None
    return oj if oj.get("format") == OFFLOAD_FORMAT else None


@contextlib.contextmanager
def step_lock(run):
    """Verrou exclusif de l'étape (<étape>/.vqremote.lock) : deux commandes vqremote qui écrivent
    (offload, fetch-raw, codes, equiv) ne travaillent jamais en même temps sur la même étape. Verrou
    du système (msvcrt / fcntl) : libéré à la fin du processus, même tué ; le fichier vide reste."""
    p = os.path.join(run, ".vqremote.lock")
    fh = open(p, "a+b")
    try:
        try:
            if os.name == "nt":
                import msvcrt
                fh.seek(0)
                msvcrt.locking(fh.fileno(), msvcrt.LK_NBLCK, 1)
            else:
                import fcntl
                fcntl.flock(fh.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError:
            raise Fail(E_LOCKED, "une autre commande vqremote travaille déjà sur cette étape (verrou "
                                 ".vqremote.lock) : attendre sa fin ; rien n'est copié ni supprimé")
        try:
            yield
        finally:
            if os.name == "nt":
                fh.seek(0)
                msvcrt.locking(fh.fileno(), msvcrt.LK_UNLCK, 1)
    finally:
        fh.close()


def raw_problems(run, rj):
    """Brut LOCAL conforme à meta.json et run.json ? (taille luma = w×h×n, chroma = (w/2)×(h/2)×2×n,
    capteur = taille demandée) ; rend la liste des écarts (vide si conforme). Contrôlé AVANT toute
    copie : un brut tronqué après le contrôle d'étape n'est jamais déchargé puis supprimé."""
    cap = os.path.join(run, "capture", rj["set"])
    try:
        meta = load_json(os.path.join(cap, "meta.json"))
        w, h, n = int(meta["width"]), int(meta["height"]), int(meta["frame_count"])
    except (OSError, ValueError, KeyError, TypeError) as e:
        return [f"meta.json illisible ({e})"]
    probs = []
    if rj.get("size") and rj["size"] != f"{w}x{h}":
        probs.append(f"capteur {w}×{h} ≠ {rj['size']} demandé (run.json)")
    want = {"luma.raw": w * h * n}
    if meta.get("chroma"):
        want["chroma.raw"] = (w // 2) * (h // 2) * 2 * n
    for nm in RAW_NAMES:
        p = os.path.join(cap, nm)
        if not os.path.exists(p):
            continue
        got = os.path.getsize(p)
        if nm not in want:
            probs.append(f"{nm} présent alors que meta.json n'annonce pas de chroma")
        elif got != want[nm]:
            probs.append(f"{nm} : {got} octets ≠ {want[nm]} attendus ({w}×{h}×{n}) : NON conforme")
    return probs


def within(a, b):
    """Vrai si le chemin a est b ou se trouve sous b."""
    a, b = os.path.normcase(a), os.path.normcase(b)
    try:
        return os.path.commonpath([a, b]) == b
    except ValueError:  # autres lecteurs
        return False


def check_not_source(t, run, dest):
    """Refuse (code 2) une destination qui serait la source elle-même : sinon toutes les empreintes
    « distantes » concordent et l'unique copie du brut serait supprimée. Destination locale :
    comparaison des chemins réels ; tout transport : une sonde au nom aléatoire écrite dans le
    dossier de destination ne doit PAS apparaître dans le dossier d'étape local (jonction, lien,
    partage réseau, ssh vers ce même PC)."""
    session = os.path.dirname(os.path.normpath(run))
    if t.kind == "local":
        d = os.path.realpath(dest)
        for x in (os.path.realpath(run), os.path.realpath(session)):
            if within(d, x) or within(x, d):
                raise Fail(E_USAGE, f"destination {dest} = la source elle-même, ou dans la séance (OFFLOAD_DIR = "
                                    "dossier des séances ?) : rien n'est copié ni supprimé ; choisir une "
                                    "destination HORS du dossier de séance")
    probe = ".vq-sonde-" + secrets.token_hex(8)
    rp = posixpath.join(dest, probe)
    t.write_text(rp, "sonde vqremote : destination distincte de la source ?\n")
    seen = os.path.exists(os.path.join(run, probe))
    t.remove(rp)
    if seen:
        lp = os.path.join(run, probe)
        if os.path.exists(lp):
            os.remove(lp)
        raise Fail(E_USAGE, f"la destination {dest} désigne la source elle-même (lien, jonction, partage) : "
                            "rien n'est copié ni supprimé ; choisir une autre destination")


def run_check(run):
    """Relance check_run.py (même interpréteur) ; rend (code, ligne du critère luma.raw)."""
    p = subprocess.run([sys.executable, "-I", "-B", "-X", "utf8", CHECK_RUN, run, "--quiet"],
                       capture_output=True)
    line = ""
    try:
        chk = load_json(os.path.join(run, "check.json"))
        for it in chk.get("criteria", []):
            if it.get("critere") == "volume luma.raw":
                line = f"[{it['verdict']}] {it['detail']}"
        return p.returncode, chk.get("verdict"), line
    except (OSError, ValueError):
        return p.returncode, None, line


# --------------------------------------------------------------------------- offload

def eligibility(run, rj, include_failed):
    chk_p = os.path.join(run, "check.json")
    if not os.path.exists(chk_p):
        raise Fail(E_INELIGIBLE, "contrôle absent (check.json) : lab-run.sh --check-only <étape> d'abord")
    verdict = load_json(chk_p).get("verdict")
    if rj.get("analyze") is not False and not os.path.exists(os.path.join(run, "analyse", "report.json")):
        raise Fail(E_INELIGIBLE, "analyse locale absente (analyse/report.json) : le brut n'est déchargé qu'après analyse")
    if verdict == "ÉCHEC" and not include_failed:
        raise Fail(E_INELIGIBLE, "étape en ÉCHEC : à refaire ; brut GARDÉ en local, non déchargé "
                                 "(--include-failed pour le copier sans le supprimer)")
    return verdict


LOCAL_SHA = {}  # empreintes des bruts locaux calculées pendant cette commande (bilan exact)


def path_key(p):
    return os.path.normcase(os.path.abspath(p))


def offload_step(cfg, t, run, keep_raw=False, include_failed=False, verify=False, quiet_skip=False,
                 replace=False):
    session, name = rel_of(run)
    rj = load_json(os.path.join(run, "run.json"))
    verdict = eligibility(run, rj, include_failed)
    keep = keep_raw or verdict == "ÉCHEC"
    probs = raw_problems(run, rj)
    if probs:
        if not include_failed:
            raise Fail(E_INELIGIBLE, "brut local non conforme (" + " ; ".join(probs) + ") : ni copié ni "
                                     "supprimé ; étape à refaire (--include-failed pour le copier sans le supprimer)")
        log(f"   {name} : brut non conforme (" + " ; ".join(probs) + ") : copié pour examen, GARDÉ en local")
        keep = True
    prev = load_offload(run)
    files = step_files(run, rj)
    local_rels = {rel for rel, _, _ in files}
    carried = []  # bruts déjà déchargés et supprimés en local : entrées de l'ancien offload.json
    if prev and prev.get("verified"):
        for f in prev.get("files", []):
            if f.get("raw") and f["path"] not in local_rels:
                carried.append(f)
    if not any(raw for _, _, raw in files) and not carried:
        raise Fail(E_INELIGIBLE, "aucun brut à décharger (luma.raw absent, pas d'offload.json vérifié)")
    if prev and prev.get("verified") and not any(raw for _, _, raw in files) and not verify:
        if not quiet_skip:
            log(f"== {name} : déjà déchargé et vérifié le {prev.get('date')} (offload.json) ; --verify pour revérifier")
        return E_OK
    tx_guard(cfg)
    log(f"== {name} : déchargement vers {t.label()} - {session}/{name}")
    t0 = time.time()
    manifest = []
    for rel, src, raw in files:
        st = os.stat(src)
        manifest.append({"path": rel, "size": st.st_size, "sha256": sha256_file(src), "raw": raw,
                         "_src": src, "_mtime": st.st_mtime_ns})
        if raw:
            LOCAL_SHA[path_key(src)] = (st.st_size, manifest[-1]["sha256"], st.st_mtime_ns)
    hash_s = time.time() - t0
    # Empreinte ATTESTÉE (offload.json vérifié) : un fichier local qui en diffère (brut rapatrié puis
    # modifié, mauvais fichier remis à sa place) n'est jamais envoyé à la place de l'original vérifié.
    att = {f["path"]: f for f in prev.get("files", [])} if prev and prev.get("verified") else {}
    mism = [(m, att[m["path"]]) for m in manifest if m["path"] in att
            and (att[m["path"]]["size"], att[m["path"]]["sha256"]) != (m["size"], m["sha256"])]
    if mism and not replace:
        raise Fail(E_VERIFY, "fichier local DIFFÉRENT de l'empreinte attestée par offload.json (déchargement "
                             f"vérifié du {prev.get('date')}) : "
                   + " ; ".join(f"{m['path']} local {m['sha256'][:16]}… ({m['size']} octets) ≠ attesté "
                                f"{a['sha256'][:16]}… ({a['size']} octets)" for m, a in mism)
                   + " - rien n'est copié ni supprimé, la copie distante vérifiée reste intacte ; remettre "
                     "l'original (vqremote.sh fetch-raw --replace) ou, sur décision explicite, --replace "
                     "(l'ancienne copie distante est alors gardée à côté)")
    host = t.ping()
    root = cfg.data_root(t)
    dest = posixpath.join(root, session, name)
    check_not_source(t, run, dest)
    entries = manifest + [dict(f, _src=None) for f in carried]
    before = t.stat_hash([posixpath.join(dest, m["path"]) for m in entries])
    todo, conflicts = [], []
    suffix = ".remplace-" + stamp()
    for m in entries:
        have = before.get(posixpath.join(dest, m["path"]))
        if have == (m["size"], m["sha256"]):
            continue
        if m["_src"] is None:
            raise Fail(E_VERIFY, f"{m['path']} : absent en local (déchargé le {prev.get('date')}) et "
                                 f"{'absent' if have is None else 'DIFFÉRENT'} sur la destination - rien n'est "
                                 "supprimé ; brut à retrouver (sauvegarde) ou étape à refaire")
        a = att.get(m["path"])
        if have is None:
            mode = "new"
        elif a and (a["size"], a["sha256"]) == (m["size"], m["sha256"]):
            mode = "repair"  # copie distante altérée ; le local est l'original attesté
        elif replace:
            mode = "aside:" + suffix
        else:
            conflicts.append((m, have))
            continue
        todo.append(dict(m, _mode=mode, _had=have))
    if conflicts:
        raise Fail(E_VERIFY, "fichier(s) présent(s) déjà sur la destination avec un AUTRE contenu (autre séance "
                             "de même nom ? brut local modifié ?) : "
                   + " ; ".join(f"{m['path']} distant {h[1][:16]}… ({h[0]} octets) ≠ local {m['sha256'][:16]}… "
                                f"({m['size']} octets)" for m, h in conflicts[:6])
                   + (" …" if len(conflicts) > 6 else "")
                   + " - rien n'est copié, écrasé ni supprimé ; renommer le dossier de séance, changer "
                     "OFFLOAD_DIR, ou --replace (décision explicite : l'ancienne copie distante est gardée à côté)")
    need = sum(m["size"] for m in todo)
    if todo:
        free = t.free_bytes(dest)
        if free < need + cfg.margin:
            raise Fail(E_SPACE, f"espace libre sur la destination {gib(free)} < {gib(need)} à copier + "
                                f"{gib(cfg.margin)} de marge : rien n'est copié ni supprimé")
    t1 = time.time()
    sent = sum(m["size"] for m in todo)
    # Chaque fichier arrive en <chemin>.part (petits fichiers : un seul flux tar), puis UNE commande
    # contrôle taille et SHA-256 de chaque .part et ne renomme que les copies conformes.
    small = [m for m in todo if m["size"] < 64 * MIB]
    if small:
        t.put_many(dest, [(m["_src"], m["path"]) for m in small])
    for m in todo:
        if m in small:
            continue

        def progress(n, m=m):
            log(f"   envoi de {m['path']} ({m['size'] / MIB:.0f} Mio)…")
        n, h = t.put_file(m["_src"], posixpath.join(dest, m["path"]), progress)
        if n != m["size"] or (h is not None and h != m["sha256"]):
            raise Fail(E_VERIFY, f"{m['path']} modifié en local pendant le transfert : rien n'est supprimé")
    xfer_s = time.time() - t1
    bad = t.commit_parts([(posixpath.join(dest, m["path"]), m["size"], m["sha256"], m["_mode"]) for m in todo])
    if bad:
        why = {"existe": "fichier final apparu sur la destination pendant le transfert, jamais écrasé",
               "non conforme": "copie ≠ locale (taille ou SHA-256)"}
        raise Fail(E_VERIFY, "copie distante écartée : " + " ; ".join(f"{p} ({why.get(r, r)})" for p, r in bad)
                   + " - rien n'est supprimé en local")
    replaced = [{"path": m["path"], "kept_as": m["path"] + suffix, "old_size": m["_had"][0],
                 "old_sha256": m["_had"][1]} for m in todo if m["_mode"].startswith("aside:")]
    for r in replaced:
        log(f"   --replace : ancienne copie distante gardée : {r['kept_as']} ({r['old_sha256'][:16]}…)")
    t2 = time.time()
    after = t.stat_hash([posixpath.join(dest, m["path"]) for m in entries])
    bad = [m["path"] for m in entries if after.get(posixpath.join(dest, m["path"])) != (m["size"], m["sha256"])]
    if bad:
        raise Fail(E_VERIFY, "vérification finale en échec (taille ou SHA-256) : " + ", ".join(bad)
                   + " - rien n'est supprimé")
    verify_s = time.time() - t2
    hist = list((prev or {}).get("history", []))
    hist.append({"action": "offload", "date": now_iso(), "bytes_sent": sent, "files_sent": len(todo),
                 "seconds_transfer": round(xfer_s, 3), "seconds_verify": round(verify_s, 3)})
    if replaced:
        hist[-1]["replaced"] = replaced
    repaired = [m["path"] for m in todo if m["_mode"] == "repair"]
    if repaired:
        hist[-1]["repaired"] = repaired
    oj = {
        "format": OFFLOAD_FORMAT, "step": name, "session": session, "set": rj["set"],
        "nature": "SIMULATION" if rj.get("mode") == "simulate" else "mesure physique",
        "txlog": txlog_rel(run, rj)[0],
        "dest": {"kind": t.kind, "label": t.label(), "host": host, "root_var": "OFFLOAD_DIR",
                 "offload_dir": cfg.dir or (cfg.lab.rstrip("/") + "/data"), "rel": f"{session}/{name}"},
        "files": [{"path": m["path"], "size": m["size"], "sha256": m["sha256"], "raw": m["raw"],
                   "remote_verified": True} for m in entries],
        "bytes_total": sum(m["size"] for m in entries), "bytes_sent": sent,
        "seconds_hash_local": round(hash_s, 3), "seconds_transfer": round(xfer_s, 3),
        "seconds_verify": round(verify_s, 3),
        "mib_s": round(sent / MIB / xfer_s, 1) if sent and xfer_s > 0 else None,
        "date": now_iso(), "verified": True,
        "raw_deleted": list((prev or {}).get("raw_deleted", [])), "history": hist,
    }
    write_json(os.path.join(run, "offload.json"), oj)
    rate = f", {oj['mib_s']} Mio/s" if oj["mib_s"] else ""
    log(f"   vérifié des deux côtés : {len(entries)} fichiers, {gib(oj['bytes_total'])} ; copiés "
        f"{len(todo)} ({gib(sent)} en {xfer_s:.1f} s{rate}), vérification {verify_s:.1f} s")
    if keep:
        why = "étape en ÉCHEC" if verdict == "ÉCHEC" else "brut non conforme" if probs else "--keep-raw"
        log(f"   brut GARDÉ en local ({why})")
        return E_OK
    raws = [m for m in manifest if m["raw"]]
    for m in raws:  # tout est contrôlé AVANT la première suppression
        st = os.stat(m["_src"])
        if st.st_size != m["size"] or st.st_mtime_ns != m["_mtime"]:
            raise Fail(E_VERIFY, f"{m['path']} modifié depuis le calcul d'empreinte : NON supprimé")
        if t.same_file(m["_src"], posixpath.join(dest, m["path"])):
            raise Fail(E_USAGE, f"{m['path']} : la copie « distante » est le fichier local lui-même : NON supprimé")
    if raw_problems(run, rj):
        raise Fail(E_INELIGIBLE, "brut local devenu non conforme pendant le déchargement : NON supprimé")
    deleted = []
    for m in raws:
        os.remove(m["_src"])
        deleted.append(m["path"])
    if deleted:
        oj["raw_deleted"] = sorted(set(oj["raw_deleted"]) | set(deleted))
        oj["history"][-1]["raw_deleted"] = deleted
        write_json(os.path.join(run, "offload.json"), oj)
        rc, v, line = run_check(run)
        log(f"   supprimé en local : {', '.join(deleted)} ; contrôle relancé : {v} - {line}")
        if v == "ÉCHEC" and verdict != "ÉCHEC":
            raise Fail(E_VERIFY, "le contrôle relancé après suppression est en ÉCHEC (voir check.txt)")
    return E_OK


def verify_step(cfg, t, run):
    session, name = rel_of(run)
    oj = load_offload(run)
    if not oj or not oj.get("verified"):
        raise Fail(E_INELIGIBLE, f"{name} : pas de déchargement vérifié (offload.json)")
    t.ping()
    dest = posixpath.join(cfg.data_root(t), session, name)
    got = t.stat_hash([posixpath.join(dest, f["path"]) for f in oj["files"]])
    bad = [f["path"] for f in oj["files"] if got.get(posixpath.join(dest, f["path"])) != (f["size"], f["sha256"])]
    if bad:
        raise Fail(E_VERIFY, f"{name} : copie distante DIFFÉRENTE d'offload.json : " + ", ".join(bad))
    log(f"== {name} : copie distante conforme à offload.json ({len(oj['files'])} fichiers, {gib(oj['bytes_total'])})")
    return oj, dest


# --------------------------------------------------------------------------- rapatriement du brut

def fetch_raw_step(cfg, t, run, force_disk=False, replace=False):
    session, name = rel_of(run)
    oj = load_offload(run)
    if not oj or not oj.get("verified"):
        raise Fail(E_INELIGIBLE, f"{name} : pas de déchargement vérifié (offload.json)")
    todo, differ = [], []
    for f in oj["files"]:
        if not f["path"].startswith("capture/"):
            continue
        lp = os.path.join(run, *f["path"].split("/"))
        if os.path.exists(lp):
            lh = sha256_file(lp)
            if os.path.getsize(lp) == f["size"] and lh == f["sha256"]:
                continue
            differ.append((f, lh))
        todo.append((f, lp))
    if differ and not replace:
        raise Fail(E_VERIFY, "fichier local présent et DIFFÉRENT d'offload.json : "
                   + " ; ".join(f"{f['path']} local {lh[:16]}… ≠ attesté {f['sha256'][:16]}…" for f, lh in differ)
                   + " - rien n'est écrasé ; --replace pour le garder à côté (<fichier>.avant-rapatriement-<date>) "
                     "et rapatrier l'original")
    aside = ".avant-rapatriement-" + stamp()
    if not todo:
        log(f"== {name} : brut déjà présent en local et conforme à offload.json")
        return E_OK
    need = sum(f["size"] for f, _ in todo)
    free = shutil.disk_usage(run).free
    if free < need + 2 * GIB and not force_disk:
        raise Fail(E_LOCAL_SPACE, f"espace libre local {gib(free)} < {gib(need)} + 2 Gio (--force-disk)")
    t.ping()
    dest = posixpath.join(cfg.data_root(t), session, name)
    log(f"== {name} : rapatriement du brut depuis {t.label()} ({gib(need)})")
    t0 = time.time()
    got_n = 0
    for f, lp in todo:
        part = lp + ".part"
        os.makedirs(os.path.dirname(lp), exist_ok=True)
        try:
            n, h = t.get_file(posixpath.join(dest, f["path"]), part)
        except Fail:
            if os.path.exists(part):
                os.remove(part)
            raise
        if (n, h) != (f["size"], f["sha256"]):
            os.remove(part)
            raise Fail(E_VERIFY, f"{f['path']} : copie distante ({n} octets, {h[:16]}…) DIFFÉRENTE "
                                 f"d'offload.json ({f['size']}, {f['sha256'][:16]}…) : rien n'est écrit en local")
        if os.path.exists(lp):  # --replace seulement (sinon refusé plus haut) : gardé à côté
            os.replace(lp, lp + aside)
            log(f"   --replace : ancien fichier local gardé : {f['path']}{aside}")
        os.replace(part, lp)
        got_n += n
    dt = time.time() - t0
    oj.setdefault("history", []).append({"action": "fetch-raw", "date": now_iso(), "bytes": got_n,
                                         "seconds": round(dt, 3), "mib_s": round(got_n / MIB / dt, 1) if dt > 0 else None,
                                         "files": [f["path"] for f, _ in todo]})
    if differ:
        oj["history"][-1]["kept_local_as"] = [f["path"] + aside for f, _ in differ]
    write_json(os.path.join(run, "offload.json"), oj)
    r = run.replace("\\", "/")
    log(f"   {len(todo)} fichier(s), {gib(got_n)} en {dt:.1f} s, SHA-256 conformes à offload.json. "
        f"Rejouer : vqlab analyze {r}/capture/{oj['set']} … ; pour libérer à nouveau : vqremote.sh offload {r}")
    return E_OK


# --------------------------------------------------------------------------- build distant

def git(*args):
    p = subprocess.run(["git", "-C", REPO] + list(args), capture_output=True)
    if p.returncode != 0:
        raise Fail(E_USAGE, f"git {' '.join(args)} : {p.stderr.decode('utf-8', 'replace').strip()}")
    return p.stdout.decode("utf-8", "replace")


def source_manifest():
    """Fichiers d'entrée du build de vqlab (suivis, ou nouveaux non ignorés) et leur empreinte :
    SHA-256 des lignes « sha256␠␠chemin » triées par chemin (format de sha256sum)."""
    out = git("ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", *BUILD_PATHS)
    files = sorted({f for f in out.split("\0") if f and os.path.isfile(os.path.join(REPO, f))})
    lines = {f: sha256_file(os.path.join(REPO, f)) for f in files}
    text = "".join(f"{lines[f]}  {f}\n" for f in files)
    return files, lines, hashlib.sha256(text.encode("utf-8")).hexdigest(), text


def git_state():
    commit = git("rev-parse", "HEAD").strip()
    dirty = bool(git("status", "--porcelain", "--", *BUILD_PATHS).strip())
    return commit, dirty


def toolchain_env(cfg, t, lab):
    env = f"export CARGO_HOME={q(lab + '/cargo-home')} CARGO_TARGET_DIR={q(lab + '/target')}"
    if cfg.toolchain:
        tc = t.expand(cfg.toolchain)
        env += f" RUSTUP_HOME={q(tc + '/rustup')} PATH={q(tc + '/cargo/bin')}:\"$PATH\""
    return env


def load_policy(cfg, t, threads=None):
    busy = t.busy(cfg.busy)
    if busy:
        return busy, "nice -n 19 ", 2
    n = threads if threads is not None else cfg.threads
    return busy, "", n


def sync_registry(t, lab):
    """Copie hors ligne du registre cargo local (index et archives, sans réseau) vers
    $OFFLOAD_LAB/cargo-home : le build distant reste --offline --locked, sans toucher au cargo
    partagé de la machine de calcul."""
    ch = os.environ.get("VQ_LOCAL_CARGO_HOME") or os.environ.get("CARGO_HOME") or LOCAL_CARGO_HOME
    reg = os.path.join(ch, "registry")
    local = {}
    for sub in ("index", "cache"):
        for d, _, names in os.walk(os.path.join(reg, sub)):
            for nm in names:
                p = os.path.join(d, nm)
                local["registry/" + os.path.relpath(p, reg).replace(os.sep, "/")] = (p, os.path.getsize(p))
    if not local:
        raise Fail(E_USAGE, f"registre cargo local introuvable : {reg} (VQ_LOCAL_CARGO_HOME)")
    p = t.sh(f"mkdir -p {q(lab + '/cargo-home')} && cd {q(lab + '/cargo-home')} && "
             "find registry/index registry/cache -type f -printf '%p\\t%s\\n' 2> /dev/null || true",
             what="registre distant")
    remote = {}
    for line in p.stdout.decode("utf-8", "replace").splitlines():
        f, s = line.rsplit("\t", 1)
        remote[f] = int(s)
    todo = [(lp, rel) for rel, (lp, sz) in sorted(local.items()) if remote.get(rel) != sz]
    if todo:
        t.tar_put(lab + "/cargo-home", todo)
    log(f"   registre cargo : {len(local)} fichiers, {len(todo)} copiés (copie hors ligne du registre local)")


def build(cfg, t, jobs=None):
    need_ssh(t, "build")
    host = t.ping()
    lab = t.expand(cfg.lab).rstrip("/")
    files, lines, fp, text = source_manifest()
    commit, dirty = git_state()
    log(f"== build distant de vqlab sur {host} : commit {commit[:10]}{' + modifications locales' if dirty else ''}, "
        f"{len(files)} fichiers, empreinte {fp[:16]}…")
    sync_registry(t, lab)
    t.rmtree(lab + "/src.new")
    t.tar_put(lab + "/src.new", [(os.path.join(REPO, f), f) for f in files])
    got = t.stat_hash(files, cwd=lab + "/src.new")
    bad = [f for f in files if got.get(f) != (os.path.getsize(os.path.join(REPO, f)), lines[f])]
    if bad:
        raise Fail(E_VERIFY, "sources distantes différentes après copie : " + ", ".join(bad[:10]))
    t.sh(f"cd {q(lab)} && rm -rf src.old && if [ -d src ]; then mv src src.old; fi && mv src.new src && rm -rf src.old",
         what="remplacement des sources")
    t.write_text(lab + "/build_sources.sha256", text)
    busy, nice, n = load_policy(cfg, t, jobs)
    jarg = f" -j {n}" if n else ""
    script = (f"cd {q(lab + '/src/research/lab')} && {toolchain_env(cfg, t, lab)} && rustc -V && cargo -V && "
              f"{nice}cargo build --offline --locked --release -p vqlab{jarg}")
    start = now_iso()
    log(f"   {start} : cargo build --release -p vqlab{jarg}" + (f" (nice 19 : {', '.join(busy)} tourne)" if busy else ""))
    t0 = time.time()
    rc, out = t.run_logged(script)
    end = now_iso()
    t.write_text(lab + "/build.log", out)
    if rc != 0:
        raise Fail(E_UNREACHABLE if rc == 255 else E_REMOTE_CMD,
                   f"cargo build distant en échec (code {rc}) :\n" + "\n".join(out.splitlines()[-25:]))
    vers = out.splitlines()[:2]
    binp = lab + "/target/release/vqlab"
    bsize, bsha = t.stat_hash([binp])[binp]
    tool = t.sh(f"{q(binp)} --version", what="vqlab --version").stdout.decode().strip()
    bj = {"format": BUILD_FORMAT, "host": host, "commit": commit, "dirty": dirty,
          "src_fingerprint": fp, "src_files": len(files), "binary": "target/release/vqlab",
          "binary_sha256": bsha, "binary_size": bsize, "tool": tool,
          "rustc": vers[0] if vers else None, "cargo": vers[1] if len(vers) > 1 else None,
          "build_args": ["build", "--offline", "--locked", "--release", "-p", "vqlab"] + (["-j", str(n)] if n else []),
          "nice": bool(nice), "busy": busy, "started": start, "ended": end,
          "seconds": round(time.time() - t0, 1)}
    t.write_text(lab + "/build.json", json.dumps(bj, ensure_ascii=False, indent=1) + "\n")
    log(f"   {end} : construit en {bj['seconds']} s - {tool}, binaire SHA-256 {bsha[:16]}…, {bj['rustc']}")
    return bj


def check_build(cfg, t, quiet=False):
    need_ssh(t, "le binaire distant")
    lab = t.expand(cfg.lab).rstrip("/")
    raw = t.read_text(lab + "/build.json")
    if not raw:
        raise Fail(E_BUILD, "aucun build distant (build.json) : vqremote.sh build")
    bj = json.loads(raw)
    binp = lab + "/" + bj["binary"]
    got = t.stat_hash([binp])[binp]
    if got is None or got[1] != bj["binary_sha256"]:
        raise Fail(E_BUILD, "binaire distant absent ou modifié depuis build.json : vqremote.sh build")
    files, lines, fp, _ = source_manifest()
    if fp != bj["src_fingerprint"]:
        remote = {}
        for line in (t.read_text(lab + "/build_sources.sha256") or "").splitlines():
            h, f = line.split("  ", 1)
            remote[f] = h
        diff = sorted(f for f in set(remote) | set(lines) if remote.get(f) != lines.get(f))
        raise Fail(E_BUILD, f"binaire distant construit sur d'AUTRES sources (commit {bj['commit'][:10]}, "
                            f"empreinte {bj['src_fingerprint'][:16]}… ≠ locale {fp[:16]}…) : "
                            + ", ".join(diff[:8]) + (" …" if len(diff) > 8 else "") + " - vqremote.sh build")
    if not quiet:
        log(f"== binaire distant conforme : {bj['tool']}, commit {bj['commit'][:10]}"
            f"{' (+ modifications)' if bj['dirty'] else ''}, sources {fp[:16]}…, binaire {bj['binary_sha256'][:16]}…")
    bj["_bin"] = binp
    return bj


# --------------------------------------------------------------------------- vqlab distant

def vqlab_args(rj, oj, dest, sub, out_rel):
    """Arguments de `vqlab analyze|codes` distants : EXACTEMENT ceux de lab-run.sh (campagne, écran,
    cadence, --txlog s'il a servi, --analyze-arg ; pour codes : --codes-arg ou le défaut)."""
    paths = [f["path"] for f in oj["files"]]
    camp = [p for p in paths if p.startswith("campaign/")]
    if len(camp) != 1:
        raise Fail(E_USAGE, "campagne absente du déchargement (offload.json)")
    a = [sub, posixpath.join(dest, "capture", rj["set"]), "--out", out_rel,
         "--campaign", posixpath.join(dest, camp[0]), "--screen", rj["screen_wh"],
         "--refresh", fmt_num(rj["refresh_hz"])]
    tx = oj.get("txlog")
    if tx and tx in paths:  # lab-run.sh ne passe --txlog que si le journal existait
        a += ["--txlog", posixpath.join(dest, tx)]
    notes = []
    an = rj.get("analyze_args")
    if an is None:
        an = []
        notes.append("run.json sans analyze_args (antérieur) : aucune option d'analyse supplémentaire supposée")
    for x in an:
        if re.match(r"^(?:[A-Za-z]:[\\/]|/)", x):
            raise Fail(E_USAGE, f"option d'analyse avec un chemin local non transposable : {x}")
    a += list(an)
    if sub == "codes":
        ca = rj.get("codes_args")
        if ca is None:
            ca = list(DEFAULT_CODES_ARGS)
            notes.append("run.json sans codes_args (antérieur) : défaut de lab-run.sh --codes")
        a += list(ca)
    return a, notes


def remote_vqlab(cfg, t, bj, dest, argv, out_rel, threads=None):
    busy, nice, n = load_policy(cfg, t, threads)
    th = ["--threads", str(n)] if n else []
    cmd = f"{nice}{q(bj['_bin'])} " + " ".join(q(x) for x in th + argv)
    script = (f"cd {q(dest)} && rm -rf {q(out_rel)} {q(out_rel + '.log')} && "
              f"mkdir -p {q(posixpath.dirname(out_rel) or '.')} && {cmd} > {q(out_rel + '.log')} 2>&1")
    start = now_iso()
    log(f"   {start} : vqlab {argv[0]} distant{' --threads ' + str(n) if n else ''}"
        + (f" (nice 19 : {', '.join(busy)} tourne)" if busy else ""))
    t0 = time.time()
    rc, out = t.run_logged(script)
    end = now_iso()
    secs = round(time.time() - t0, 1)
    if rc != 0:
        tail = (t.read_text(posixpath.join(dest, out_rel + ".log")) or out).replace("\r", "\n").splitlines()[-15:]
        raise Fail(E_UNREACHABLE if rc == 255 else E_REMOTE_CMD,
                   f"vqlab {argv[0]} distant en échec (code {rc}) :\n" + "\n".join(tail))
    log(f"   {end} : terminé en {secs} s")
    return {"started": start, "ended": end, "seconds": secs, "threads": n or "tous", "nice": bool(nice),
            "busy": busy, "argv": th + argv}


def fetch_tree(t, dest, name, local_parent, tmp_name):
    """Rapatrie dest/name dans local_parent/tmp_name/name et vérifie chaque fichier (taille,
    SHA-256) contre la machine de calcul ; rend {chemin relatif: (taille, sha)}."""
    tmp = os.path.join(local_parent, tmp_name)
    shutil.rmtree(tmp, ignore_errors=True)
    os.makedirs(tmp)
    want = t.tree_hashes(dest, name)
    t.tar_get(dest, name, tmp)
    got = {}
    for d, _, names in os.walk(os.path.join(tmp, name)):
        for nm in names:
            p = os.path.join(d, nm)
            got[os.path.relpath(p, tmp).replace(os.sep, "/")] = (os.path.getsize(p), sha256_file(p))
    if got != want:
        diff = sorted(f for f in set(got) | set(want) if got.get(f) != want.get(f))
        shutil.rmtree(tmp, ignore_errors=True)
        raise Fail(E_VERIFY, f"rapatriement de {name} non conforme : " + ", ".join(diff[:8]))
    return tmp, got


def clean_log(text):
    """Comme lab-run.sh : retours chariot en lignes, sans les lignes de progression."""
    lines = text.replace("\r", "\n").splitlines()
    return "\n".join(x for x in lines if x and not re.match(r"^analyse (\d|\(lot)", x)) + "\n"


def codes_step(cfg, t, run, force=False, threads=None):
    session, name = rel_of(run)
    rj = load_json(os.path.join(run, "run.json"))
    if is_ff1(rj):
        raise Fail(E_INELIGIBLE, f"{name} : rafale FF1 : `vqlab codes` ne lit pas la trame du produit "
                                 "(décodage : vorqalux-lab fast-decode sur la machine qui garde le brut)")
    oj = load_offload(run)
    if not oj or not oj.get("verified"):
        raise Fail(E_INELIGIBLE, f"{name} : brut non déchargé (vqremote.sh offload {run} d'abord)")
    local_codes = os.path.join(run, "codes")
    if os.path.exists(os.path.join(local_codes, "codes_states.csv")) and not force:
        log(f"== {name} : codes déjà présents ({'machine de calcul' if os.path.exists(os.path.join(local_codes, 'remote.json')) else 'local'}) ; --force pour les refaire")
        return E_OK
    bj = check_build(cfg, t, quiet=True)
    oj, dest = verify_step(cfg, t, run)
    argv, notes = vqlab_args(rj, oj, dest, "codes", "codes.tmp")
    for nt in notes:
        log("   NOTE : " + nt)
    run_info = remote_vqlab(cfg, t, bj, dest, argv, "codes.tmp", threads)
    t.sh(f"cd {q(dest)} && rm -rf codes codes.log && mv codes.tmp codes && mv codes.tmp.log codes.log",
         what="rangement des codes distants")
    tx_wait(cfg)
    tmp, got = fetch_tree(t, dest, "codes", run, "codes.part")
    logical = [("$OFFLOAD_DIR/" + session + "/" + name + x[len(dest):]) if x.startswith(dest) else x
               for x in run_info["argv"]]
    rem = {"format": CODES_FORMAT, "where": t.label(), "host": t.host,
           "dest": f"$OFFLOAD_DIR/{session}/{name}",
           "command": ["$OFFLOAD_LAB/" + bj["binary"]] + [x.replace("codes.tmp", "codes") for x in logical],
           "raw_verified": {f["path"]: f["sha256"] for f in oj["files"] if f.get("raw")},
           "binary_sha256": bj["binary_sha256"], "tool": bj["tool"], "commit": bj["commit"],
           "dirty": bj["dirty"], "src_fingerprint": bj["src_fingerprint"], "rustc": bj["rustc"],
           "started": run_info["started"], "ended": run_info["ended"], "seconds": run_info["seconds"],
           "threads": run_info["threads"], "nice": run_info["nice"], "busy": run_info["busy"],
           "notes": notes, "fetched": now_iso(),
           "files": [{"path": k, "size": v[0], "sha256": v[1]} for k, v in sorted(got.items())]}
    write_json(os.path.join(tmp, "codes", "remote.json"), rem)
    if os.path.exists(local_codes):
        old = f"{local_codes}.old-{time.strftime('%Y%m%d-%H%M%S')}"
        os.replace(local_codes, old)
        log(f"   anciens codes gardés dans {os.path.basename(old)}")
    os.replace(os.path.join(tmp, "codes"), local_codes)
    shutil.rmtree(tmp, ignore_errors=True)
    logtxt = t.read_text(posixpath.join(dest, "codes.log")) or ""
    lp = os.path.join(run, "codes.log")
    if os.path.exists(lp):
        lp = os.path.join(run, "codes_remote.log")
    with open(lp, "w", encoding="utf-8", newline="\n") as fh:
        fh.write(clean_log(logtxt))
    log(f"   codes rapatriés et vérifiés : {len(got)} fichiers → {name}/codes/ (remote.json)")
    return E_OK


# --------------------------------------------------------------------------- équivalence

def equiv_step(cfg, t, run, with_codes=True, rel_tol=None, abs_tol=0.0, threads=None,
               compare_only=False, strict=False):
    sys.path.insert(0, HERE)
    import compare_runs  # noqa: E402 (module voisin, chargé à la demande)
    if strict:
        rel_tol, abs_tol = 0.0, 0.0
    elif rel_tol is None:
        rel_tol = compare_runs.EQUIV_REL_TOL
    key_tol = {} if strict else None
    session, name = rel_of(run)
    rj = load_json(os.path.join(run, "run.json"))
    if is_ff1(rj):
        raise Fail(E_INELIGIBLE, f"{name} : rafale FF1 : aucune analyse lab-frame à comparer")
    if not os.path.exists(os.path.join(run, "analyse", "report.json")):
        raise Fail(E_INELIGIBLE, f"{name} : analyse locale absente")
    lc = os.path.join(run, "codes")
    eqdir = os.path.join(run, "equiv")
    target = os.path.join(eqdir, "remote")
    if with_codes and (not os.path.exists(os.path.join(lc, "codes_states.csv"))
                       or os.path.exists(os.path.join(lc, "remote.json"))):
        log(f"   {name} : pas de codes calculés en local : comparaison de l'analyse seule")
        with_codes = False
    if compare_only:
        prev = load_json(os.path.join(eqdir, "equiv.json")) if os.path.exists(os.path.join(eqdir, "equiv.json")) else {}
        if not os.path.isdir(os.path.join(target, "analyse")):
            raise Fail(E_INELIGIBLE, f"{name} : pas de résultats distants rapatriés (equiv/remote/)")
        with_codes = with_codes and os.path.isdir(os.path.join(target, "codes"))
        return equiv_report(compare_runs, t, prev.get("remote") or {}, run, name, lc, target, with_codes,
                            prev.get("runs") or {}, prev.get("notes") or [], rel_tol, abs_tol, key_tol)
    bj = check_build(cfg, t)
    if not os.path.exists(os.path.join(run, "capture", rj["set"], "luma.raw")):
        oj = load_offload(run)
        if not oj:
            raise Fail(E_INELIGIBLE, f"{name} : brut absent en local et non déchargé")
    else:
        offload_step(cfg, t, run, keep_raw=True, include_failed=True)  # jamais --replace ici
    oj, dest = verify_step(cfg, t, run)
    t.rmtree(posixpath.join(dest, "equiv"))
    info = {}
    a_args, notes = vqlab_args(rj, oj, dest, "analyze", "equiv/analyse")
    info["analyze"] = remote_vqlab(cfg, t, bj, dest, a_args, "equiv/analyse", threads)
    if with_codes:
        c_args, n2 = vqlab_args(rj, oj, dest, "codes", "equiv/codes")
        notes += n2
        info["codes"] = remote_vqlab(cfg, t, bj, dest, c_args, "equiv/codes", threads)
    os.makedirs(eqdir, exist_ok=True)
    tmp, got = fetch_tree(t, dest, "equiv", eqdir, "remote.part")
    shutil.rmtree(target, ignore_errors=True)
    os.replace(os.path.join(tmp, "equiv"), target)
    shutil.rmtree(tmp, ignore_errors=True)
    t.rmtree(posixpath.join(dest, "equiv"))
    remote = {"host": t.host, "tool": bj["tool"], "commit": bj["commit"], "dirty": bj["dirty"],
              "src_fingerprint": bj["src_fingerprint"], "binary_sha256": bj["binary_sha256"]}
    return equiv_report(compare_runs, t, remote, run, name, lc, target, with_codes, info, notes,
                        rel_tol, abs_tol, key_tol)


def equiv_report(compare_runs, t, remote, run, name, lc, target, with_codes, info, notes, rel_tol, abs_tol,
                 key_tol):
    """Compare analyse/ (et codes/) locaux aux résultats distants rapatriés ; écrit equiv.json et
    equiv.txt ; rend 0 si équivalents à la tolérance, 12 sinon."""
    eqdir = os.path.join(run, "equiv")
    reps = {"analyse": compare_runs.compare_trees(os.path.join(run, "analyse"), os.path.join(target, "analyse"),
                                                  rel_tol, abs_tol, key_tol=key_tol)}
    if with_codes:
        reps["codes"] = compare_runs.compare_trees(lc, os.path.join(target, "codes"), rel_tol, abs_tol,
                                                   key_tol=key_tol)
    ok = all(r["equivalents"] for r in reps.values())
    same = all(r["identiques"] for r in reps.values())
    out = {"format": "vqlab-equiv-1", "step": name, "local": "vqlab local (Windows)",
           "remote": remote, "runs": info, "notes": notes, "rel_tol": rel_tol, "abs_tol": abs_tol,
           "date": now_iso(), "identiques": same, "equivalents": ok, "comparaisons": reps}
    write_json(os.path.join(eqdir, "equiv.json"), out)
    txt = [f"== équivalence {name} : local (Windows) / machine de calcul ({remote.get('host')}, "
           f"{remote.get('tool')}, commit {str(remote.get('commit'))[:10]})"]
    for k, r in reps.items():
        txt.append(compare_runs.render(r, f"-- {k}"))
    txt.append(f"== {'IDENTIQUES' if same else 'ÉQUIVALENTS à la tolérance' if ok else 'DIFFÉRENTS'}")
    with open(os.path.join(eqdir, "equiv.txt"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(txt) + "\n")
    log("\n".join(txt))
    return E_OK if ok else E_EQUIV


# --------------------------------------------------------------------------- état

def status(path):
    rows = []
    for run in targets(path):
        _, name = rel_of(run)
        rj = load_json(os.path.join(run, "run.json"))
        chk = {}
        try:
            chk = load_json(os.path.join(run, "check.json"))
        except (OSError, ValueError):
            pass
        lp = os.path.join(run, "capture", rj.get("set", ""), "luma.raw")
        oj = load_offload(run)
        if os.path.exists(lp):
            raw = f"local {gib(os.path.getsize(lp))}" + (" (aussi déchargé)" if oj and oj.get("verified") else "")
        elif oj and oj.get("verified"):
            raw = f"déchargé, vérifié {oj.get('date', '')[:16]}"
        else:
            raw = "absent"
        cs = os.path.join(run, "codes", "codes_states.csv")
        codes = ("distant" if os.path.exists(os.path.join(run, "codes", "remote.json")) else "local") \
            if os.path.exists(cs) else "-"
        eq = "-"
        try:
            e = load_json(os.path.join(run, "equiv", "equiv.json"))
            eq = "identiques" if e.get("identiques") else "équivalents" if e.get("equivalents") else "DIFFÉRENTS"
        except (OSError, ValueError):
            pass
        rows.append((name, chk.get("verdict", "-"), raw, codes, eq))
    w = max(len(r[0]) for r in rows)
    log(f"{'étape'.ljust(w)}  verdict  brut                                 codes    équivalence")
    for r in rows:
        log(f"{r[0].ljust(w)}  {r[1]:<7}  {r[2]:<36} {r[3]:<8} {r[4]}")
    return E_OK


# --------------------------------------------------------------------------- commande

def parse(argv):
    if not argv or argv[0] in ("-h", "--help"):
        return None
    cmd, rest = argv[0], argv[1:]
    flags, opts, pos = set(), {}, []
    valued = {"--threads", "--jobs", "--rel-tol", "--abs-tol", "--env"}
    it = iter(rest)
    for a in it:
        if a in valued:
            v = next(it, None)
            if v is None:
                return None
            opts[a] = v
        elif a.startswith("--"):
            flags.add(a)
        else:
            pos.append(a)
    return cmd, flags, opts, pos


KNOWN_FLAGS = {"--keep-raw", "--include-failed", "--verify", "--force", "--force-disk", "--no-codes",
               "--compare-only", "--strict", "--replace"}
LOCKING = {"offload", "fetch-raw", "codes", "equiv"}


def raw_situation(run):
    """État du brut d'une étape après un déchargement : « supprimé » (déchargé, vérifié, plus en
    local), « local+déchargé » (chaque brut local est attesté par un offload.json vérifié : même
    taille, et même SHA-256 s'il a été calculé pendant cette commande), « différent » (brut local
    ≠ empreinte attestée), « local » (au moins un brut local SANS copie vérifiée), « absent »."""
    try:
        rj = load_json(os.path.join(run, "run.json"))
    except (OSError, ValueError):
        return "absent"
    cap = os.path.join(run, "capture", rj.get("set", ""))
    oj = load_offload(run)
    att = {f["path"]: f for f in oj.get("files", [])} if oj and oj.get("verified") else {}
    present = [nm for nm in RAW_NAMES if os.path.exists(os.path.join(cap, nm))]
    if not present:
        return "supprimé" if any(f.get("raw") for f in att.values()) else "absent"
    state = "local+déchargé"
    for nm in present:
        p = os.path.join(cap, nm)
        a = att.get(f"capture/{rj['set']}/{nm}")
        if not a:
            return "local"
        st = os.stat(p)
        known = LOCAL_SHA.get(path_key(p))
        if a["size"] != st.st_size or (known and known[2] == st.st_mtime_ns and known[1] != a["sha256"]):
            state = "différent"
    return state


def offload_summary(steps):
    """Bilan de fin de déchargement relu sur disque (pas déduit des codes) ; rend le nombre
    d'étapes dont un brut reste en local sans copie vérifiée qui lui corresponde."""
    groups = {"supprimé": [], "local+déchargé": [], "différent": [], "local": [], "absent": []}
    for run in steps:
        groups[raw_situation(run)].append(rel_of(run)[1])
    log(f"== bilan du déchargement : {len(steps)} étape(s)")
    for k, label in (("supprimé", "brut déchargé, vérifié, supprimé en local"),
                     ("local+déchargé", "brut local, aussi déchargé"),
                     ("différent", "brut local DIFFÉRENT de la copie vérifiée (offload.json), gardé"),
                     ("local", "brut local NON déchargé"), ("absent", "brut absent, sans déchargement vérifié")):
        if groups[k]:
            log(f"   {label} : {', '.join(groups[k])}")
    return len(groups["local"]) + len(groups["différent"])


def main(argv):
    p = parse(argv)
    if p is None:
        print(__doc__)
        return E_USAGE
    cmd, flags, opts, pos = p
    bad = flags - KNOWN_FLAGS
    if bad:
        log(f"vqremote : option inconnue {sorted(bad)[0]}")
        return E_USAGE
    threads = int(opts["--threads"]) if "--threads" in opts else None
    try:
        if cmd == "status":
            if len(pos) != 1:
                raise Fail(E_USAGE, "status <étape|séance>")
            return status(pos[0])
        env_file = opts.get("--env") or (session_env_of(pos[0]) if pos else None)
        if env_file is None and os.environ.get("VQLAB_SESSION"):
            env_file = os.path.join(os.environ["VQLAB_SESSION"], "session.env")
        cfg = Config(env_file)
        if cmd in ("build", "check-build"):
            t = cfg.transport()
            if cmd == "build":
                build(cfg, t, int(opts["--jobs"]) if "--jobs" in opts else None)
            else:
                check_build(cfg, t)
            return E_OK
        if len(pos) != 1:
            raise Fail(E_USAGE, f"{cmd} <étape|séance>")
        steps = targets(pos[0])
        t = cfg.transport()
        if cmd in ("fetch-raw", "equiv") and len(steps) != 1:
            raise Fail(E_USAGE, f"{cmd} : une étape à la fois")
        if cmd not in ("offload", "verify", "codes", "fetch-raw", "equiv"):
            raise Fail(E_USAGE, f"commande inconnue : {cmd}")
        worst = E_OK
        for run in steps:
            try:
                with (step_lock(run) if cmd in LOCKING else contextlib.nullcontext()):
                    if cmd == "offload":
                        offload_step(cfg, t, run, "--keep-raw" in flags, "--include-failed" in flags,
                                     "--verify" in flags, quiet_skip=False, replace="--replace" in flags)
                    elif cmd == "verify":
                        verify_step(cfg, t, run)
                    elif cmd == "codes":
                        codes_step(cfg, t, run, "--force" in flags, threads)
                    elif cmd == "fetch-raw":
                        fetch_raw_step(cfg, t, run, "--force-disk" in flags, "--replace" in flags)
                    else:
                        rc = equiv_step(cfg, t, run, "--no-codes" not in flags,
                                        float(opts["--rel-tol"]) if "--rel-tol" in opts else None,
                                        float(opts.get("--abs-tol", 0)), threads,
                                        "--compare-only" in flags, "--strict" in flags)
                        worst = worst or rc
            except (Fail, OSError) as e:
                if isinstance(e, OSError):
                    e = Fail(E_TRANSFER, f"erreur d'entrée-sortie (transfert interrompu ?) : {e}")
                _, name = rel_of(run)
                log(f"== {name} : {'NON ÉLIGIBLE' if e.code == E_INELIGIBLE else 'ERREUR'} (code {e.code}) : {e}")
                if e.code == E_INELIGIBLE and len(steps) > 1:
                    continue  # séance : étape sautée ; le bilan ci-dessous dit si un brut reste en local
                if e.code == E_USAGE and len(steps) == 1 and cmd != "offload":
                    raise e
                worst = worst or e.code
                if e.code in (E_UNREACHABLE, E_TX, E_SPACE, E_BUILD):
                    break  # inutile d'essayer les étapes suivantes
        if cmd == "offload":
            n_local = offload_summary(steps)
            if worst:
                log(f"   aucune suppression locale sur une erreur. Reprise : vqremote.sh offload {pos[0]}")
            if n_local and not worst:
                log("   code 8 : un brut reste en local SANS copie vérifiée (étape en ÉCHEC, non conforme ou "
                    "non contrôlée : la refaire, ou --include-failed pour la copier sans la supprimer)")
                worst = E_INELIGIBLE
        return worst
    except Fail as e:
        log(f"vqremote : {e} (code {e.code})")
        return e.code
    except OSError as e:
        log(f"vqremote : erreur d'entrée-sortie : {e} (code {E_TRANSFER})")
        return E_TRANSFER


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
