#!/usr/bin/env python3
"""Essai d'interface sur ÉMULATEUR de l'écran de fin d'un texte ou d'un lien reçu (ADR 0019,
critère 4, en partie) : rien n'est copié, partagé ni ouvert sans toucher, et chaque bouton fait
exactement un geste.

Passe par l'aperçu de DÉBOGAGE `DeliveredPreviewActivity` (APK de débogage installé ; absent de
l'APK de publication), qui affiche le vrai `DeliveredBody` avec les vrais effets du système,
chaque appel journalisé (`VQGESTE copy|share|open`). Pour chaque bouton : ouverture de l'écran,
attente sans toucher (aucune ligne `VQGESTE` admise), toucher du bouton trouvé par
`uiautomator dump`, puis exactement une ligne `VQGESTE` du bon geste. Pour « Ouvrir le lien », le
journal du système doit montrer `ACTION_VIEW` avec la catégorie `BROWSABLE`.

Ce n'est pas l'écran de fin de la réception réelle (`DonePage`) : la branche de l'écran qui
choisit texte ou lien reste gardée par les essais JVM (`DeliveredContentTest`).

Usage : python -I apps/android/tools/test_delivered_preview.py   (émulateur démarré, `adb -e`
seulement ; aucun appareil USB n'est touché). Code de sortie 0 si tout passe.
"""

import base64
import os
import re
import subprocess
import sys
import time
from pathlib import Path

COMP = "com.vorqalux.app.debug/com.vorqalux.receiver.preview.DeliveredPreviewActivity"


def adb_path():
    sdk = os.environ.get("ANDROID_HOME") or str(Path(os.environ.get("LOCALAPPDATA", "")) / "Android" / "Sdk")
    exe = "adb.exe" if os.name == "nt" else "adb"
    return str(Path(sdk) / "platform-tools" / exe)


ADB = adb_path()


def adb(*args, check=True):
    r = subprocess.run([ADB, "-e", *args], capture_output=True)
    if check and r.returncode != 0:
        raise SystemExit(f"adb -e {' '.join(args)} : code {r.returncode} {r.stderr.decode(errors='replace')}")
    return r.stdout.decode("utf-8", errors="replace")


def gestures():
    out = adb("logcat", "-d", "-s", "VQ-Preview")
    return [l.split("VQGESTE ", 1)[1].split()[0] for l in out.splitlines() if "VQGESTE " in l]


def open_screen(name, content):
    adb("logcat", "-c")
    b64 = base64.b64encode(content.encode("utf-8")).decode()
    adb("shell", "am", "start", "-S", "-W", "-n", COMP, "--es", "vq_nom", name, "--es", "vq_base64", b64)
    time.sleep(3)


def button_center(label):
    adb("shell", "uiautomator", "dump", "/sdcard/vq_ui.xml")
    xml = adb("shell", "cat", "/sdcard/vq_ui.xml")
    for m in re.finditer(r'<node [^>]*?text="([^"]*)"[^>]*?bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', xml):
        if m.group(1) == label:
            x1, y1, x2, y2 = map(int, m.groups()[1:])
            return (x1 + x2) // 2, (y1 + y2) // 2
    raise SystemExit(f"bouton « {label} » introuvable à l'écran")


def main():
    devices = subprocess.run([ADB, "devices"], capture_output=True, text=True).stdout
    if "emulator-" not in devices:
        print("aucun émulateur : essai NOT RUN")
        return 2
    cases = [
        ("Copier", "partage.txt", "Bonjour,\nà demain.", "copy", None),
        ("Partager", "partage.txt", "Bonjour,\nà demain.", "share", None),
        ("Copier l'adresse", "lien.txt", "https://example.com/page?q=1#haut", "copy", None),
        ("Ouvrir le lien", "lien.txt", "https://example.com/page?q=1#haut", "open", "BROWSABLE"),
    ]
    failures = 0
    for label, name, content, expected, category in cases:
        open_screen(name, content)
        time.sleep(2)
        before = gestures()
        x, y = button_center(label)
        adb("shell", "input", "tap", str(x), str(y))
        time.sleep(3)
        after = gestures()
        ok = before == [] and after == [expected]
        detail = f"avant {before}, après {after}"
        if category:
            log = adb("logcat", "-d")
            starts = [l for l in log.splitlines() if "START u0" in l and "android.intent.action.VIEW" in l]
            ok = ok and len(starts) >= 1 and all("android.intent.category.BROWSABLE" in l for l in starts)
            detail += f", intentions VIEW {len(starts)} (toutes BROWSABLE : {all('BROWSABLE' in l for l in starts)})"
            adb("shell", "am", "force-stop", "com.android.chrome", check=False)
        if expected == "share":
            adb("shell", "input", "keyevent", "KEYCODE_BACK", check=False)
        print(("OK    " if ok else "ÉCHEC ") + f"{label} : {detail}", flush=True)
        failures += 0 if ok else 1
    adb("shell", "am", "force-stop", "com.vorqalux.app.debug", check=False)
    print("BILAN : tous les cas passent" if failures == 0 else f"BILAN : {failures} échec(s)")
    return 0 if failures == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
