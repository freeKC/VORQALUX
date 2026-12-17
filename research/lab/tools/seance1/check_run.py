#!/usr/bin/env python3
"""Critères de validité d'une étape de mesure du labo (capture + analyse), écrits par lab-run.sh.

Usage : python -I -X utf8 research/lab/tools/seance1/check_run.py <répertoire d'étape> [--quiet]

Lit <étape>/run.json, le jeu de captures (<étape>/capture/<jeu>/ : meta.json, frames.jsonl,
stats.json et pull.json s'ils existent) et l'analyse (<étape>/analyse/ : report.json,
conditions.csv, frames.csv, ramp.csv). Écrit <étape>/check.json et <étape>/check.txt.

Verdicts : OK, ALERTE (capture exploitable, défaut à noter dans le rapport), ÉCHEC (refaire la
capture). Code de sortie : 0 sans ÉCHEC, 1 avec au moins un ÉCHEC, 2 si les fichiers manquent.
Le résidu d'homographie et l'échelle ne portent que sur les images verrouillées. L'état HDR de
l'écran (displays.json) est contrôlé quand l'étape l'exige (run.json → hdr_required ; séance A,
ADR 0012 : HDR inactif) ; tx_check.json (lab-run.sh --play) dit si l'émetteur affichait pendant
toute la rafale.
Les seuils sont des critères de séance (PROCEDURE.md §5), pas des mesures. Un jeu produit par
`vqlab simulate` est signalé SIMULATION partout.

Rafale FF1 (run.json → profile « ff1 », lab-run.sh --ff1 : émetteur du produit, AUCUNE analyse
lab-frame) : en plus du jeu, du rapatriement, du HDR et de tx_check.json, le fichier émis consigné,
le bilan de l'émetteur (tx_bilan.json : états prolongés ≤ 2 %, erreur ; code de sortie), les
horodatages capteur strictement croissants et, s'il a été fait, le décodage `vorqalux fast-decode`
(decode.json : un RÉSULTAT, jamais un ÉCHEC de la capture) ; pas de critère d'analyse.

Prise FF1-H de la séance G (run.json → profile « ff1h », émission continue, seanceG/emission.py) : comme
une rafale FF1, sans bilan d'émetteur par prise (l'émetteur tourne encore), plus : même émission et
émetteur vivant avant et après la prise (emission_prise.json ; sinon ÉCHEC, point 1 du critère de G),
programme, tenue et fichier de l'émission égaux à ceux du plan (ÉCHEC sinon), plage AE (30, 30)
(stats.json → resolved.ae_range ; ÉCHEC si autre), cadence de capture ≥ cadence d'états (ÉCHEC
sinon), cadence d'états mesurée (tx_check.json) à 5 % de la nominale (ÉCHEC sinon), distance de la
prise consignée (ALERTE sinon) ; emission_prise.json absent hors cadrage : ÉCHEC (point 1 non établi).

Brut déchargé (mode B, `tools/remote/vqremote.sh offload`) : si luma.raw (ou chroma.raw) est absent
mais que <étape>/offload.json atteste un déchargement VÉRIFIÉ (taille et SHA-256 des deux côtés) de
ce fichier, le contrôle de volume porte sur la taille enregistrée dans offload.json et le critère
est signalé « déchargé, vérifié » ; un brut absent SANS offload.json valide reste un ÉCHEC en
capture physique (ALERTE en simulation, où --drop-raw le supprime toujours).
"""
import csv
import json
import math
import os
import re
import statistics
import sys

OFFLOAD_FORMAT = "vqlab-offload-1"


def offload_entry(run, rel):
    """Entrée de <étape>/offload.json pour le fichier `rel` (chemin relatif à l'étape, « / »), si le
    déchargement a été vérifié des deux côtés : rend (entrée, offload.json) ou (None, raison)."""
    p = os.path.join(run, "offload.json")
    if not os.path.exists(p):
        return None, "offload.json absent"
    try:
        oj = load_json(p)
    except (OSError, ValueError) as e:
        return None, f"offload.json illisible ({e})"
    if not isinstance(oj, dict) or oj.get("format") != OFFLOAD_FORMAT or oj.get("verified") is not True:
        return None, "offload.json sans vérification aboutie"
    for f in oj.get("files") or []:
        if f.get("path") != rel:
            continue
        if (f.get("remote_verified") is True and isinstance(f.get("size"), int)
                and re.fullmatch(r"[0-9a-f]{64}", str(f.get("sha256") or ""))):
            return f, oj
        return None, f"{rel} non vérifié dans offload.json"
    return None, f"{rel} absent de offload.json"


def offloaded_detail(ent, oj):
    dest = (oj.get("dest") or {}).get("label") or "destination inconnue"
    return (f"déchargé, vérifié : {ent['size']} octets, SHA-256 {ent['sha256'][:16]}… "
            f"({dest}, {oj.get('date')}, offload.json)")


def load_json(p):
    with open(p, encoding="utf-8") as fh:
        return json.load(fh)


def read_csv(p):
    if not os.path.exists(p):
        return []
    with open(p, encoding="utf-8", newline="") as fh:
        return list(csv.DictReader(fh))


def fnum(x):
    try:
        v = float(x)
        return v if math.isfinite(v) else None
    except (TypeError, ValueError):
        return None


def kio(bits_or_bytes, bits=False):
    v = fnum(bits_or_bytes)
    if v is None:
        return "-"
    return f"{v / (8192.0 if bits else 1024.0):.1f}"


SCREEN_WH = {"A": (3200, 2000), "B": (1920, 1080)}


def hdr_required(rj):
    """État HDR exigé : run.json → hdr_required (lab-run.sh --hdr) ; à défaut, séance A (ADR 0012) :
    étapes A-r* et A-a2 « HDR inactif », A-a1 « HDR actif » ; sinon aucune exigence (None)."""
    if "hdr_required" in rj:
        return rj["hdr_required"]
    step = str(rj.get("step") or "")
    if re.match(r"A-r[0-9]", step) or step == "A-a2":   # A-r0a, A-r0b, A-r1, A-r2 (pas A-reglage)
        return False
    if step == "A-a1":
        return True
    return None


def check_screen(run, rj, ck, facts):
    """État HDR de l'écran de l'étape (displays.json écrit par lab-run.sh avant la rafale ; à défaut,
    enregistrement start du journal lab-tx)."""
    want = hdr_required(rj)
    hdr, source = None, None
    dp = os.path.join(run, "displays.json")
    if os.path.exists(dp):
        try:
            ds = load_json(dp)
            idx = rj.get("display")
            wh = SCREEN_WH.get(rj.get("screen"), (0, 0))
            if rj.get("screen_wh"):
                wh = tuple(int(v) for v in str(rj["screen_wh"]).split("x"))
            cand = [d for d in ds if idx is not None and str(d.get("index")) == str(idx)]
            if not cand:
                cand = [d for d in ds if (d.get("width"), d.get("height")) == wh]
            if len(cand) == 1 and cand[0].get("hdr_enabled") is not None:
                hdr, source = bool(cand[0]["hdr_enabled"]), f"displays.json, écran {cand[0].get('index')}"
        except (OSError, ValueError, TypeError):
            pass
    if hdr is None and rj.get("txlog") and os.path.exists(str(rj.get("txlog"))):
        try:
            with open(rj["txlog"], encoding="utf-8") as fh:
                first = json.loads(fh.readline())
            if first.get("type") == "start" and (first.get("display") or {}).get("hdr_enabled") is not None:
                hdr, source = bool(first["display"]["hdr_enabled"]), "journal lab-tx (start)"
        except (OSError, ValueError):
            pass
    facts["hdr_actif"] = None if hdr is None else ("oui" if hdr else "non")
    if want is None:
        return
    exp = "actif" if want else "inactif"
    if hdr is None:
        ck.add("ALERTE", "état HDR de l'écran", f"exigé {exp}, NON vérifié (displays.json absent ou illisible)")
    else:
        ck.ok(hdr == want, "état HDR de l'écran", f"HDR {'actif' if hdr else 'inactif'} ({source}) ; exigé {exp}",
              "ÉCHEC")


def check_emitter(run, rj, ck, facts):
    """L'émetteur affichait-il pendant toute la rafale ? (tx_check.json, lab-run.sh --play)."""
    p = os.path.join(run, "tx_check.json")
    if not os.path.exists(p):
        return
    try:
        tc = load_json(p)
    except (OSError, ValueError) as e:
        ck.add("ALERTE", "émetteur pendant la rafale", f"tx_check.json illisible ({e})")
        return
    v = tc.get("verdict")
    facts["emetteur_avance_s"] = tc.get("avance_s")
    facts["emetteur_marge_fin_s"] = tc.get("marge_fin_s")
    if tc.get("journal") == "vorqalux-ff1-txlog-1":   # rafale FF1 : états de la rafale (journal du produit)
        facts["emetteur_cadence_etats_rafale"] = tc.get("cadence_etats_mesuree")
        facts["emetteur_etats_prolonges_rafale"] = (f"{tc.get('etats_prolonges_rafale')} / {tc.get('etats_rafale')}"
                                                    if tc.get("etats_rafale") is not None else None)
    detail = (f"{v} : avance {tc.get('avance_s')} s, marge de fin {tc.get('marge_fin_s')} s, trou max "
              f"{tc.get('trou_max_ms')} ms, incertitude {tc.get('incertitude_ms')} ms"
              + (f" - {'; '.join(tc.get('raisons') or [])}" if tc.get("raisons") else ""))
    verdict = {"COUVERT": "OK", "PARTIEL": "ALERTE", "NON COUVERT": "ÉCHEC"}.get(v, "ALERTE")
    # Couverture INDÉTERMINÉE avec un vorqalux-tx sorti SEUL en erreur : lab-run.sh a rendu 23
    # (« à refaire ») et l'a consigné dans tx_check.json (a_refaire) ; le statut de l'étape ne doit
    # pas le contredire (ÉCHEC : ni déchargement ni suppression). run.json → tx_check porte la
    # même mention (étapes antérieures à ce champ).
    lab_run = tc.get("verdict_lab_run") or str(rj.get("tx_check") or "")
    if verdict != "ÉCHEC" and (tc.get("a_refaire") or lab_run.startswith("INDÉTERMINÉ, vorqalux-tx sorti en erreur")):
        verdict = "ÉCHEC"
        detail += f" - {lab_run or 'à refaire'} : rafale à refaire (lab-run.sh code 23)"
    ck.add(verdict, "émetteur pendant la rafale", detail)


DECODE_STATUS = {0: "PASS", 2: "INCOMPLETE", 3: "FAIL", 4: "REFUSED", 5: "NOTHING_RECEIVED"}


def check_ff1h(run, rj, ck, facts, cap):
    """Prise FF1-H sur l'émission continue (séance G, ARCHITECTURES_plan.md R-1.2) : continuité de
    l'émission, programme du plan, plage AE (30, 30), cadence de capture, distance consignée."""
    ff = rj.get("ff1") or {}
    em = rj.get("emission") or {}
    facts["emission"] = em.get("id")
    facts["ff1h_programme"] = ff.get("program")
    facts["distance_cm"] = rj.get("distance_cm")
    facts["distance_classe"] = rj.get("distance_classe")
    pp = os.path.join(run, "emission_prise.json")
    pr = None
    if os.path.exists(pp):
        try:
            pr = load_json(pp)
        except (OSError, ValueError):
            pr = None
    if pr is None and rj.get("cadrage"):
        ck.add("OK", "émission continue (avant et après la prise)", "sans objet : cadrage (vérifiée avant la capture)")
    elif pr is None:
        # Relecture du lot G0 : une prise sans jugement de continuité (lab-run.sh interrompu, ou « à vérifier »
        # sans jugement a posteriori possible) n'établit pas le point 1 du critère de G : à refaire.
        ck.add("ÉCHEC", "émission continue (avant et après la prise)",
               "NON vérifiée (emission_prise.json absent : lab-run.sh interrompu ? --finish refait le jugement a "
               "posteriori quand emission_avant.json existe) : point 1 du critère de G NON établi, prise à refaire")
    else:
        cov = pr.get("couverture") or {}
        facts["emission_couverture"] = cov.get("etat")
        facts["emission_etats_extraits"] = cov.get("etats")
        ck.ok(pr.get("identite_ok") is True, "émission continue (avant et après la prise)",
              f"{pr.get('emission_id')} : {pr.get('identite')}", "ÉCHEC")
    plan = ff.get("plan") or {}
    same = (ff.get("program") == plan.get("program") and ff.get("hold") == plan.get("hold")
            and ff.get("file_name") == plan.get("file_name"))
    ck.ok(same and ff.get("continuous") is True, "programme de l'émission = plan",
          f"émission {ff.get('program')}, tenue {ff.get('hold')}, {ff.get('file_name')} ; plan {plan.get('spec')}", "ÉCHEC")
    sp = os.path.join(cap, "stats.json")
    ae = None
    if os.path.exists(sp):
        try:
            ae = (load_json(sp).get("resolved") or {}).get("ae_range")
        except (OSError, ValueError):
            ae = None
    facts["ae_range"] = ae
    if ae is None:
        ck.add("ALERTE", "plage AE (30, 30)", "NON vérifiée (stats.json → resolved.ae_range absent)")
    else:
        ck.ok(str(ae).replace(" ", "") == "[30,30]", "plage AE (30, 30)", f"stats.json → resolved.ae_range = {ae}", "ÉCHEC")
    nominal = rj.get("cadence_etats_nominale")
    # Cadence d'états MESURÉE sur la portion du journal (tx_check.json) : à 5 % de la nominale du registre
    # (120 Hz / tenue), sinon ÉCHEC (relecture du lot G0 : un écran passé à 60 Hz donnait 10 états/s sans
    # alerte, et la prise sortait du registre).
    tcp = os.path.join(run, "tx_check.json")
    mes = None
    if os.path.exists(tcp):
        try:
            mes = load_json(tcp).get("cadence_etats_mesuree")
        except (OSError, ValueError):
            mes = None
    facts["cadence_etats_mesuree"] = mes
    if nominal and isinstance(mes, (int, float)) and not rj.get("cadrage"):
        ck.ok(abs(float(mes) - float(nominal)) <= 0.05 * float(nominal), "cadence d'états de l'émetteur = registre",
              f"{float(mes):.3f} états/s mesurés pour {float(nominal):.3f} nominaux (± 5 %)", "ÉCHEC")
    rate = facts.get("sensor_fps") or rj.get("rate_hz")
    if nominal and rate:
        ck.ok(float(rate) + 1e-6 >= float(nominal), "cadence de capture ≥ cadence d'états",
              f"{float(rate):.3f} i/s pour {float(nominal):.3f} états/s", "ÉCHEC")
    ck.ok(rj.get("distance_cm") is not None, "distance de la prise consignée",
          f"{rj.get('distance_cm')} cm ({rj.get('distance_classe')})")


def check_ff1(run, rj, ck, facts, frames):
    """Rafale FF1 (émetteur du produit, lab-run.sh --ff1) : ce qui se vérifie SANS analyse lab-frame,
    en plus du jeu (images, pertes, cadence, pose), du rapatriement, du HDR et de la couverture de
    l'émetteur (tx_check.json) déjà contrôlés : fichier émis consigné, contrôle de couverture fait,
    bilan de l'émetteur (états prolongés, critère L5 ≤ 2 %, erreur, code de sortie), horodatages
    capteur strictement croissants, décodage `fast-decode` s'il a été fait (decode.json). Le
    décodage est un RÉSULTAT, pas un critère de validité de la capture : jamais ÉCHEC."""
    ff = rj.get("ff1") or {}
    facts["nature_emission"] = "FF1, émetteur du produit (vorqalux-tx send --profile fast)"
    facts["ff1_fichier"] = ff.get("file_name")
    facts["ff1_sha256"] = ff.get("sha256")
    facts["ff1_octets"] = ff.get("size")
    facts["ff1_code"] = ff.get("code")
    facts["ff1_tenue"] = ff.get("hold")
    facts["ff1_codes_experimentaux"] = ff.get("experimental")
    sha_ok = bool(re.fullmatch(r"[0-9a-f]{64}", str(ff.get("sha256") or "")))
    ck.ok(sha_ok and isinstance(ff.get("size"), int), "fichier émis consigné",
          f"{ff.get('file_name')} : {ff.get('size')} octets, SHA-256 {str(ff.get('sha256'))[:16]}… (run.json → ff1)"
          if sha_ok else "run.json sans SHA-256 du fichier émis : décodage sans empreinte attendue")
    if not os.path.exists(os.path.join(run, "tx_check.json")):
        ck.add("ALERTE", "émetteur pendant la rafale", "NON contrôlé (tx_check.json absent : lab-run.sh interrompu ? "
                                                       "--finish le refait si clock.json et le journal existent)")
    # Bilan de l'émetteur (--report de vorqalux-tx) : écrit à l'arrêt ; une prise FF1-H est filmée sur une
    # émission continue encore en cours (bilan de l'émission : emissions/<id>/report.json, à son arrêt).
    bp = os.path.join(run, "tx_bilan.json")
    win = None
    if rj.get("profile") == "ff1h":
        return check_decode(run, ck, facts, frames, ff1h=True)
    if os.path.exists(bp):
        try:
            win = load_json(bp).get("window")
        except (OSError, ValueError):
            win = None
    if not isinstance(win, dict):
        ck.add("ALERTE", "bilan de l'émetteur", "tx_bilan.json absent ou sans objet window (émetteur tué ou mort ?)")
    else:
        pr = win.get("presents") or {}
        n, p = pr.get("states_complete"), pr.get("states_prolonged")
        ratio = pr.get("prolonged_ratio")
        facts["emetteur_etats_par_s"] = pr.get("states_per_s")
        facts["emetteur_etats_prolonges"] = p
        facts["emetteur_part_prolongee"] = ratio
        facts["emetteur_arret"] = win.get("stopped_by")
        if isinstance(ratio, (int, float)):
            ck.ok(ratio <= 0.02, "états prolongés (émetteur)",
                  f"{p} / {n} états complets ({100 * ratio:.2f} % ; critère L5 ≤ 2 %), "
                  f"{pr.get('states_per_s')} états/s mesurés par l'émetteur")
        else:
            ck.add("ALERTE", "états prolongés (émetteur)", "part d'états prolongés absente du bilan")
        if win.get("error"):
            ck.add("ALERTE", "erreur de l'émetteur", str(win.get("error")))
    rc = rj.get("tx_rc")
    if rc not in (None, 0):
        ck.add("ALERTE", "code de sortie de vorqalux-tx", f"{rc} (voir vorqalux-tx.out ; 1 erreur, 2 options refusées, "
                                                          "≥ 128 arrêté de force par lab-run.sh)")
    return check_decode(run, ck, facts, frames)


def check_decode(run, ck, facts, frames, ff1h=False):
    """Horodatages capteur et décodage `fast-decode` (rafale FF1 et prise FF1-H)."""
    # Horodatages capteur : strictement croissants (fast-decode remplace ceux qui reculent).
    ts = [f.get("sensor_timestamp_ns") for f in frames]
    missing_ts = sum(1 for t in ts if t is None)
    tsv = [t for t in ts if t is not None]
    back = sum(1 for a, b in zip(tsv, tsv[1:]) if b <= a)
    ck.ok(missing_ts == 0 and back == 0, "horodatages capteur",
          f"{len(tsv)} horodatages, {back} non croissant(s), {missing_ts} absent(s)")
    ck.add("OK", "analyse lab-frame", f"sans objet : {'prise FF1-H' if ff1h else 'rafale FF1'} (décodage par vorqalux "
                                       "fast-decode, decode.json)")
    dp = os.path.join(run, "decode.json")
    if not os.path.exists(dp):
        facts["decodage"] = "non fait (facultatif : lab-run.sh --finish <étape> --ff1-decode)"
        return
    try:
        dj = load_json(dp)
    except (OSError, ValueError) as e:
        ck.add("ALERTE", "décodage fast-decode", f"decode.json illisible ({e})")
        return
    code = dj.get("rc")
    status = dj.get("status") or DECODE_STATUS.get(code, "?")
    facts["decodage"] = status
    facts["decodage_code"] = code
    facts["decodage_utile_kio_s"] = dj.get("useful_kio_s")
    detail = (f"code {code} ({status}) : {dj.get('reason') or '-'} ; débit utile {dj.get('useful_kio_s')} Kio/s ; "
              f"résumé {dj.get('summary_txt')}")
    if code == 3:
        detail += " - SHA-256 DIFFÉRENT : défaut grave, tout garder"
    ck.add("OK" if code == 0 else "ALERTE", "décodage fast-decode", detail)


class Checker:
    def __init__(self):
        self.items = []

    def add(self, verdict, what, detail):
        self.items.append({"verdict": verdict, "critere": what, "detail": detail})

    def ok(self, cond, what, detail, bad="ALERTE"):
        self.add("OK" if cond else bad, what, detail)

    @property
    def failed(self):
        return any(i["verdict"] == "ÉCHEC" for i in self.items)


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    quiet = "--quiet" in sys.argv
    if len(args) != 1:
        print(__doc__)
        return 2
    run = args[0]
    try:
        rj = load_json(os.path.join(run, "run.json"))
    except (OSError, ValueError) as e:
        print(f"run.json illisible : {e}")
        return 2
    cap = os.path.join(run, "capture", rj["set"])
    ana = os.path.join(run, "analyse")
    sim = rj.get("mode") == "simulate"
    ck = Checker()
    facts = {"step": rj.get("step"), "nature": "SIMULATION" if sim else "mesure physique"}

    # ---------------------------------------------------------------- jeu de captures
    meta_p = os.path.join(cap, "meta.json")
    if not os.path.exists(meta_p):
        ck.add("ÉCHEC", "jeu complet", f"meta.json absent dans {cap}")
        return finish(run, ck, facts, [], quiet)
    meta = load_json(meta_p)
    if meta.get("device") == "vq-sim" and not sim:
        # Jeu produit par vq-sim derrière un faux téléphone (tests de l'outillage) : jamais une mesure.
        facts["nature"] = "SIMULATION (jeu vq-sim, faux téléphone)"
    w, h, n = meta["width"], meta["height"], meta["frame_count"]
    facts.update({"capture": f"{w}×{h}", "frame_count": n, "chroma": meta.get("chroma")})
    exp_w, exp_h = (int(v) for v in rj["size"].split("x"))
    ck.ok((w, h) == (exp_w, exp_h), "taille de capture", f"{w}×{h} (demandée {rj['size']})", "ÉCHEC")
    planned = int(rj["frames"])
    ck.ok(n >= 0.98 * planned, "nombre d'images", f"{n} enregistrées / {planned} prévues")
    lp = os.path.join(cap, "luma.raw")
    rel_cap = "capture/" + rj["set"] + "/"
    if os.path.exists(lp):
        luma = os.path.getsize(lp)
        ck.ok(luma == w * h * n, "volume luma.raw", f"{luma} octets = {w}×{h}×{n} : "
              f"{'conforme' if luma == w * h * n else 'NON conforme'}", "ÉCHEC")
        facts["brut"] = "local"
    else:
        ent, oj = offload_entry(run, rel_cap + "luma.raw")
        if ent is not None:
            luma = ent["size"]
            ck.ok(luma == w * h * n, "volume luma.raw", offloaded_detail(ent, oj) + f" ; = {w}×{h}×{n} : "
                  f"{'conforme' if luma == w * h * n else 'NON conforme'}", "ÉCHEC")
            facts["brut"] = "déchargé, vérifié (offload.json)"
        else:
            luma = w * h * n
            ck.add("ÉCHEC" if not sim else "ALERTE", "volume luma.raw",
                   "luma.raw absent" + (" (supprimé après analyse par --drop-raw)" if sim else
                                        f" sans déchargement vérifié ({oj})"))
            facts["brut"] = "absent"
    vol = luma
    if meta.get("chroma"):
        cp = os.path.join(cap, "chroma.raw")
        want = (w // 2) * (h // 2) * 2 * n
        if os.path.exists(cp):
            csz = os.path.getsize(cp)
            ck.ok(csz == want, "volume chroma.raw", f"{csz} octets", "ÉCHEC")
        else:
            ent, oj = offload_entry(run, rel_cap + "chroma.raw")
            csz = ent["size"] if ent is not None else -1
            ck.ok(csz == want, "volume chroma.raw",
                  offloaded_detail(ent, oj) if ent is not None else f"chroma.raw absent ({oj})", "ÉCHEC")
        vol += max(0, csz)
    facts["volume_gib"] = round(vol / 2 ** 30, 3)
    facts["volume_prevu_gib"] = rj.get("gib_planned")
    if meta.get("settings_confirmed") is False:
        ck.add("ÉCHEC", "réglages confirmés", "settings_confirmed = false dans meta.json")

    frames = []
    with open(os.path.join(cap, "frames.jsonl"), encoding="utf-8") as fh:
        for line in fh:
            if line.strip():
                frames.append(json.loads(line))
    dropped = sum(f.get("dropped_before") or 0 for f in frames)
    frac = dropped / max(1, n + dropped)
    ck.ok(frac <= 0.01, "images perdues", f"{dropped} ({100 * frac:.2f} %) d'après dropped_before",
          "ÉCHEC" if frac > 0.05 else "ALERTE")
    ts = [f["sensor_timestamp_ns"] for f in frames if f.get("sensor_timestamp_ns") is not None]
    if len(ts) > 2:
        span = (ts[-1] - ts[0]) / 1e9
        rate = (len(ts) - 1 + dropped) / span if span > 0 else float("nan")
        target = rj.get("rate_hz")
        facts["sensor_fps"] = round(rate, 3)
        if target:
            ck.ok(abs(rate / float(target) - 1) <= 0.01, "cadence capteur",
                  f"{rate:.3f} i/s (visée {float(target):.3f})")
    exps = [f["exposure_ns"] for f in frames if f.get("exposure_ns")]
    if exps:
        med = statistics.median(exps)
        facts["exposure_ns_median"] = med
        req = meta.get("exposure_ns_requested")
        if req:
            ck.ok(abs(med / req - 1) <= 0.02, "pose effective", f"médiane {med / 1e6:.3f} ms (demandée {req / 1e6:.3f} ms)", "ÉCHEC")
    isos = [f["iso"] for f in frames if f.get("iso")]
    if isos:
        facts["iso_median"] = statistics.median(isos)
        facts["iso_requested"] = meta.get("iso_requested")
    skews = [f["rolling_shutter_skew_ns"] for f in frames if f.get("rolling_shutter_skew_ns")]
    if skews:
        facts["rolling_shutter_skew_ms_median"] = round(statistics.median(skews) / 1e6, 3)
    foc = [f["focus_distance"] for f in frames if f.get("focus_distance") is not None]
    if foc:
        facts["focus_distance_median_dpt"] = round(statistics.median(foc), 3)
        facts["focus_distance_range_dpt"] = [min(foc), max(foc)]
        ck.ok(max(foc) - min(foc) <= 0.05, "mise au point stable",
              f"{min(foc):.3f} à {max(foc):.3f} dioptries")
    facts["focus_mode"] = meta.get("focus_mode")

    stats_p = os.path.join(cap, "stats.json")
    if os.path.exists(stats_p):
        st = load_json(stats_p)
        ck.ok(st.get("ok", True) is not False, "bilan de l'application", f"ok={st.get('ok')} error={st.get('error')}", "ÉCHEC")
        if st.get("settings_confirmed") is False:
            ck.add("ÉCHEC", "verrouillage", "settings_confirmed = false (stats.json)")
        fr = st.get("frames") or {}
        if fr:
            facts["pool_drops"] = fr.get("pool_drops")
            facts["dropped_total"] = fr.get("dropped_total")
        facts["thermal_end"] = (st.get("thermal_end") or {}).get("thermal_status_name")
        facts["finish_reason"] = st.get("finish_reason")
    elif not sim:
        ck.add("ALERTE", "bilan de l'application", "stats.json absent")
    pull_p = os.path.join(cap, "pull.json")
    if os.path.exists(pull_p):
        pj = load_json(pull_p)
        ck.ok(pj.get("verified_sizes") is True, "rapatriement", f"{pj.get('bytes')} octets en {pj.get('seconds')} s "
              f"({pj.get('mib_s')} Mio/s, {pj.get('method')}) ; SHA-256 "
              f"{'vérifié' if pj.get('verified_sha256') is True else 'non comparé'}", "ÉCHEC")
        facts["pull_mib_s"] = pj.get("mib_s")
    elif not sim:
        ck.add("ALERTE", "rapatriement", "pull.json absent")
    check_screen(run, rj, ck, facts)
    check_emitter(run, rj, ck, facts)
    if rj.get("profile") in ("ff1", "ff1h"):
        # Rafale FF1 (lab-run.sh --ff1) ou prise FF1-H (séance G) : `vqlab analyze` ne lit pas la trame
        # du produit ; le décodage est `vorqalux fast-decode` (facultatif, après la séance).
        if rj.get("profile") == "ff1h":
            check_ff1h(run, rj, ck, facts, cap)
        check_ff1(run, rj, ck, facts, frames)
        return finish(run, ck, facts, [], quiet)

    # ---------------------------------------------------------------- analyse
    rep_p = os.path.join(ana, "report.json")
    if not os.path.exists(rep_p):
        ck.add("ALERTE" if rj.get("analyze") is False else "ÉCHEC", "analyse", "report.json absent")
        return finish(run, ck, facts, [], quiet)
    rep = load_json(rep_p)
    fa, fl, fi = rep["frames_analyzed"], rep["frames_locked"], rep["frames_identified"]
    ck.ok(fl >= 0.95 * fa, "verrouillage géométrique", f"{fl}/{fa} images ({100 * fl / max(1, fa):.1f} %)",
          "ÉCHEC" if fl < 0.8 * fa else "ALERTE")
    ck.ok(fi >= 0.90 * fa, "identification", f"{fi}/{fa} images identifiées",
          "ÉCHEC" if fi < 0.5 * fa else "ALERTE")
    for wmsg in rep.get("warnings") or []:
        ck.add("ALERTE", "avertissement de l'analyse", str(wmsg))
    frows = read_csv(os.path.join(ana, "frames.csv"))
    # Géométrie : images VERROUILLÉES seulement (une image non verrouillée porte rms_px = 0 et
    # scale = 0 : séance 1, A-reglage, 37 images sur 62 donnaient une médiane de 0,00 px).
    if frows and "locked" in frows[0]:
        geo = [r for r in frows if str(r.get("locked")).strip().lower() in ("1", "true")]
    else:
        geo = frows
    scales = [fnum(r["scale"]) for r in geo if fnum(r.get("scale"))]
    if scales:
        facts["sensor_px_per_screen_px"] = round(statistics.median(scales), 4)
    rms = [fnum(r["rms_px"]) for r in geo if fnum(r.get("rms_px")) is not None]
    if rms:
        med = statistics.median(rms)
        facts["homography_rms_px_median"] = round(med, 3)
        ck.ok(med <= 2.0, "résidu d'homographie", f"médiane {med:.2f} px capteur sur {len(rms)} images verrouillées")
    elif frows:
        ck.add("ALERTE", "résidu d'homographie", "aucune image verrouillée : résidu non mesurable")

    # Rampes : écrêtage du blanc, noir, dynamique (Y caméra des plages 0 et 255 sur toutes les rampes).
    whites, blacks = [], []
    for r in read_csv(os.path.join(ana, "ramp.csv")):
        rgb = (r.get("r"), r.get("g"), r.get("b"))
        y = fnum(r.get("mean_y"))
        if y is None:
            continue
        if rgb == ("255", "255", "255"):
            whites.append(y)
        elif rgb == ("0", "0", "0"):
            blacks.append(y)
    if whites and blacks:
        wy, by = max(whites), min(blacks)
        facts["ramp_white_y"] = round(wy, 1)
        facts["ramp_black_y"] = round(by, 1)
        ck.ok(wy < 250, "blanc non écrêté", f"Y(255) = {wy:.1f} (exigé < 250 ; sinon baisser l'ISO)",
              "ALERTE")
        ck.ok(wy - by >= 80, "dynamique noir → blanc", f"{wy - by:.1f} codes caméra (exigé ≥ 80)")

    conds = read_csv(os.path.join(ana, "conditions.csv"))
    camp_conds = rj.get("conditions") or []
    seen = {c["label"] for c in conds if (fnum(c.get("states_displayed")) or 0) > 0}
    missing = [c for c in camp_conds if c not in seen]
    if rj.get("partial_tour"):
        missing = []  # réglage, images imposées ou sous-plage : tour incomplet par construction
    ck.ok(not missing, "tour complet", "toutes les conditions vues" if not missing else
          "conditions absentes : " + ", ".join(missing), "ÉCHEC")
    susp = [c["label"] for c in conds if c.get("duration_suspect") in ("1", "true", "True")]
    if susp:
        ck.add("ALERTE", "durée observée ≠ nominale", ", ".join(susp))
    rate = fnum(facts.get("sensor_fps")) or fnum(rj.get("rate_hz"))
    low = []
    for c in conds:
        e = fnum(c.get("states_per_s"))
        fsc = fnum(c.get("fraction_states_clean"))
        if c.get("modulation") in ("temporal_step",) or e is None or fsc is None or rate is None:
            continue
        if not rj.get("partial_tour") and e <= rate / 2 + 1e-6 and fsc < 0.95:
            low.append(f"{c['label']} {fsc:.3f}")
    if low:
        ck.add("ALERTE", "états captés proprement (cadence sûre)", "< 0,95 : " + ", ".join(low))
    table = []
    for c in conds:
        table.append({
            "label": c["label"], "modulation": c["modulation"], "cell_px": c["cell_px"],
            "states_per_s": c["states_per_s"], "fraction_states_clean": c["fraction_states_clean"],
            "clean_row_fraction": c["clean_row_fraction"], "ser": c["ser"], "ber": c["ber"],
            "mi_bits": c["mi_bits"], "discernible_levels": c["discernible_levels"],
            "brut_affiche_kio_s": kio(c["brut_affiche_bit_s"], bits=True),
            "brut_recu_correct_kio_s": kio(c["brut_recu_correct_bit_s"], bits=True),
            "information_kio_s": kio(c["information_bit_s"], bits=True),
            "corrige_kio_s": kio(c["corrige_octet_s"]),
            "utile_final_kio_s": kio(c["utile_final_octet_s"]),
            "blocs_uniques": c["blocks_unique_verified"],
        })
    return finish(run, ck, facts, table, quiet)


def finish(run, ck, facts, table, quiet):
    verdict = "ÉCHEC" if ck.failed else ("ALERTE" if any(i["verdict"] == "ALERTE" for i in ck.items) else "OK")
    out = {"verdict": verdict, "facts": facts, "criteria": ck.items, "conditions": table}
    with open(os.path.join(run, "check.json"), "w", encoding="utf-8", newline="\n") as fh:
        json.dump(out, fh, ensure_ascii=False, indent=1)
        fh.write("\n")
    lines = [f"== {facts.get('step')} : {verdict} ({facts.get('nature')}) =="]
    for k, v in facts.items():
        if k not in ("step", "nature"):
            lines.append(f"  {k} = {v}")
    for i in ck.items:
        lines.append(f"  [{i['verdict']}] {i['critere']} : {i['detail']}")
    if table:
        lines.append("  condition | états/s | captés | rangées | SER | I bit | N disc. | brut_aff | brut_ok | info | corrigé | utile (Kio/s)")
        for t in table:
            lines.append("  {label} | {states_per_s} | {fraction_states_clean} | {clean_row_fraction} | {ser} | "
                         "{mi_bits} | {discernible_levels} | {brut_affiche_kio_s} | {brut_recu_correct_kio_s} | {information_kio_s} | "
                         "{corrige_kio_s} | {utile_final_kio_s}".format(**t))
    text = "\n".join(lines) + "\n"
    with open(os.path.join(run, "check.txt"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write(text)
    if not quiet:
        sys.stdout.write(text)
    return 1 if ck.failed else 0


if __name__ == "__main__":
    sys.exit(main())
