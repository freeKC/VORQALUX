# Pièces de l'instrument par rangée (REC-G-21, 2026-12-09)

Pièces de `docs/reports/G_rangees.md` : DIAGNOSTIC postérieur aux mesures, sans effet sur le verdict
de `docs/reports/G_seance.md` ni sur le décodeur de production.

- `rustine.patch` : diff contre les sources de diagnostic de l'étude de pureté (copie de travail sur
  la machine de calcul ; rien n'est appliqué au dépôt).
- `scripts/` : scripts lancés sur la machine de calcul. Dans cette copie, les chemins par défaut
  sont remplacés par des variables à définir (`TRAVAIL`, `DONNEES`, `FICHIERS`, `CHAINE`) et, dans
  `sorties/controle_identite.txt`, le dossier de travail par `<travail>` : les empreintes de
  `sorties/sha_scripts_distants.txt` et de `sorties/variante_figee.txt` sont celles des fichiers
  d'origine sur la machine de calcul (la rustine et `r_resume.py` sont ici à l'identique).
- `sorties/` : contrôles d'identité et de passivité, décomptes (`resume/`), compléments
  (`complement/`, `correction/`, postérieurs au figeage).
- `SHA256SUMS.txt` : empreintes des pièces de ce dossier, telles que versées.
