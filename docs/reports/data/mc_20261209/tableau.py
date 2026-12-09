#!/usr/bin/env python3
"""Réimprime les nombres de docs/reports/MC_premieres_mesures.md à partir des résumés d'essais
(essais/*.txt). Python 3.11, bibliothèque standard seule ; aucun accès réseau, aucun chemin absolu.

Usage : python -I tableau.py   (depuis n'importe quel dossier)
"""
import os
import re
import statistics

ICI = os.path.dirname(os.path.abspath(__file__))
ESSAIS = os.path.join(ICI, "essais")

RX_SOURCE = re.compile(r"^source (\d) : ([\d.]+) i/s sur ([\d.]+) s d'activité, reçues (\d+), livrées (\d+)")
RX_DECALAGE = re.compile(r"^décalage (s\d) − (s\d) \(métadonnées.*moyenne ([-+\d.]+) µs")
RX_DECALAGE_IMG = re.compile(r"^décalage (s\d) − (s\d) \(horodatages d'images\) : moyenne ([-+\d.]+) µs")
RX_DECODAGE = re.compile(r"^DÉCODAGE : (\w+) .*temps réel NON TENU : (\d+) état\(s\) perdu\(s\) \((\d+) abandonné\(s\), (\d+) jamais vu\(s\)\)")
RX_FICHIER = re.compile(r"fichier (\S+) (\d+) octets")
RX_GLOBAL = re.compile(r"octets prouvés (\d+) ; temps utile jusqu'au fichier (\S+) s .*débit utile moyen ([\d.]+) o/s")
RX_PAR_SOURCE = re.compile(r"^  (s\d) : images (\d+) soumises / (\d+) acceptées, états vus (\d+) \(exclusifs (\d+), partagés (\d+)\), blocs valides (\d+), symboles « premiers arrivés » (\d+)")
RX_PARAM = re.compile(r"^paramètres : vq_capteurs=(\S+), vq_tailles=(\S+),")
RX_REDEM = re.compile(r"^redémarrages (\S+), replis (\S+)")
RX_THERM = re.compile(r"^thermique (\S+) → (\S+)")
RX_ETAT = re.compile(r"^ok (\S+) ; état (\S+)")


def lire(nom):
    e = {"nom": nom, "sources": [], "decalages": [], "decalages_img": [], "par_source": []}
    with open(os.path.join(ESSAIS, nom), encoding="utf-8") as f:
        for ligne in f:
            ligne = ligne.rstrip("\n")
            for rx, cle in ((RX_PARAM, "param"), (RX_REDEM, "redem"), (RX_THERM, "therm"), (RX_ETAT, "etat")):
                m = rx.match(ligne)
                if m:
                    e[cle] = m.groups()
            m = RX_SOURCE.match(ligne)
            if m:
                e["sources"].append((int(m[1]), float(m[2]), float(m[3]), int(m[4]), int(m[5])))
            m = RX_DECALAGE.match(ligne)
            if m:
                e["decalages"].append((m[1], m[2], float(m[3])))
            m = RX_DECALAGE_IMG.match(ligne)
            if m:
                e["decalages_img"].append((m[1], m[2], float(m[3])))
            m = RX_DECODAGE.match(ligne)
            if m:
                e["decodage"] = (m[1], int(m[2]), int(m[3]), int(m[4]))
                mf = RX_FICHIER.search(ligne)
                e["fichier"] = (mf[1], int(mf[2])) if mf else None
            m = RX_GLOBAL.search(ligne)
            if m:
                t = None if m[2] == "None" else float(m[2])
                e["global"] = (int(m[1]), t, float(m[3]))
            m = RX_PAR_SOURCE.match(ligne)
            if m:
                e["par_source"].append((m[1],) + tuple(int(x) for x in m.groups()[1:]))
    return e


def main():
    noms = sorted(n for n in os.listdir(ESSAIS) if n.endswith(".txt"))
    print("== Capture (essais sans décodage)")
    cadences = {}
    for n in noms:
        e = lire(n)
        if "decodage" in e:
            continue
        cap, tailles = e["param"]
        fps = [s[1] for s in e["sources"]]
        print(f"{n} : capteurs {cap}, tailles {tailles}, état {e['etat'][1]}, redémarrages {e['redem'][0]}, "
              f"replis {e['redem'][1]}, i/s par source {fps}, thermique {e['therm'][0]} → {e['therm'][1]}")
        for a, b, v in e["decalages"]:
            print(f"    décalage {a} − {b} (métadonnées) {v / 1000:.1f} ms")
        for a, b, v in e["decalages_img"]:
            print(f"    décalage {a} − {b} (horodatages d'images) {v:.1f} µs")
        if e["etat"][1] == "termine":
            cadences.setdefault(tailles, []).extend(fps)
    for t, v in sorted(cadences.items()):
        print(f"  plage des cadences, essais terminés, {t} : {min(v):.2f} à {max(v):.2f} i/s ({len(v)} flux)")

    print("\n== Décodage temps réel sur l'appareil")
    for n in noms:
        e = lire(n)
        if "decodage" not in e:
            continue
        statut, perdus, aband, jamais = e["decodage"]
        prouves, t, moy = e["global"]
        cap, tailles = e["param"]
        taille = e["fichier"][1] if e["fichier"] and e["fichier"][0] != "None" else None
        ligne = (f"{n} : capteurs {cap}, {tailles}, {statut}, octets prouvés {prouves} "
                 f"({prouves / 1048576:.2f} Mio), états perdus par le temps réel {perdus} "
                 f"({aband} abandonnés, {jamais} jamais vus)")
        if t is not None and taille:
            ligne += (f", temps utile {t:.2f} s, débit utile de fichier {taille / 1024 / t:.1f} Kio/s "
                      f"(taille / temps utile), moyenne native {moy / 1024:.1f} Kio/s")
        print(ligne)
        for s in e["par_source"]:
            print(f"    {s[0]} : images {s[1]}, états vus {s[3]} (exclusifs {s[4]}, partagés {s[5]}), "
                  f"blocs valides {s[6]}, symboles premiers arrivés {s[7]}")
        if e["sources"]:
            print(f"    i/s par source {[x[1] for x in e['sources']]} sur {[x[2] for x in e['sources']]} s")


if __name__ == "__main__":
    main()
