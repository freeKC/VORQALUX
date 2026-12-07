"""Relevé de l'appareil et des réglages de capture de chaque prise de la séance G (MESURE : métadonnées
écrites par l'application de capture). Lit <séance>/<prise>/capture/<set>/meta.json et stats.json (champs
choisis seulement, jamais le numéro de série) et la TAILLE de luma.raw (sans le lire).
Usage : python -I -B -X utf8 appareil.py <séance> <sortie.json>"""
import glob, hashlib, json, os, re, sys

S, OUT = sys.argv[1].rstrip("/"), sys.argv[2]
SER = re.search(r"R[A-Z0-9]{10}", open(S + "/session.env", encoding="utf-8").read()).group(0)
PRISES = ["GC-E4", "GC-E1", "GC-E3", "GC-E5p", "GC-E5", "GC-E2", "GA-E1", "GA-E3"]
out = {"nature": "MESURE (métadonnées de l'application de capture) ; octets_par_pixel = CALCUL (taille de luma.raw / (largeur × hauteur × images))",
       "source": "<séance>/<prise>/capture/<set>/meta.json et stats.json (champs choisis, sans numéro de série) ; taille de luma.raw",
       "prises": {}}
for pr in PRISES:
    (d,) = glob.glob(f"{S}/{pr}/capture/*/")
    d = d.replace("\\", "/").rstrip("/")
    mb, sb = open(d + "/meta.json", "rb").read(), open(d + "/stats.json", "rb").read()
    m, s = json.loads(mb), json.loads(sb)
    w, h, n = m["width"], m["height"], m["frame_count"]
    taille = os.path.getsize(d + "/luma.raw")
    out["prises"][pr] = {
        "set": os.path.basename(d),
        "meta_sha256": hashlib.sha256(mb).hexdigest(), "stats_sha256": hashlib.sha256(sb).hexdigest(),
        "appareil": m["device"], "fabricant": s["device"]["manufacturer"], "modele": s["device"]["model"],
        "android": s["device"]["release"], "api": s["device"]["sdk"],
        "application": f'{s["app"]["package"]} {s["app"]["version"]}',
        "camera_id": m["camera_id"], "largeur": w, "hauteur": h, "chroma": m["chroma"], "images": n,
        "fps_cible": m["fps_target"], "ae_range": s["resolved"]["ae_range"], "pose_ns": s["applied"]["exposure_ns"],
        "iso": s["applied"]["iso"], "mise_au_point": m["focus_mode"], "ois": s["spec"]["ois"], "vstab": s["spec"]["vstab"],
        "luma_raw_octets": taille, "octets_par_pixel": taille / (w * h * n),
    }
t = json.dumps(out, ensure_ascii=False, indent=1)
assert SER not in t and not re.search(r"(?<![A-Za-z0-9])R[A-Z0-9]{10}(?![A-Za-z0-9])", t)
open(OUT, "w", encoding="utf-8", newline="\n").write(t + "\n")
print(t)
