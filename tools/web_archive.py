"""Archive ZIP déterministe du paquet Web (tools/build-web.sh --archive).

    python -I -B tools/web_archive.py DOSSIER ARCHIVE.zip

Range tous les fichiers de DOSSIER (sans sous-dossier) sous un dossier racine du nom de DOSSIER,
dans l'ordre des noms, avec une date fixe (1980-01-01 00:00:00), des droits fixes (0644), sans
commentaire ni champ supplémentaire : deux constructions des mêmes fichiers donnent la même
archive, octet pour octet, avec le même Python (même zlib). Affiche l'empreinte SHA-256.
Code de retour : 0 si l'archive est écrite, 1 sinon, 2 si les arguments sont faux.
"""

import hashlib
import os
import re
import sys
import zipfile

DATE = (1980, 1, 1, 0, 0, 0)


def main(argv):
    if len(argv) != 3:
        print(__doc__.strip().splitlines()[2].strip(), file=sys.stderr)
        return 2
    dossier, archive = os.path.abspath(argv[1]), argv[2]
    racine = os.path.basename(dossier)
    noms = sorted(os.listdir(dossier))
    for n in [racine] + noms:
        # Noms du dépôt SFTP du site : ASCII minuscule, chiffres, point, tiret.
        if not re.fullmatch(r"[a-z0-9][a-z0-9.\-]*", n):
            print(f"web_archive : nom refusé : {n!r}", file=sys.stderr)
            return 1
        if n != racine and not os.path.isfile(os.path.join(dossier, n)):
            print(f"web_archive : pas un fichier : {n}", file=sys.stderr)
            return 1
    tmp = archive + ".part"
    with zipfile.ZipFile(tmp, "w") as z:
        d = zipfile.ZipInfo(racine + "/", DATE)
        d.create_system = 3
        d.external_attr = (0o40755 << 16) | 0x10
        z.writestr(d, b"")
        for n in noms:
            with open(os.path.join(dossier, n), "rb") as f:
                octets = f.read()
            i = zipfile.ZipInfo(f"{racine}/{n}", DATE)
            i.create_system = 3
            i.external_attr = 0o100644 << 16
            i.compress_type = zipfile.ZIP_DEFLATED
            z.writestr(i, octets, compresslevel=9)
    os.replace(tmp, archive)
    with open(archive, "rb") as f:
        h = hashlib.sha256(f.read()).hexdigest()
    print(f"{os.path.basename(archive)}  {os.path.getsize(archive)} octets  sha256 {h}")
    for n in noms:
        print(f"  {racine}/{n}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
