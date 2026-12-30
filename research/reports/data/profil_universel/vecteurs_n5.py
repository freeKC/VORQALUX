# -*- coding: utf-8 -*-
"""Vecteurs de l'en-tête commun du profil universel candidat (niveau N5 : inconnus ignorables ou critiques).

Les mots (message, CRC32C, parité RS) et les trames viennent des fonctions de `candidat.py`, écrites avant le
code du moteur et contrôlées contre l'annexe A.8 de la spécification ; le moteur n'est pas exécuté. Le verdict
attendu de chaque en-tête est écrit à la main, d'après la section 16.3 de la spécification.

Usage : python -I -B -X utf8 vecteurs_n5.py ../../../../crates/vq-ff1/tests/vectors/universal_candidate.txt
"""
import contextlib
import io
import pathlib
import runpy
import sys

with contextlib.redirect_stdout(io.TextIOWrapper(io.BytesIO(), encoding="utf-8")):
    C = runpy.run_path(str(pathlib.Path(__file__).with_name("candidat.py")))
entete, bandeau, choisit, part = C["entete"], C["bandeau"], C["choisit"], C["part"]

VERSION, PROFIL = 0xF2, 0xC0  # valeurs d'essai (ADR 0014, « Attributions postérieures »)
TAG = "3cae81ac4aa00539"
GRANDE, PETITE = (3200, 2000, 20), (1280, 720, 8)
C2_3, C2_2, C4_3, C6_0, C4_0, C8_0 = 0x01, 0x02, 0x03, 0x10, 0x11, 0x12
UNIVERSELS = (C6_0, C4_0, C8_0)
lignes = []


def mot(m):
    return m.hex() + "".join(bandeau(m))


def message(trame=GRANDE, typ=C8_0, uni=None, version=VERSION, profil=PROFIL, rev=1, drap=0, compteur=0, tag=TAG):
    uni = int(typ in UNIVERSELS) if uni is None else uni
    return entete(version, profil, rev, drap, *trame, uni, typ, compteur, tag)


def lu(nom, trame=GRANDE, typ=C8_0, rev=1, drap=0, compteur=0, tag=TAG):
    m = message(trame, typ, None, rev=rev, drap=drap, compteur=compteur, tag=tag)
    lignes.append(f"lu {mot(m)} {trame[0]} {trame[1]} {trame[2]} {typ} {rev} {drap} {compteur} {tag} # {nom}")


def refus(raison, nom, **k):
    lignes.append(f"refus {raison} {mot(message(**k))} # {nom}")


# En-têtes lus : chaque type, bornes, révisions et drapeaux ignorables.
for t, n in ((C2_3, "c2:3"), (C2_2, "c2:2"), (C4_3, "c4:3"), (C6_0, "c6:0"), (C4_0, "c4:0"), (C8_0, "c8:0")):
    lu(f"type {n}", typ=t, compteur=t)
lu("c4:0 sur une trame que la règle d'émission servirait en c8:0 (UP-8)", typ=C4_0, compteur=5)
lu("petite trame", PETITE, C4_0, compteur=2)
lu("compteur maximal", compteur=0xFFFFFFFF)
lu("largeur maximale", (8192, 2000, 20), C8_0)
lu("hauteur maximale", (2000, 8192, 20), C8_0)
lu("module maximal", (8192, 4320, 64), C8_0)
lu("module minimal", (1280, 720, 6), C4_0)
lu("étiquette nulle : lue, le transport refuse les blocs (TR-2)", tag="0" * 16)
lu("révision 2, plus haute que celle du code", rev=2)
lu("révision 14", rev=14)
lu("drapeau ignorable 0 inconnu", drap=0b0001)
lu("drapeau ignorable 1 inconnu", drap=0b0010)
lu("les deux drapeaux ignorables, révision 3", rev=3, drap=0b0011)

# En-têtes refusés : l'état est ignoré.
for v, n in ((0x00, "interdite"), (0xFF, "interdite"), (0x01, "lab-frame v1"), (0x02, "lab-frame v2"),
             (0x03, "valeur proposée, non attribuée"), (0x04, "réservée"), (0xEF, "réservée"),
             (0xF0, "usage privé"), (0xF1, "FF1"), (0xF3, "candidat suivant"), (0xFE, "expérimentale")):
    refus("version", f"version {v:#04x}, {n}", version=v)
for p, n in ((0x00, "interdit"), (0x01, "valeur proposée, non attribuée"), (0x02, "réservé"), (0xBF, "réservé"),
             (0xC1, "candidat suivant"), (0xDF, "expérimental"), (0xE0, "usage privé"), (0xF0, "interdit"),
             (0xF1, "interdit"), (0xFF, "interdit")):
    refus("profil", f"profil {p:#04x}, {n}", profil=p)
refus("revision", "révision 0, interdite", rev=0)
refus("revision", "révision 15, interdite", rev=15)
refus("critique", "drapeau critique 2", drap=0b0100)
refus("critique", "drapeau critique 3", drap=0b1000)
refus("critique", "les deux drapeaux critiques", drap=0b1100)
refus("critique", "drapeau critique 2 avec un drapeau ignorable", drap=0b0101)
refus("critique", "drapeau critique 3, révision 2", rev=2, drap=0b1000)
refus("critique", "drapeau critique et type inconnu : le drapeau prime", drap=0b0100, typ=0x04)
for t, n in ((0x00, "interdit"), (0x04, "libre"), (0x0F, "libre"), (0x14, "libre"), (0x60, "expérimental"),
             (0x70, "usage privé"), (0x7F, "interdit")):
    refus("type", f"type rapide {t:#04x}, {n}", typ=t, uni=0)
refus("type", "type universel 0x13, réservé (12 px)", typ=0x13, uni=1)
refus("type", "type universel 0x7f, interdit", typ=0x7F, uni=1)
for t, n in ((C2_3, "c2:3"), (C2_2, "c2:2"), (C4_3, "c4:3")):
    refus("role", f"{n} annoncé universel", typ=t, uni=1)
for t, n in ((C6_0, "c6:0"), (C4_0, "c4:0"), (C8_0, "c8:0")):
    refus("role", f"{n} annoncé rapide", typ=t, uni=0)
refus("format", "module 1", trame=(3200, 2000, 1))
refus("format", "module 5", trame=(3200, 2000, 5))
refus("format", "trame de 1 pixel sur 1", trame=(1, 1, 6))
refus("format", "largeur sous 84 modules", trame=(1679, 2000, 20))
refus("format", "hauteur sous 30 modules", trame=(3200, 599, 20))
refus("format", "plus de 4194304 cellules", trame=(8192, 8192, 20), typ=C2_3)
refus("format", "aucun bloc de c8:0", trame=PETITE, typ=C8_0)
# Deux fautes à la fois : l'ordre des contrôles de la section 16.3 dit laquelle est annoncée.
refus("version", "version et profil faux : la version prime", version=0x03, profil=0x01)
refus("profil", "profil faux et révision interdite : le profil prime", profil=0x01, rev=0)
refus("profil", "profil faux et drapeau critique : le profil prime", profil=0x01, drap=0b0100)
refus("revision", "révision interdite et drapeau critique : la révision prime", rev=15, drap=0b1000)
refus("role", "bit 7 faux et module 5 : le bit 7 prime", trame=(3200, 2000, 5), typ=C8_0, uni=0)
bon = bytes.fromhex(mot(message()))
faux = bytearray(bon)
for i in (0, 5, 10, 15, 20):
    faux[i] ^= 0x10
lignes.append(f"refus illisible {faux.hex()} # cinq octets faux, au-delà de RS(32, 24)")
crc = bytearray.fromhex(message().hex() + "00000000")
crc += C["rs"](bytes(crc))
lignes.append(f"refus illisible {crc.hex()} # mot RS juste, CRC32C faux")

# Trames : règle du candidat, puis les deux issues de l'ADR 0023 (§ 7.4) qui changent la table.
TRAMES = C["TRAMES"] + [(2160, 3840), (1208, 680), (7680, 4320), (734, 1168), (734, 1167)]
for nom, cellules in (("candidat", C["CANDIDAT"]), ("grandes-c6", ((6, 2), (4, 2))),
                      ("moyennes-c4", ((8, 3), (6, 3), (4, 2)))):
    for L, H in TRAMES:
        r = choisit(L, H, cellules)
        lignes.append(f"trame {nom} {L} {H} " + ("hors" if r is None else f"{r[0]} {r[1]} {r[2]} {r[3]} {part(r[2])}"))

with open(sys.argv[1], "w", encoding="utf-8", newline="\n") as f:
    f.write("# Profil universel CANDIDAT (ADR 0023), identifiants d'essai 0xF2 et 0xC0 : ni gelé, ni qualifié.\n"
            "# Produit par research/reports/data/profil_universel/vecteurs_n5.py, sans exécuter le moteur.\n"
            "# lu <mot de 32 octets> L H M type révision drapeaux compteur étiquette\n"
            "# refus <raison> <mot de 32 octets>\n"
            "# trame <règle> L H (hors | module cellule blocs symboles kU)\n")
    f.write("\n".join(lignes) + "\n")
print(f"{len(lignes)} vecteurs")
