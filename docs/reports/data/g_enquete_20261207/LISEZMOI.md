# Pièces des enquêtes du 2026-12-07 sur la séance G

Rapports : `docs/reports/G_enquete_coset.md` (cause de l'écart du rejeu en coset, REC-G-03 et
REC-G-04) et `docs/reports/G_enquete_double_distance.md` (échec de GC-E5 à double distance, REC-G-06).

Ces deux enquêtes sont POSTÉRIEURES aux mesures de la séance G du 2026-12-06 et n'ont aucun effet sur
son verdict (`docs/reports/G_seance.md`, règle gelée, registre `docs/reports/data/g_seance/registre_G.json`
figé au commit `ec2a81c`). Tout décodage archivé ici est un DIAGNOSTIC (binaire construit hors gel, ou
réglages autres que ceux du registre, ou copie modifiée d'une capture) ; les tests unitaires sont des
SIMULATIONS. Aucune de ces pièces n'est un résultat de la séance : les pièces de la séance sont dans
`docs/reports/data/g_seance_20261206/`, distinct de ce dossier.

Aucune capture, aucune image, aucun binaire, aucun fichier compressé ; aucun fichier de plus de 300 Ko.

## Libellés

- `<travail>` ou `<enquete_G>` : dossier de travail des enquêtes sur la machine de calcul.
- `<données>` : bruts de la séance recopiés sur la machine de calcul (lecture seule).
- `<séance>` : dossier de séance d'origine, hors dépôt.
- `<enquête>` (colonne `source` de `manifeste.csv`) : dossier de travail hors dépôt du poste local où
  les sorties de la machine de calcul ont été rapatriées et assainies.
- Dans les scripts, `$TRAVAIL` (= `<travail>`), `$DONNEES` (= `<données>`) et `$CHAINE` (chaîne Rust
  1.100.1 de la machine de calcul) remplacent les chemins du compte de la machine de calcul : il faut
  les définir avant de relancer un script.

## Contenu

| Sous-dossier | Origine | Contenu |
|---|---|---|
| `preparation/` | lot de préparation des enquêtes | `PREPARATION.md` (binaires Linux du commit gelé `ec2a81c`, équivalence avec les binaires Windows gelés sur GC-E1 et GC-E3) ; `scripts/` ; `sorties/comparaison/` (comparaisons JSON par `comparer.py`), `sorties/journaux/` (construction, verrou produit de `ff1-labreplay`, journaux des lots), `sorties/rejeu/` (journaux et durées des rejeux de GC-E1 et GC-E3, et de GC-E1 à 1, 4 et 8 fils) |
| `coset/` | enquête « rejeu en coset » | `scripts/` (rustine de diagnostic `patch_diag.py`, construction, rejeux, analyse des traces, génération et épreuve des correctifs) ; `distant/sorties/` (`<prise>_trace.json` : analyse de chaque trace ; `cmp_*.json` : comparaisons fichier par fichier) ; `distant/rejeu/<prise>/<variante>/` (`verdict.json`, `types_rejeu.csv`, `produit_rejeu.csv`, `summary.txt`) avec `<variante>.time` (durée, mémoire de pointe) et `<variante>.fini` (code de retour) ; `distant/journaux/` |
| `patch_non_appliques/` | enquête « rejeu en coset », correction après relecture | `a_code_retour_coset.patch` (correctif (a)), `ab_coset_mot_emis.patch` (correctifs (a) et (b)), `coset_egalites.rs` (test créé par `ab_coset_mot_emis.patch`) ; `avant_correction/` : versions d'origine des deux correctifs, du test et de `faire_patchs.py` |
| `relecture_coset/` | relecture adverse de l'enquête « rejeu en coset » | expérience d'intervention `VQ_EGALITE0=1` (§ 6.2 du rapport) : `scripts/`, `sorties/GC-E2_brut_egalite0/`, `sorties/GC-E3_eq_egalite0/`, `journaux/` (dont `verif_ab.log`, décomptes du test livré) |
| `double_distance/` | enquête « double distance » | `scripts/` (analyses A1 à A9, rustines `patch_diag*.py`, lots `c1_lot1.sh` à `c6_lot6.sh`, transplantations `d1_bruiter.py` et `d2_reduire.py`) ; `sorties/` (résultats des analyses, bords `b1/*.csv`, `summary_*.txt` et `types_*.csv` de chaque décodage de diagnostic, journaux) |
| `correction_double-distance/` | correction après relecture de l'enquête « double distance » | analyses E1 et E2 (§ 12 du rapport) : `scripts/`, `sorties/` |
| `relecture_double-distance/` | relecture adverse de l'enquête « double distance » | essai de flou ajouté après capture (§ 8 du rapport, lignes « Relecture ») : `scripts/`, `sorties/x_resultats.txt` |

Variantes de `coset/distant/rejeu/` : préfixe `eq_` = avec égaliseur, `brut_` = sans égaliseur ;
`trace` = binaire de diagnostic, coset d'origine (au mot nul) ; `cible` = coset du code affiché vers
le mot émis (`VQ_COSET_CIBLE=emis`, § 6.1) ; `patch_a`, `patch_ab` = première version des correctifs ;
`correction_a`, `correction_ab` = version corrigée après relecture (§ 9.3 et § 9.4).

Les correctifs de `patch_non_appliques/` ne sont PAS appliqués au dépôt. Ils s'appliquent par
`patch -p1` (ou `git apply`) sur l'arbre du commit `ec2a81c`. Leur adoption, comme la règle de
recevabilité par type, relève d'une décision du propriétaire (REC-G-03, REC-G-04 de `docs/backlog.csv`).

## Transformations

`manifeste.csv` donne, pour chaque fichier, sa source, le SHA-256 de la source et la transformation :

- « copie exacte » ;
- « chemins → libellés neutres » : seuls les chemins du compte de la machine de calcul sont remplacés
  (`$TRAVAIL`, `$DONNEES`, `$CHAINE` dans les scripts ; `<enquete_G>`, `<données>` dans
  `PREPARATION.md` et dans les sorties de la préparation ; dans `PREPARATION.md`, la note sur les
  chemins remplacés et la description de la chaîne Rust sont ajustées en conséquence).

Assainissements faits avant le rapatriement, par les enquêtes elles-mêmes : chemins remplacés par
`<travail>` et `<séance>` dans les sorties ; dans les deux `dec_eq.log` de
`preparation/sorties/rejeu/E20261206-223329-GC/rx/`, le caractère U+2014 écrit par l'outil est remplacé
par un trait d'union (les originaux restent sur la machine de calcul).

`SHA256SUMS.txt` : empreintes de tous les fichiers de ce dossier, sauf lui-même
(`sha256sum -c SHA256SUMS.txt` depuis ce dossier).

## Ce qui n'est pas archivé, et où cela se trouve

- Les rapports eux-mêmes : ils sont dans `docs/reports/` (voir plus haut).
- Les cinq lanceurs `r.sh` (`coset/`, `relecture_coset/`, `double_distance/`,
  `correction_double-distance/`, `relecture_double-distance/`) : ils lisent la commande d'accès à la
  machine de calcul dans le fichier de session du poste local. Ils restent dans le dossier de travail
  hors dépôt du poste local.
- Les traces compressées des quatre rejeux de diagnostic de l'enquête « rejeu en coset »
  (`distant/rejeu/<prise>/*.trace/blocs_trace.csv.gz` et `trajectoires.csv.gz` ; GC-E3 et GA-E3 avec
  égaliseur, GC-E2 avec et sans) : fichiers compressés, de 29 à 657 Ko. Ils restent dans le dossier de
  travail hors dépôt du poste local et sur la machine de calcul ; leur analyse est archivée
  (`coset/distant/sorties/<prise>_trace.json`).
- Sur la machine de calcul seulement : l'archive des sources du commit gelé et ses copies rustinées,
  les dossiers de construction et les binaires de diagnostic, les copies de `cargo-home`, les vidages par
  image et par rangée de l'enquête « double distance » (`c1/*/*/diag_images.csv`,
  `c1/rangees/*/rangees.csv`), les magasins de décodage, et l'archive « hors bruts » extraite de la
  séance. Celle-ci contient des fichiers qui portent le numéro de série du téléphone (`run.json`,
  `finish.json`, `pull.json`, `commands.log`, `session.env`) : ils ne sont jamais recopiés.
- Les captures (`luma.raw`) et les copies transplantées : les premières restent dans `<séance>` et
  `<données>`, les secondes ont été effacées après décodage.
