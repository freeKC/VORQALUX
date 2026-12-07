# Pièces de l'étude de pureté des règles latérales (2026-12-07)

Pièces de `docs/reports/G_etude_purete.md` : étude de DIAGNOSTIC postérieure aux mesures, sans effet
sur le verdict de `docs/reports/G_seance.md`.

- `scripts/` : scripts lancés sur la machine de calcul. Les chemins y sont remplacés par des variables
  à définir avant usage : `TRAVAIL` (`<travail>`, dossier de travail de l'enquête G), `DONNEES`
  (`<données>`, bruts des séances, lecture seule), `CHAINE` (chaîne Rust de la préparation),
  `FICHIERS` (fichiers émis). Le lanceur d'accès à la machine de calcul n'est pas archivé.
  - `p_build.sh` : construction de `ff1-labreplay` à partir des sources de diagnostic de l'enquête
    double distance (aucune ligne ajoutée).
  - `p_decode.sh`, `p_lot.sh`, `p_lot_fr4.sh` : balayage des seuils (`fast-decode --neighbor-eq`).
  - `p_ff1run.sh`, `p_etape3.sh` : rejeux `ff1-run --neighbor-eq` et contrôle non rustiné de GA-E3.
  - `p_resume.py`, `p_resume_ff1.py` : tableaux de résumé (lancés avec `python3 -I`).
- `sorties/` : tableaux et résumés rapatriés.
  - `prises.csv`, `types.csv`, `codes.csv` : une ligne par prise et seuil (et par type ou par code).
  - `etats_en_baisse.csv` : pertes et gains locaux, état par état, par rapport au seuil 0,95.
  - `iterations.txt` : itérations LDPC par code et par seuil.
  - `phase.csv` : rangées propres selon la phase de l'image et part du gain dans les images à cheval.
  - `controle.txt`, `controle_GA-E3.txt`, `controle_ff1run_GC-E1.txt`, `controle_ff1run_GC-E3.txt`,
    `construction_ff1labreplay.txt` : contrôles.
  - `ff1run_verdicts.csv`, `ff1run_types.csv` : rejeux `ff1-run`.
  - `journal_decodages.txt`, `journal_ff1run.txt` : codes de retour, durées et mémoire.
- `SHA256SUMS.txt` : empreintes de toutes les pièces de ce dossier (`sha256sum -c SHA256SUMS.txt`
  depuis ce dossier).

Restent sur la machine de calcul (`<travail>/purete/`, environ 100 Mo) : rapports complets des
décodages et des rejeux, copie des sources de diagnostic, binaire `ff1-labreplay` de diagnostic.
