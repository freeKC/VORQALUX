# Pièces de la séance H du 2026-12-10 (rapport : `docs/reports/H_seance.md`)

Pièces LÉGÈRES de la séance H (12 h 19 à 13 h 26, Galaxy S24PLUS-A tenu à la main). Ce sont des EXTRAITS
NORMALISÉS : aucune capture, aucune image, aucun journal du téléphone (`logcat`), aucune trace, aucun
`run.json`, `session.env`, `finish.json` ni `commands.log`, aucun numéro de série. Les bruts restent dans le
dossier de séance, hors dépôt, noté `<séance>` (3,74 Gio). Ce dossier est distinct des fichiers FIGÉS de
`docs/reports/data/h_seance/` (registre, pré-gel, projet, plans), qu'il ne modifie pas.

Normalisation (colonne `transformation` de `manifeste.csv`, avec le SHA-256 de chaque source) : « copie
exacte » ; « chemin → <séance> » (chemin absolu du dossier de séance remplacé, seule modification) ;
« CRLF→LF » ; « U+2014 → trait d'union » (sorties du binaire de G) ; `<lot volet B>` = dossier du lot
des variantes de diagnostic, hors dépôt. `<calcul>` = dossier de travail hors
dépôt où les sorties de ce rapport ont été produites. `SHA256SUMS.txt` : empreintes des fichiers archivés
(`sha256sum -c SHA256SUMS.txt` depuis ce dossier). Les chemins remplacés rendent `verdict.json` impropre à
un nouvel appel de `admission_par_type.py` (point 1 compare le chemin du rapport) : les sorties
d'admission archivées ont été produites sur les originaux.

## Contenu

- `journal_seance.txt` : journal tenu par le conducteur (horodatages, écarts, règles de temps).
- `gel/premier_gel_ecarts.txt` : CALCUL, champs différents entre le premier gel (`20127b8`, jamais publié)
  et le gel retenu (`939b767`).
- `mise_en_route/` (NE COMPTE PAS) : `essais.tsv`, `resume_mise_en_route.txt` (règle mécanique appliquée),
  `essais/<id>/resume.txt` (résumé de l'application pour chaque essai).
- `volet_A/` : `analyse_H_A.txt` et `analyse_H_A.json`, sorties de `analyse_A complete` (analyse figée,
  `lab/tools/seanceH/analyse_H_A.py`, une famille) ; `essais.tsv` du bloc principal ; `essais/<id>/resume.txt`
  et `attente_thermique.json`.
- `volet_B/<prise>/` (HB-E5-1, HB-E5-2, HB-E5p-1, HB-E5p-2) : `check.txt` (contrôle de prise) ;
  `dec_eq/` = verdict du produit (`vorqalux fast-decode --neighbor-eq`, binaire de H) ; `dec/` = même
  décodage sans égaliseur ; `dec_eq_G/` = binaire figé de G (DIAGNOSTIC) ; chacun `summary.txt` et
  `types.csv` ; `ff1run_eq/` = `ff1-labreplay ff1-run --neighbor-eq --codes affiche` (DIAGNOSTIC) :
  `summary.txt` sans les lignes de progression, `verdict.json`, `types_rejeu.csv` ; `admission.txt` et
  `admission.json` = `python -I -X utf8 lab/tools/seanceH/admission_par_type.py <séance>/decodages/<prise>
  --plateforme-verdict oui` (sans et avec `--json`), lancé le 2026-12-10 après la séance.
- `volet_B/echelles.py`, `volet_B/echelles.txt` : CALCUL de l'échelle médiane éq. 4K de chaque prise
  (`python -I -X utf8 echelles.py <séance>`), règle d'exclusion du registre (`volet_B.exclusions.echelle`).

Commandes de décodage (registre `volet_B.decodages`) : dans l'ordre, `dec_eq`, `dec`, `ff1run_eq`,
`dec_eq_G`, chaque prise seule, à froid, après la séance. Codes de retour : `fast-decode` 2 (INCOMPLETE)
sur HB-E5-1 et HB-E5-2, 0 (PASS) sur HB-E5p-1 et HB-E5p-2 ; `ff1-run` 6 (« RÉFÉRENCE PARTIELLEMENT
INCOHÉRENTE ») sur HB-E5-1, HB-E5-2 et HB-E5p-2, 0 sur HB-E5p-1.

- `volet_B_diagnostic/` : lot des variantes de diagnostic du volet B (machine de calcul, 2026-12-10 de
  14 h 28 à 16 h 45 ; DIAGNOSTIC, pas le produit) : `BILAN_volet_B.md` ; `criteres/` (`criteres.txt` =
  application mécanique des critères QB1 à QB4 et des prédictions par `b_criteres.py`, `tableau.csv`) ;
  `compact/<prise>/` (sorties compactes de `c_prise.sh`, `c_prise_purete.sh` et `r_prise.sh`, figés au
  registre, chemins déjà masqués par le lot en `<travail>` et `<donnees>`), `compact/produit.csv` et
  `compact/incoherents_chaine_diagnostic.csv` ; `point4/incoherents_PC.csv` (états incohérents des rejeux du
  PC) ; scripts du lot (`h_volet_B.sh`, `h_collecte.sh`, `b_criteres.py`, `b_produit.py`, `k_incoh.py`) et
  `journal_calcul.txt`. Fins de ligne : les 33 fichiers en CRLF du lot (tous les CSV et `criteres.txt`) sont
  versés en LF ; le `SHA256SUMS.txt` du lot, qui porte les empreintes des ORIGINAUX (CRLF), n'est pas versé
  (il ne se vérifierait pas sur ces copies ; chaque copie convertie redonne l'empreinte d'origine une fois
  remise en CRLF : contrôlé, 92 sur 92). Empreintes des copies :
  `SHA256SUMS.txt` de ce dossier ; empreinte de chaque original : `manifeste.csv`.
