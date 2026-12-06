"""Jeu PRÉLIMINAIRE à partir du rapatriement interrompu de A-d1 (téléphone débranché à 91 %).

Les images complètes déjà rapatriées sont gardées telles quelles ; meta.json (non rapatrié) est
reconstitué à partir de status_end.json et de frames.jsonl. À REMPLACER par le jeu complet dès que
le téléphone est rebranché (le jeu y est conservé)."""
import json, os, sys

sd = sys.argv[1]
src = os.path.join(sd, "A-d1", "capture", "s1_A-d1_091552")
dst = os.path.join(sd, "A-d1-partiel", "capture", "s1_A-d1_091552_partiel")
os.makedirs(dst, exist_ok=True)
w, h = 3840, 2160
size = os.path.getsize(os.path.join(src, "luma.raw"))
n = size // (w * h)
lines = open(os.path.join(src, "frames.jsonl"), encoding="utf-8").read().splitlines()
assert len(lines) >= n
for i, l in enumerate(lines[:n]):
    f = json.loads(l)
    assert f["index"] == i and f["luma_offset"] == i * w * h, (i, f)
with open(os.path.join(dst, "frames.jsonl"), "w", encoding="utf-8", newline="\n") as o:
    o.write("\n".join(lines[:n]) + "\n")
with open(os.path.join(src, "luma.raw"), "rb") as a, open(os.path.join(dst, "luma.raw"), "wb") as b:
    left = n * w * h
    while left:
        buf = a.read(min(left, 64 << 20))
        assert buf
        b.write(buf)
        left -= len(buf)
meta = {
    "format": "vqlab-capture-1", "device": "samsung SM-S926B (Android 17, API 37)", "camera_id": "0",
    "width": w, "height": h, "chroma": False, "fps_target": 30, "exposure_ns_requested": 8000000,
    "iso_requested": 77, "focus_mode": "manual",
    "notes": "step=A-d1,campaign=modulations_ecranA,session=seance1-20261203 | PRÉLIMINAIRE : rapatriement interrompu, %d images sur 386, meta.json reconstitué" % n,
    "frame_count": n, "settings_confirmed": True,
}
json.dump(meta, open(os.path.join(dst, "meta.json"), "w", encoding="utf-8", newline="\n"), ensure_ascii=False)
print(n, "images,", n * w * h, "octets ->", dst)
