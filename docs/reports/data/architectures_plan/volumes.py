"""ADR 0013 et plan, correction après relecture (tour 1) : volumes, groupes de rapatriement sous le
garde-fou de lab/tools/lab-run.sh (--max-unpulled-gib, 8 Gio par défaut), durées de rapatriement,
règle de taille du fichier de G, probabilités de conditionnement (directive B), arithmétique du
repère R* et de l'échelle de la caméra 2. CALCUL seulement ; aucune mesure.

Conventions (celles de lab/tools/seance1/gen_campaigns.py et de lab-run.sh l. 1143) :
  frames = ⌈secondes × cadence⌉ + 2 ; octets = largeur × hauteur × frames (× 1,5 avec chrominance) ;
  campagnes du labo : secondes = tour + 1,0 (A-m1 : tour 11,40 s → 12,4 s → 374 images, contrôlé).
  Garde-fou : refus (code 27) si octets non rapatriés sur le téléphone + octets prévus > N × 2^30.
  Rapatriement : 11 à 22 Mio/s (MESURE, MULTIRECEPTEURS_preuves.md § 7).

Usage : python -I -X utf8 volumes.py
"""
import math

GIB = 2 ** 30
GUARD = 8.0
PULL = (22.0, 11.0)  # Mio/s, du plus rapide au plus lent


def nbytes(w, h, fps, sec, chroma=False):
    fr = math.ceil(sec * fps - 1e-9) + 2
    return w * h * fr * (1.5 if chroma else 1.0), fr


def gib(b):
    return b / GIB


def pull_min(g):
    return tuple(g * 1024 / r / 60 for r in PULL)


R = {"R1": (3840, 2160, 30), "R2": (2560, 1440, 30), "R3": (1920, 1080, 30),
     "R4": (1920, 1080, 60), "R5": (1280, 720, 60)}


def show_groups(title, groups):
    print(f"## {title}")
    tot = 0.0
    ok = True
    for name, steps in groups:
        g = sum(v for _, v in steps)
        tot += g
        flag = "OK" if g <= GUARD else "REFUSÉ (code 27)"
        ok &= g <= GUARD
        print(f"- {name} : " + " + ".join(f"{s} {v:.2f}" for s, v in steps)
              + f" = {g:.2f} Gio ({g * GIB / 1e9:.2f} Go) ; garde-fou {GUARD:g} Gio : {flag} ; "
              f"marge {GUARD - g:.2f} Gio")
    a, b = pull_min(tot)
    print(f"  total {tot:.2f} Gio ({tot * GIB / 1e9:.2f} Go) ; rapatriement {a:.0f} à {b:.0f} min ; "
          f"tous les groupes sous le garde-fou : {ok}")
    print()
    return tot


def main():
    b, fr = nbytes(3840, 2160, 30, 12.4)
    print(f"Contrôle : A-m1 (12,4 s, 30 i/s, 4K) -> {fr} images, {gib(b):.2f} Gio (plan : 374, 2,89)")
    b, fr = nbytes(3840, 2160, 30, 31.0)
    print(f"Contrôle : F-r1 (31 s) -> {fr} images, {gib(b):.2f} Gio (plan : 932, 7,20)")
    for name, (w, h, fps) in (("F-z3b (1080p60)", R["R4"]), ("F-z6b (720p60)", R["R5"]),
                              ("F-t3 (1080p30)", R["R3"]), ("F-r6 (4K30)", R["R1"])):
        b, fr = nbytes(w, h, fps, 31.0)
        print(f"Ligne {name}, 31 s -> {fr} images, {gib(b):.2f} Gio")
    print()

    old = [("groupe 1 (plan initial)", [("A-m1", 2.89), ("A-m5", 1.28), ("A-m3", 0.72), ("A-m6", 0.32), ("A-d1", 2.98)]),
           ("groupe 2 (plan initial)", [("F-r1", 7.20), ("A-d5", 1.33), ("A-d3", 0.75)]),
           ("groupe 3 (plan initial)", [("F-m5", 3.20), ("F-z5", 3.20), ("F-m3", 1.80), ("A-d6", 0.33)]),
           ("groupe 4 (plan initial)", [("F-z3", 1.80), ("F-t3", 1.80), ("F-z3b", 3.60), ("F-z6", 0.80)]),
           ("groupe 5 (plan initial)", [("F-z6b", 1.60), ("A-a2", 0.97)])]
    show_groups("C0, groupes du plan initial (constat du relecteur)", old)
    new = [("G1", [("A-m1", 2.89), ("A-m5", 1.28), ("A-m3", 0.72), ("A-m6", 0.32), ("A-d3", 0.75), ("A-d6", 0.33)]),
           ("G2", [("A-d1", 2.98), ("A-d5", 1.33), ("F-m3", 1.80), ("F-z6", 0.80)]),
           ("G3", [("F-r1-c0", 7.20)]),
           ("G4", [("F-r6", 7.20)]),
           ("G5", [("F-t3", 1.80), ("F-z3", 1.80), ("F-z3b", 3.60)]),
           ("G6", [("F-m5", 3.20), ("F-z5", 3.20)]),
           ("G7", [("F-z6b", 1.60), ("A-a2", 0.97)])]
    tot = show_groups("C0 corrigée (avec F-r6, 4K FF1 à tenue 6)", new)
    print(f"Plan C0 existant 21,40 ; + F-r1-c0 28,60 ; + F-t3, F-z3b, F-z6b, A-a2 36,57 ; + F-r6 {tot:.2f} Gio")
    print()

    for title, tour in (("S1 (archi_v1, tour 15 s)", 15.0), ("S2 (environ 8 conditions, tour 8 s)", 8.0)):
        vols = {}
        for k in ("R1", "R2", "R3", "R4", "R5"):
            w, h, fps = R[k]
            b, fr = nbytes(w, h, fps, tour + 1.0)
            vols[k] = gib(b)
        s = sum(vols.values())
        bare = sum(R[k][0] * R[k][1] * R[k][2] * tour for k in vols) / 1e9
        print(f"## {title} : par pose " + " ; ".join(f"{k} {v:.2f}" for k, v in vols.items())
              + f" = {s:.2f} Gio ({s * GIB / 1e9:.2f} Go) ; sans la seconde de marge : {bare:.2f} Go")
        g1 = vols["R1"] + vols["R2"] + vols["R3"]
        g2 = vols["R4"] + vols["R5"]
        print(f"  pose d'un seul tenant : {'REFUSÉ (code 27)' if s > GUARD else 'OK'} ; groupes R1+R2+R3 "
              f"{g1:.2f} Gio, R4+R5 {g2:.2f} Gio ; rapatriement par pose {pull_min(s)[0]:.0f} à "
              f"{pull_min(s)[1]:.0f} min")
        for npose in (4, 8, 12):
            print(f"  {npose} poses : {npose * s:.1f} Gio ({npose * s * GIB / 1e9:.1f} Go)")
        print()
    r1_9 = gib(nbytes(*R["R1"], 9.0)[0])
    r3_9 = gib(nbytes(*R["R3"], 9.0)[0])
    print(f"S2 robustesse : défocalisation +0,5 et +1,0 en R1 et R3 : 2 x ({r1_9:.2f} + {r3_9:.2f}) = "
          f"{2 * (r1_9 + r3_9):.2f} Gio ; main R1 + R3 (8 s + 1) : {r1_9 + r3_9:.2f} Gio ; "
          f"pose lointaine R1 : {r1_9:.2f} Gio")
    print()

    c1, _ = nbytes(3840, 2160, 30, 10.0, chroma=True)
    print(f"C1 : une rafale 4K 10 s avec chrominance {gib(c1):.2f} Gio ; trois {3 * gib(c1):.2f} Gio ; "
          f"deux {2 * gib(c1):.2f} Gio")
    t5, _ = nbytes(3840, 2160, 30, 30.0)
    t4, _ = nbytes(3840, 2160, 30, 20.0)
    m12, _ = nbytes(3840, 2160, 30, 20.0)
    m12b, _ = nbytes(1280, 720, 60, 20.0)
    print(f"ST : T5 30 s {gib(t5):.2f} Gio ; T4a, T4b, T4c 20 s chacune {gib(t4):.2f} Gio (deux : "
          f"{2 * gib(t4):.2f}) ; M12 R1 20 s {gib(m12):.2f} Gio ; M12 R5 20 s {gib(m12b):.2f} Gio")
    print()
    print("## Séance G")
    for sec in (25, 29):
        b, _ = nbytes(3840, 2160, 30, sec)
        print(f"R1 {sec} s : {gib(b):.2f} Gio ({b / 1e9:.2f} Go)")
    for sec in (100, 110, 120):
        b, _ = nbytes(1920, 1080, 30, sec)
        print(f"R3 {sec} s : {gib(b):.2f} Gio ({b / 1e9:.2f} Go)")
    b10, _ = nbytes(3840, 2160, 30, 10)
    b5, _ = nbytes(1280, 720, 60, 60)
    print(f"R1 10 s : {gib(b10):.2f} Gio ({b10 / 1e9:.2f} Go) ; R5 60 s : {gib(b5):.2f} Gio ({b5 / 1e9:.2f} Go) ; "
          f"ensemble {gib(b10 + b5):.2f} Gio")
    r1max = gib(nbytes(3840, 2160, 30, 29)[0])
    r3max = gib(nbytes(1920, 1080, 30, 120)[0])
    sess = r1max + r3max + gib(b10 + b5)
    print(f"Session au plus : {sess:.2f} Gio ({sess * GIB / 1e9:.1f} Go) ; deux sessions {2 * sess:.1f} Gio "
          f"({2 * sess * GIB / 1e9:.1f} Go) ; rapatriement par session {pull_min(sess)[0]:.0f} à "
          f"{pull_min(sess)[1]:.0f} min")
    print(f"G-R, capture R3 supplémentaire de 120 s : {r3max:.2f} Gio, rapatriement {pull_min(r3max)[0]:.1f} à "
          f"{pull_min(r3max)[1]:.1f} min")
    print()
    print("## Règle de taille du fichier de G")
    for F in (16, 24, 32):
        print(f"F = {F} Mio : ancienne règle 2F/D <= 100 s => D(R3) >= {2 * F * 1024 / 100:.1f} Kio/s ; "
              f"t95 <= 110 s => D(R3) >~ {F * 1024 / 110:.1f} Kio/s (indicatif, débit constant) ; "
              f"G-R en 3 captures (330 s) => >~ {F * 1024 / 330:.1f} Kio/s")
    for d in (100.0, 120.0):
        print(f"D(R3) = {d:.0f} Kio/s : 16 Mio en {16 * 1024 / d:.0f} s (débit constant) => "
              f"{math.ceil(16 * 1024 / d / 110)} capture(s) de <= 120 s")
    print(f"Fort, 16 Mio à 1 601,3 Kio/s : {16 * 1024 / 1601.3:.1f} s")
    print()

    p_r4 = (8 / 16) ** 4 * (8 / 16)
    p_r8 = p_r4 ** 4 * 0.5
    n4 = (1400 // 4) * (800 // 4)
    n8 = (1400 // 8) * (800 // 8)
    print("## Conditionnement a posteriori dans un champ i.i.d. (1 400 x 800 cellules, 200 états)")
    print(f"R4 (profondeur 2, 4 x 4) : P = (1/2)^4 x 1/2 = {p_r4:.5f} ; blocs 4 x 4 par état {n4} ; "
          f"attendus sur 200 états {p_r4 * n4 * 200:.0f}")
    print(f"R8 (profondeur 3, 8 x 8) : P = P(R4)^4 x 1/2 = {p_r8:.3e} ; blocs 8 x 8 par état {n8} ; "
          f"attendus sur 200 états {p_r8 * n8 * 200:.2f} : conditionnement strict impossible")
    p4c = sum(math.comb(16, w) for w in (2, 6, 10, 14)) / 2 ** 16
    print(f"H4 à 4 classes {{2, 6, 10, 14}} : P = {p4c:.4f} ; attendus sur 200 états {p4c * n4 * 200:.0f}")
    print(f"  mots par classe : C(16,2) = {math.comb(16, 2)}, C(16,6) = {math.comb(16, 6)}")
    print()
    unit = 1_102_500 * 20 / 8 / 1024
    print(f"Repère : 1 bit par cellule à 20 états/s = {unit:.2f} Kio/s ; R* = 0,863 x 0,97 x {unit:.2f} / 1,10 "
          f"= {0.863 * 0.97 * unit / 1.10:.1f} x GMI")
    print(f"Échelle caméra physique 2 / caméra principale : 3,70e-4 / 6,36e-4 = {3.70e-4 / 6.36e-4:.3f}")


if __name__ == "__main__":
    main()
