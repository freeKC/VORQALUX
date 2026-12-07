"""Archive des pièces légères de la séance G (2026-12-06) dans docs/reports/data/g_seance_20261206/.

Usage : python -I -B -X utf8 archiver.py <séance> <journaux wf> <travail> <dépôt>
LECTURE SEULE de la séance. Chaque fichier copié est contrôlé : aucun numéro de série (valeur lue dans
<séance>/session.env sans l'afficher, et motif R + 10 caractères alphanumériques majuscules), aucun
dossier utilisateur de Windows, aucune adresse électronique ; le chemin absolu du dossier de séance est remplacé par « <séance> »
(et celui du dossier de travail par « <travail> ») ; fins de ligne LF. manifeste.csv dit, pour chaque
fichier, sa source, le SHA-256 de la source et la transformation ; SHA256SUMS.txt les empreintes archivées.
"""
import csv, hashlib, io, json, os, re, sys

S, WF, W, REPO = (a.rstrip("/") for a in sys.argv[1:5])
DEST = REPO + "/docs/reports/data/g_seance_20261206"
SER = re.search(r"R[A-Z0-9]{10}", open(S + "/session.env", encoding="utf-8").read()).group(0)
MOTIF = re.compile(r"(?<![A-Za-z0-9])R[A-Z0-9]{10}(?![A-Za-z0-9])")
MAIL = re.compile(r"[\w.+-]+@[\w-]+\.[\w.]+")
EM = {"GC": "E20261206-223329-GC", "GA": "E20261206-231249-GA"}
PRISES = {"GC": ["GC-E4", "GC-E1", "GC-E3", "GC-E5p", "GC-E5", "GC-E2"], "GA": ["GA-E1", "GA-E3"]}
manifeste = []


def sha(b):
    return hashlib.sha256(b).hexdigest()


def ecrire(rel, data, source, transfo):
    b = data if isinstance(data, bytes) else data.encode("utf-8")
    t = b.decode("utf-8")
    assert SER not in t, rel
    m = [x for x in MOTIF.findall(t)]
    assert not m, (rel, "motif de série")
    assert ("Us" + "ers") not in t and (":/" + "us" + "ers") not in t.lower(), rel
    assert not MAIL.findall(t), (rel, "adresse")
    p = DEST + "/" + rel
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "wb") as fh:
        fh.write(b)
    assert len(b) <= 2 * 1024 * 1024, rel
    manifeste.append((rel, source, transfo))


def copier(src, rel, extrait=None):
    raw = open(src, "rb").read()
    t = raw.decode("utf-8")
    t2 = t.replace("\r\n", "\n")
    transfo = []
    if t2 != t:
        transfo.append("CRLF→LF")
    for a, b in ((S, "<séance>"), (S.replace("/", "\\"), "<séance>"), (W, "<travail>")):
        if a in t2:
            t2 = t2.replace(a, b)
            transfo.append(f"chemin → {b}")
    if extrait:
        t2 = extrait(t2)
        transfo.append("extrait")
    src_rel = src.replace(S, "<séance>").replace(W, "<travail>").replace(WF, "<journaux>")
    ecrire(rel, t2, f"{src_rel} (SHA-256 {sha(raw)})", "copie exacte" if not transfo else " ; ".join(transfo))


for lab, E in EM.items():
    A = f"{S}/analyse/{E}"
    copier(f"{A}/bilan.json", f"{E}/bilan.json")
    copier(f"{A}/recepteurs.json", f"{E}/recepteurs.json")
    copier(f"{A}/decoder.sh", f"{E}/decoder.sh")
    copier(f"{WF}/bilan_{lab}_sortie.txt", f"{E}/bilan_sortie.txt")
    copier(f"{WF}/decoder_G_{E}.log", f"{E}/decoder_journal.log")
    for x in ("debut", "fin"):
        copier(f"{WF}/decoder_G_{E}.{x}", f"{E}/decoder_journal.{x}")
    lignes = open(f"{S}/emissions/{E}/txlog.jsonl", encoding="utf-8").read().splitlines()
    assert json.loads(lignes[0]).get("type") == "start" and json.loads(lignes[-1]).get("type") == "end"
    copier(f"{S}/emissions/{E}/txlog.jsonl", f"{E}/emission_start_end.jsonl",
           extrait=lambda t, L=lignes: L[0] + "\n" + L[-1] + "\n")
    copier(f"{S}/emissions/{E}/tx.out", f"{E}/emission_tx_out.txt")
    copier(f"{S}/emissions/{E}/report.json", f"{E}/emission_report.json")
    copier(f"{S}/emissions/{E}/emission.json", f"{E}/emission.json")
    for pr in PRISES[lab]:
        R = f"{A}/rx/{pr}"
        D = f"{E}/{pr}"
        copier(f"{S}/{pr}/check.txt", f"{D}/check.txt")
        copier(f"{S}/{pr}/emission_prise.json", f"{D}/emission_prise.json")
        for sous in ("dec_eq", "dec", "dec_xd"):
            if not os.path.isdir(f"{R}/{sous}"):
                continue
            for f in ("summary.txt", "summary.json", "types.csv", "codes.csv"):
                copier(f"{R}/{sous}/rapport/{f}", f"{D}/{sous}/{f}")
            copier(f"{R}/{sous}.log", f"{D}/{sous}.log")
            copier(f"{R}/{sous}/reprise.json", f"{D}/{sous}/reprise.json")
        for sous in ("ff1run_eq", "ff1run"):
            for f in ("verdict.json", "types_rejeu.csv", "summary.txt"):
                copier(f"{R}/{sous}/{f}", f"{D}/{sous}/{f}")
            copier(f"{R}/{sous}.log", f"{D}/{sous}.log")
            v = json.load(open(f"{R}/{sous}/verdict.json", encoding="utf-8"))
            if v.get("exit_code") == 4:
                copier(f"{R}/{sous}/produit_rejeu.csv", f"{D}/{sous}/produit_rejeu.csv")
for pr in ("GC-E1", "GA-E1"):
    N = f"{W}/net/{pr}"
    if os.path.isfile(f"{N}/verdict.json"):
        for f in ("verdict.json", "types_rejeu.csv", "blocks.csv", "ff1_blocks.csv", "gmi.csv", "summary.txt"):
            copier(f"{N}/{f}", f"net_etoile/{pr}/{f}")
        copier(f"{W}/net/{pr}.log", f"net_etoile/{pr}/ff1run.log")
        copier(f"{W}/net/{pr}.fin", f"net_etoile/{pr}/ff1run.fin")
copier(f"{W}/net/net_etoile.sh", "net_etoile/net_etoile.sh")
for f in ("releves.json", "predictions.json", "calculs_rapport.json", "appareil.json"):
    copier(f"{W}/{f}", f"calculs/{f}")
for f in ("releves.py", "predictions.py", "tables.py", "calculs.py", "appareil.py", "archiver.py"):
    copier(f"{W}/scripts/{f}", f"scripts/{f}")
for f in ("cadrages.csv", "geometrie_prises.csv", "predictions_echelle_mesuree.csv", "rebilan_controle.txt"):
    if os.path.isfile(f"{W}/{f}"):
        copier(f"{W}/{f}", f"calculs/{f}")
buf = io.StringIO()
w = csv.writer(buf, lineterminator="\n")
w.writerow(["fichier", "source", "transformation"])
for r in sorted(manifeste):
    w.writerow(r)
ecrire("manifeste.csv", buf.getvalue(), "archiver.py", "écrit")
sums = []
for root, _, files in os.walk(DEST):
    for f in files:
        p = os.path.join(root, f).replace("\\", "/")
        rel = p[len(DEST) + 1:]
        if rel == "SHA256SUMS.txt":
            continue
        sums.append((rel, sha(open(p, "rb").read())))
with open(DEST + "/SHA256SUMS.txt", "w", encoding="utf-8", newline="\n") as fh:
    for rel, h in sorted(sums):
        fh.write(f"{h}  {rel}\n")
tot = sum(os.path.getsize(os.path.join(r, f)) for r, _, fs in os.walk(DEST) for f in fs)
print(f"{len(sums) + 1} fichiers, {tot} octets")
