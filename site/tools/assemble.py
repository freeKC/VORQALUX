"""Réunit les tranches écrites par captures.mjs (<tag>.parts.json) en une capture pleine page.

Usage : python site/tools/assemble.py <dossier de captures>   (demande Pillow)
Les tranches sont supprimées une fois la page réunie.
"""
import json
import sys
from pathlib import Path

from PIL import Image


def main() -> None:
    folder = Path(sys.argv[1])
    for meta_path in sorted(folder.glob("*.parts.json")):
        meta = json.loads(meta_path.read_text(encoding="utf-8"))
        scale = meta["scale"]
        full = Image.new("RGB", (meta["width"] * scale, meta["height"] * scale), "black")
        for part in meta["parts"]:
            img = Image.open(folder / part["file"]).convert("RGB")
            # La dernière tranche peut avoir défilé moins loin que voulu : on colle à sa vraie place.
            full.paste(img, (0, int(part["y"] * scale)))
        out = folder / meta_path.name.replace(".parts.json", ".png")
        full.save(out, compress_level=6)
        for part in meta["parts"]:
            (folder / part["file"]).unlink()
        meta_path.unlink()
        print(f"{out} ({full.width} x {full.height})")


if __name__ == "__main__":
    main()
