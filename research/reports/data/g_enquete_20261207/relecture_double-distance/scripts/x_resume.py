#!/usr/bin/env python3
"""Résumé d'un décodage de relecture : rangées propres moyennes, bruit relatif médian des règles,
pertes c8:0 et statut. Usage : x_resume.py <dossier c/<étiquette>> ..."""
import csv, sys, os, statistics as st, glob
for d in sys.argv[1:]:
    R = list(csv.DictReader(open(os.path.join(d, 'diag_images.csv'))))
    pr = st.mean(float(r['propres']) / float(r['rangees']) for r in R if float(r['rangees']) > 0)
    bg = st.median(float(r['bruit_g']) for r in R); bd = st.median(float(r['bruit_d']) for r in R)
    t = glob.glob(os.path.join(d, 'dec', 'rapport', 'types.csv'))
    c8 = ''
    if t:
        for r in csv.DictReader(open(t[0])):
            if r['type'] == 'c8:0':
                c8 = f"c8:0 {int(r['blocs_affiches']) - int(r['blocs_decodes'])} / {r['blocs_affiches']} perdus ({float(r['pertes_pct']):.2f} %)"
    s = glob.glob(os.path.join(d, 'dec', 'rapport', 'summary.txt'))
    head = open(s[0], encoding='utf-8').readline().strip() if s else ''
    print(f"{os.path.basename(d)} : images {len(R)} ; rangées propres {pr:.3f} ; bruit g/d {bg:.4f} / {bd:.4f} ; {c8} ; {head}")
