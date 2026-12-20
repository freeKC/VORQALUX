# Empreintes de référence avant migration (MIG-0, moitié « relevé »)

Date : 2026-12-07. Cadre : ligne `IND-I1-17` de `docs/backlog.csv`, étape MIG-0 du plan de
migration de `docs/product/SDK_ARCHITECTURE.md` (§ 17 : « référence avant migration : relevé des
empreintes de toutes les sorties figées et des rejeux (états FF1 rendus, F-r3) »). L'autre moitié
de MIG-0 (contrôle des règles DEP-1 à DEP-4 en mode rapport) est faite : `tools/check_deps.py`,
`research/reports/DEPENDANCES_rapport.md`. Critère de la ligne : le script reproduit les empreintes
deux fois de suite ; sortie archivée.

Étiquettes : **SIMULATION** (émetteur hors écran à horloge simulée, caméra synthétique, transports
logiques, rejeux de la capture synthétique), **REJEU** (capture réelle F-r3 relue hors ligne),
**CALCUL** (manifeste, trames P0 exportées, oracles Python, vecteurs figés, ABI JNI, contrôle des
dépendances), **TEST** (tests Rust), **NOT RUN**. Aucune mesure : aucune durée, aucun débit de
calcul et aucune mémoire mesurée n'entre dans le relevé. Ce lot n'ajoute que l'outil, ce rapport et
le dossier archivé ; aucun code Rust ou Kotlin, aucun format, aucun identifiant, aucun comportement
d'émission ou de décodage ne change.

Pièces :

* `tools/empreintes_reference.py` : l'outil (Python 3.11, bibliothèque standard seule) ;
* `research/reports/data/empreintes_reference/releve.json` : relevé archivé (JSON trié, LF, sans
  chemin de la machine ni horodatage) ; `releve.txt` : même relevé en texte ;
  `journal_execution_1.txt`, `journal_execution_2.txt` : commandes lancées par les deux
  exécutions, avec code de retour et durée (informatifs, hors relevé) ; `comparaison_1_2.txt` :
  sortie de `--comparer` entre les deux exécutions ; `comparaison_facade_mig1a.txt` : contrôle de
  l'étape MIG-1a (§ 4) ;
* `research/reports/data/empreintes_reference/magasin_avant/` : magasin de réception (5 fichiers, 621 354 octets) d'une
  première passe partielle de l'essai croisé, créé avant la migration, que l'entrée
  `reception/ff1/magasin-avant-reprise` rouvre à chaque relevé (MIG-9 : « rouvrir un magasin créé
  avant »).

## 1. Commandes

Depuis la racine du dépôt, sous Git Bash, après `source tools/env.sh` (cargo et `CARGO_TARGET_DIR`) :

```text
export VORQALUX_FR3=<dossier de l'étape F-r3 de la séance B>          # capture/<prise>, tx_log.jsonl
export VORQALUX_FR3_FICHIER=<fichier de 30 Mio émis à F-r3>            # exigé par --labreplay
python -I -B -X utf8 tools/empreintes_reference.py --travail <dossier neuf hors du dépôt> --labreplay
```

Sur la machine de développement, la capture est dans le dossier de séances (lecture seule) sous
`seanceB-20261204/F-r3`, le fichier émis sous `ff1/seanceB/f30m.bin` du dossier de travail ; aucun
chemin de la machine n'est écrit dans le dépôt. Sans `VORQALUX_FR3`, les quatre entrées F-r3 sont
NOT RUN (dites telles, code de retour 0) ; `VORQALUX_FR3` donnée mais sans `capture/` lisible à
une seule prise est un ÉCHEC (code 1 : faute de l'opérateur, pas une absence voulue) ; sans
`--labreplay`, les deux entrées `ff1-run` sont NOT RUN, et avec `--labreplay` sans
`VORQALUX_FR3_FICHIER` valide elles sont en ÉCHEC.

Comportement de l'outil :

* il refuse (code 2) un arbre de travail modifié (`git status --porcelain` non vide), sauf
  `--arbre-modifie`, et un dossier de travail non vide ou situé dans le dépôt ;
* il reconstruit par deux commandes séparées `cargo build --release --locked --offline -j 4 -p
  vorqalux -p vorqalux-tx`, puis `… -p vq-ffi --example vq_ffi_fast_replay` (séparées pour que
  l'unification des features ne change pas les binaires du produit ; cargo ne recompile rien si
  tout est à jour ; `--sans-construction` l'évite) ; avec `--labreplay`, il construit
  `crates/fast/labreplay` (dossier cible voisin `ff1-labreplay`) et supprime aussitôt le
  `Cargo.lock` que cette construction crée ; les tests Rust sont compilés au besoin par `cargo test
  --locked --offline -j 4` ;
* il écrit dans le relevé la révision git, l'état `git status`, les versions de rustc, cargo et
  Python, le SHA-256 des trois binaires et de l'outil (section `contexte`, informative) ;
* il relève l'état `git status` avant et après : toute différence est un échec ; il relance une
  fois une commande qui n'a pas pu démarrer (`STATUS_DLL_INIT_FAILED`, manque de mémoire) ;
* code de retour 1 si une commande échoue (l'entrée est marquée ÉCHEC avec la fin de sa sortie
  d'erreur), 0 sinon ;
* `--comparer REFERENCE.json` (après une exécution, ou avec `--releve AUTRE.json` sans rien
  exécuter) liste les écarts entrée par entrée, fichier par fichier (SHA-256 complets) et valeur
  par valeur, et rend 1 s'il y en a. L'empreinte de chaque entrée et les empreintes globales sont
  **recalculées** sur le contenu des deux relevés : un relevé retouché à la main ou corrompu est
  signalé (« empreinte d'entrée incohérente »). `--invariants-seulement` ignore les entrées
  évolutives (§ 2.4). Le `contexte` n'est jamais compté comme écart (il est affiché à titre
  d'information) ;
* `--filtre REGEX` restreint les entrées (diagnostic), `--parties` les parties, `--garder` garde
  les fichiers de plus de 8 Mio (supprimés sinon, après les entrées qui en dépendent) ; chaque
  fichier normalisé est aussi écrit sous `<travail>/normalise/` pour qu'un écart se lise par
  `diff -r` ; `--exporter-magasin DOSSIER` copie le magasin de la première passe de l'entrée de
  reprise (c'est ainsi que `magasin_avant/` a été produit).

Chaque entrée du relevé porte : nom, partie, nature (étiquette), description, statut (`OK`,
`NOT RUN` avec sa raison, `ECHEC`), commandes exactes (chemins de la machine remplacés par
`<travail>`, `<cible>`, `<racine>`, `<capture>`, `<fichier_fr3>`, `<cible_labreplay>`, écrits avec
des barres obliques ; binaires de la cible sous la forme `<cible>/release/<nom>` sans suffixe ;
interpréteur et bash désignés par `python` et `bash`), fichiers hachés (nom, rôle entrée ou sortie,
SHA-256 du contenu normalisé, normalisation appliquée), valeurs lisibles (manifest_id, statut,
SHA-256 relu, empreintes de décodage…), champs retirés avant hachage avec leur justification, et
l'empreinte SHA-256 de l'entrée. `empreinte_globale` est le SHA-256 de la liste (nom, empreinte)
de toutes les entrées ; `empreinte_invariante`, le même calcul sur les seules entrées invariantes :
c'est elle qui sert de témoin d'identité d'une étape de migration à l'autre.

## 2. Ce qui est relevé

### 2.1 Émission (22 entrées)

| Entrée | Nature | Ce qui est haché |
|---|---|---|
| `emission/ff1/petit-c0-t8`, `petit-c1-t8-verify`, `petit-c2-t6`, `petit-c3-t6`, `petit-c4-t6-experimental`, `petit-c5-t8-experimental`, `petit-c6-t6-experimental` | SIMULATION | `vorqalux-tx send --profile fast --offscreen tx --store hashes` : écran 1280 × 800, M = 8, codes 0 à 3 et codes expérimentaux 4 à 6 (`--experimental-codes`), tenues 6 et 8, 40 états, compteur initial 4294967270 (rebouclage), `--render-threads 4` ; `--verify` (rendu de référence direct) sur la deuxième |
| `emission/ff1/petit-cell3`, `pleine-cell12` | SIMULATION | session à type unique en cellule 3 (1280 × 800) et 12 (3200 × 2000, M = 20), code 1 |
| `emission/ff1/petit-rho-fenetres` | SIMULATION | rattrapage `--rho 0.25` et fenêtre `--window 1` (plusieurs fenêtres pour 2 chunks) |
| `emission/ff1/petit-c3-t8-passe-unique` | SIMULATION | même chemin, `--single-pass` (fin `SinglePassDone`) |
| `emission/ff1/pleine-c3-t6` | SIMULATION | écran 3200 × 2000, M = 20, code 3, tenue 6 (réglage de F-r3), 24 états |
| `emission/ff1/G-A-t6`, `G-A-t8`, `G-C-t6`, `G-C-t8` | SIMULATION | sessions FF1-H à types mêlés, programmes G-A (`c2:3x10,c2:0x6`, 12 Mio) et G-C (`c2:3x4,c2:2x3,c4:3x4,c8:0x5`, 512 Kio) du registre de la séance G, 3200 × 2000, M = 20, tenues 6 et 8, 48 états (trois périodes) |
| `emission/ff1/pleine-prog-c3-c6-c12` | SIMULATION | programme `c3:1x8,c6:3x8,c12:3x16` (cellules 3, 6 et 12, 1 Mio, 64 états) |
| `emission/p0/inspect` | CALCUL | `vorqalux inspect --json` : manifest_id, racine de Merkle, étiquette, durées théoriques |
| `emission/p0/trames-p0`, `trames-joint64` | CALCUL | `vorqalux export-frames --count 36 --scale 1`, ordonnancements `p0` et `joint:64` : octets de chaque PNG et pixels décodés (décodeur PNG de l'outil, indépendant du compresseur), `frames.json` |
| `emission/p0/simulation-p0`, `simulation-joint64` | SIMULATION | `vorqalux-tx simulate --seconds 2` : journal par présentation (paquets par voie : manifeste, données, ESI premier et dernier ; chronologie simulée) et bilan `emission` |

Pour chaque entrée FF1 : `tx/states.jsonl` (une ligne par état, avec le SHA-256 de l'image luma
rendue, sa composition en blocs, son compteur et, en session mêlée, son type, sa cellule et son
code), `tx/summary.json` et `bilan.json` (dont `stream_sha256`, empreinte du flux d'états),
`txlog.jsonl` (journal d'émission, instants simulés ramenés à leur ancre, § 3), sortie console
filtrée. Les fichiers d'entrée sont engendrés par l'outil (`random.Random(0xE50000 +
graine).randbytes`, graine et SHA-256 relevés). Constat de lecture : les états rendus de G-A (et de
G-C) sont identiques en tenue 6 et en tenue 8 (même `tx/states.jsonl` normalisé) ; la tenue change
le journal (chronologie) et le bilan.

### 2.2 Réception (14 entrées)

| Entrée | Nature | Ce qui est haché |
|---|---|---|
| `reception/fr3/fast-decode-sans-egaliseur`, `fast-decode-egaliseur` | REJEU | `vorqalux fast-decode --capture <capture> --expect-sha256 8c12a893… --threads 4`, sans et avec `--neighbor-eq` : `codes.csv` octet pour octet, `etats.csv`, `images.csv`, `progression.csv`, `types.csv` (colonnes de durée retirées), `summary.json`, `summary.txt` (lignes de durée et de mémoire retirées), `reprise.json` ; en entrée, SHA-256 de `meta.json`, `frames.jsonl` et `luma.raw` (7,2 Go) de la capture |
| `reception/fr3/ff1-run-sans-egaliseur`, `ff1-run-egaliseur` | REJEU | `ff1-labreplay ff1-run --codes affiche` (option `--labreplay`) : les 17 CSV et JSON du dossier de sortie (colonnes de durée retirées), `summary.txt` filtré ; en entrée, SHA-256 du fichier émis et de `tx_log.jsonl` |
| `reception/p0/logique` | SIMULATION | `vorqalux logical --loss 0.1 --seed 1 --lanes bhvd` : bilan JSON et trace |
| `reception/p0/optique-synthetique`, `optique-synthetique-serie` | SIMULATION | `vorqalux sim --preset typical --seed 1` : boucle optique P0 complète (modulation, caméra simulée vq-sim, démodulation vq-phy, vq-rx), bilan et bilan de l'émetteur simulé ; démodulation des tuiles en parallèle (défaut) puis séquentielle (`--serial-demod`) |
| `reception/p0/decode-frames` | SIMULATION | réception P0 sur images : 200 présentations exportées en PNG (`joint:64`, `--refresh 20`, fichier de 20 000 octets) rejouées par `vorqalux decode-frames` (Demodulator puis Receiver) : bilan JSON (PASS) et trace |
| `reception/ff1/logique` | SIMULATION | `vorqalux fast-logical` (1 Mio, code 1, 5 % de blocs et 2 % d'états perdus, graine 1) : bilan JSON et CSV |
| `reception/ff1/croise-synthetique` | SIMULATION | `research/tools/ff1_croise.sh --no-build --keep` (réglages par défaut : 1280 × 800, M = 8, code 1, 300 Kio, 70 états, caméra 1408 × 880) : fichier source, états de l'émetteur (`tx/states.jsonl` et images brutes `tx/states.raw`), journal et bilan de l'émetteur, sortie de la caméra synthétique (`synth.json`, `cap/synth.json`, `cap/synth_channel.json`, vérité terrain `cap/truth_sim.jsonl`, `cap/txlog.csv`), jeu filmé (`meta.json`, `frames.jsonl`, images `luma.raw`), rapport complet de `fast-decode` (tous les cœurs) avec `summary.txt` filtré, recoupement journal / rapport |
| `reception/ff1/croise-un-fil` | SIMULATION | même capture redécodée par `fast-decode --threads 1` ; valeur : `codes.csv` identique ou non à celui du décodage tous cœurs |
| `reception/ff1/croise-reprise` | SIMULATION | reprise persistante : `fast-decode --frames ..60` (code 2, INCOMPLETE) puis `--frames 60.. --resume` sur le même dossier : rapports des deux passes, `reprise.json`, et les quatre fichiers du magasin après la première passe, octet pour octet (`manifest.bin`, `commits.log`, `file.part`, segment de symboles) |
| `reception/ff1/magasin-avant-reprise` | SIMULATION | magasin archivé `magasin_avant/` (haché en entrée), copié puis rouvert par `fast-decode --frames 60.. --resume` : rapport, PASS, SHA-256 relu |
| `reception/ff1/ffi-fast-replay-croise` | SIMULATION | capture de l'essai croisé rejouée dans la session rapide native de vq-ffi (`vq_ffi_fast_replay --free`, configuration `{"accept":"first","fingerprint":true,"input_queue":4096,"degrade":false}`) : `bilan_stable.json` (statut, fichier final, images, états, blocs, manifeste, progression, empreintes `empreinte_decodage`, `empreinte_blocs`, `empreinte_etats`, compteurs du pipeline, configuration) et structure de `bilan.json` |

### 2.3 Formats (37 entrées dont 30 tests)

| Entrée | Nature | Ce qui est haché |
|---|---|---|
| `formats/vecteurs-figes` | CALCUL | 35 fichiers suivis par git, octets tels quels : `docs/spec/fixtures/*.json`, `crates/*/tests/vectors/*`, `crates/sched/tests/oracle/r1s_vectors.py`, `tools/sim/fixtures/*`, `apps/cli/tests/fixtures/**`, fixtures natives de l'application Android (`native-fixtures`, `bench-fixtures`), scripts du kit (`reference_vectors.py`, `research_vectors.py`, `v3_vectors.py`) |
| `formats/abi-jni` | CALCUL | signatures des 30 fonctions `fn Java_*` de `crates/ffi/src` et des 30 déclarations `external fun` de `NativeCore.kt` (expressions régulières, espaces normalisés, triées) ; valeur : mêmes noms des deux côtés |
| `formats/oracle/reference_vectors`, `research_vectors`, `v3_vectors` | CALCUL | sortie de `--check` des oracles du kit (`research_vectors.py` est lancé sans `-I` : il importe `reference_vectors.py` de son dossier) |
| `formats/oracle/r1s_vectors` | CALCUL | sortie de l'oracle R1-S (lignes Rust confrontées par `tests/r1s.rs`) |
| `formats/oracle/p0_reference` | NOT RUN | `tools/sim/p0_reference.py --check` exige `cv2` et `numpy`, absents de l'interpréteur ; la fixture `p0_canvas.json` est confrontée au code Rust par le test `vq-phy oracle_p0` (relevé) |
| `formats/test/<paquet>/<test>` (30 entrées) | TEST | `cargo test -p … --test …` : lignes `test … ok/ignored` triées et ligne de bilan sans durée. Vecteurs figés : `vq-fast` (`ff1_golden`, `lab_frame`), `vq-softfec` (`int_vectors`, `lab_conformance`), `vq-wire` et `vq-content` (`fixtures`), `vq-phy` (`oracle_p0`), `vq-sched` (`r1s`, `p0_order`), `vorqalux` (`txlog_fixture`). Bout en bout : `vorqalux` (`ff1h_e2e`), `vorqalux-tx` (`ff1_croise`). Contrôles nommés par le plan : `vq-ffi` (`fast_e2e`, `session_e2e`, `fast_lifecycle`, `fast_refusals` : MIG-6 bis, MIG-7), `vq-rx` (`ff1_transport` : MIG-4 ; `resume`), `vorqalux` (`ff1_decode` : MIG-7 ; `t07_resume`), `vq-phy` (`demod_t04`, `demod_channel` : MIG-5), `vq-fountain` (`conformance`, `roundtrip` : MIG-2 bis), `vq-sched` (`joint`, `emission_counters`), `vq-fast` (`ff1_mixed`), `vorqalux-tx` (`cli` : MIG-1b, MIG-8a). Pour `vq-ffi diagnostics_e2e` et `funnel_e2e`, structure des instantanés JSON écrits par les tests (`VQ_WRITE_*_FIXTURE`, `VQ_WRITE_FUNNEL_TRACE`) |

### 2.4 Outils (3 entrées, évolutives)

`outils/check_deps/texte`, `json` et `cargo-tree` (avec la sortie brute de `cargo tree` et sa
relecture JSON) : octets tels quels. Ces entrées sont marquées `invariant: false` : elles changent
**par construction** au fil de la migration (graphe de dépendances, empreinte des sources lues),
`--invariants-seulement` les ignore et elles n'entrent pas dans `empreinte_invariante`.

## 3. Champs retirés ou normalisés avant hachage

Tous les retraits sont déclarés dans chaque entrée (`champs_retires`). Un champ JSON est retiré à
tout niveau d'imbrication ; une colonne CSV est retirée par son nom.

| Champs | Justification |
|---|---|
| tout champ ou colonne en `*_ms` ou `*_wall_s` ; `wall_s`, `wall_seconds`, `prepare_seconds`, `transfer_seconds`, `demod_seconds`, `elapsed_s`, `ms_per_frame`, `work_ns`, `cpu_time_ns`, `instrumentation_cost` | durées de calcul mesurées à l'horloge murale |
| `t_ns_ref`, `t_ready_ns`, `monotonic_ns` | instants réels de l'horloge monotone de la machine |
| `rx_symbols_per_s`, `tx_symbols_per_s`, `logical_bytes_per_s` ; objet `timing` de `fast-decode` | débits de calcul (quotients par une durée murale) ; le nombre de fils est fixé par la commande |
| `run_id` | identifiant d'exécution (numéro de processus et horloge) |
| `precalc_priority_raised` | dépend des droits accordés au processus |
| `rss_bytes`, `peak_rss_bytes` ; ligne « pic résident du processus » | mémoire mesurée |
| `bytes_written` des journaux ; « N o » de la ligne console du journal | taille d'un journal qui contient des durées écrites en nombre de chiffres variable |
| `files`, `path`, `out`, `dir`, `work` | chemins (dépendent du dossier de travail) |
| `render_threads` (essai croisé seulement) | nombre de fils de rendu choisi par défaut selon la machine par `research/tools/ff1_croise.sh`, sans effet sur les images ; les entrées d'émission le fixent à 4 et le gardent |
| valeurs des instantanés JSON de `vq-ffi` (structure seule) | instantanés pris pendant un test qui tourne en temps réel : fenêtres de 5 s, débits, durées et comptes qui dépendent de la cadence (constaté en relançant les tests : des dizaines de valeurs changent, jusqu'à `fps_capture_sensor_5s` nul dans une exécution et non nul dans l'autre) |
| `bilan.json` de `vq_ffi_fast_replay` hors des chemins relevés (structure seule) | durées, latences, occupation des fils, débits, et compteurs d'ingestion et de vq-rx qui dépendent de l'instant où le décodage RaptorQ, sur ses propres fils, termine un chunk (TEST, deux exécutions : `symbols_stored`, `symbols_unique`, `records_reclaimed`, `seconds_useful_to_complete` varient ; les empreintes de décodage, les compteurs du pipeline et le fichier final ne varient pas) |

**Instants simulés ramenés à leur ancre** (et non retirés). Sur les chemins hors écran, l'horloge
simulée part d'une ancre lue sur l'horloge de la machine puis avance de façon déterministe
(période de l'écran, tenue, fréquence). Chaque instant est remplacé par son décalage, en
nanosecondes, par rapport à l'ancre du fichier ; la chronologie simulée reste donc dans le relevé
(MIG-8b, horloge injectée : « journaux TX identiques sur le chemin hors écran »). Règles : journal
FF1 (`txlog.jsonl`, `tx_txlog.jsonl`) : `t_acquired_ns`, `t_first_ns`, `t_last_ns` ramenés au
`t_acquired_ns` de l'événement `first_present` ; journal P0 de `simulate` : `t_ns`,
`first_present_ns`, `last_present_ns` ramenés au `t_ns_ref` de l'événement `start` ; bilans P0
(`bilan.json` de `simulate`, `sim.json` et `bilan_tx.json` de `sim`) : `first_present_ns` et
`last_present_ns` ramenés à `first_present_ns`. `interval_ns` (écart entre deux présentations
simulées) est gardé tel quel. Un de ces instants rencontré dans un fichier sans règle d'ancre
reste retiré, avec cette raison déclarée.

Autres normalisations : JSON et JSONL relus et réécrits triés ; fins de ligne LF ; chemins de la
machine remplacés par des marqueurs (toutes graphies : séparateurs, casse, forme `/d/…`, chemin
résolu) ; lignes de console et de `summary.txt` faites de durées retirées ou réécrites
(`calcul <durée>`, `régénérés en <durée>`), motifs listés dans la normalisation de chaque fichier.
Les champs d'horloge ont été identifiés en relançant les mêmes commandes et en comparant les
sorties normalisées (TEST), puis justifiés un à un : aucun champ n'est retiré parce qu'il différait
sans explication.

## 4. Résultats

**Deux exécutions de suite (TEST, 2026-12-07)** sur la machine de développement (Windows, rustc
1.100.1, Python 3.11.9), révision `763a22a`, avec `VORQALUX_FR3`, `VORQALUX_FR3_FICHIER` et
`--labreplay`. L'arbre portait les fichiers non suivis de ce lot (listés dans `contexte.arbre` du
relevé, d'où `--arbre-modifie`) ; le lot voisin MIG-1a (façade `vorqalux-rx`) était retiré
pendant ces deux exécutions, `Cargo.toml` et `Cargo.lock` identiques à la révision.

* 76 entrées dans chaque exécution : 75 OK, 1 NOT RUN (`formats/oracle/p0_reference`), aucun
  ÉCHEC ; code de retour 0 les deux fois ; durée murale 701 s puis 3 909 s (informative, hors
  relevé ; la seconde exécution a pris 3 216 s sur la seule entrée `ff1-run-egaliseur`, contre
  141 s dans la première, sans écart de résultat).
* `releve.json` et `releve.txt` identiques **octet pour octet** entre les deux exécutions ; copies
  normalisées identiques (`diff -r` des dossiers `normalise/`) ; `--comparer` : « aucun écart sur
  les entrées », code 0 (`comparaison_1_2.txt`). Le relevé archivé est celui de l'exécution 1.
* Empreinte invariante `36cab6ba91c3870bdd64e42825d522392f284109385ea080b8a61f557657d6df` ;
  empreinte globale `e0c7b6e3551b04923be827fe5f003da4cdbbfe4a73b86330400c3463ff41ed21`.
* Binaires (SHA-256) : `vorqalux.exe` `c64ba554…`, `vorqalux-tx.exe` `4461b7e4…`,
  `vq_ffi_fast_replay.exe` `0a42991c…`, `ff1-labreplay.exe` `2e848323…` (valeurs complètes dans
  le `contexte`).

Valeurs lisibles (REJEU pour F-r3, SIMULATION ou CALCUL ailleurs) :

* F-r3 : PASS, 932 images verrouillées, 621 états, 36 639 blocs, fichier relu `8c12a893…` ;
  `codes.csv` `fdac02071c8d…` sans égaliseur et `749051a8e824…` avec, les valeurs déjà obtenues
  par `integ_TYPO2` et les lots L8b et L8c ; `ff1-run` : 621 états recoupés, 0 désaccord, avec et
  sans égaliseur.
* Essai croisé : PASS, 140 images, 70 états, 700 blocs, `codes.csv` `63582523d861…`, fichier
  `896fac36…` ; reprise : première passe INCOMPLETE (code 2, 60 images, 30 états), seconde PASS,
  `codes.csv` `65817d2dd7f7…` ; magasin archivé rouvert : PASS, même `codes.csv` `65817d2dd7f7…`
  et même fichier ; session native de vq-ffi : PASS, 70 états, 700 blocs, empreinte de décodage
  `924544211658…`, fichier `896fac36…`.
* P0 : `logical`, `sim` (parallèle et séquentielle) et `decode-frames` : PASS.
* ABI JNI : 30 fonctions `Java_*` et 30 déclarations `external fun`, mêmes noms des deux côtés.
* Tests Rust : les 30 entrées réussissent (lignes `test result: ok` relevées).
* `check_deps.py --format json` : `7477bf7f…`, valeur du rapport des dépendances.

Indépendance au nombre de fils (TEST) : `codes.csv`, `etats.csv`, `images.csv`,
`progression.csv` et `types.csv` de l'essai croisé sont identiques à un fil et sur tous les cœurs
(seul `summary.json` diffère, par ses chemins `final_path` et `report_dir` : le dossier de
sortie est relatif dans l'essai croisé et masqué en `<travail>` dans l'entrée à un fil) ;
`sim.json` et `bilan_tx.json` normalisés sont identiques en démodulation parallèle et
séquentielle.

**Contrôle MIG-1a** (TEST, `comparaison_facade_mig1a.txt`) : troisième exécution, façade
`vorqalux-rx` présente (`Cargo.toml`, `Cargo.lock`, `crates/vorqalux-rx/`). Binaires identiques
(même SHA-256 avant et après la construction), 76 entrées dont 75 OK ; `--invariants-seulement` : aucun écart, même
empreinte invariante `36cab6ba…` ; comparaison complète : 5 écarts, tous sur les fichiers des
entrées évolutives `outils/check_deps/*` (le graphe contient le paquet neuf), empreinte globale
`03ed1e38…`. Ces entrées seront régénérées avec le rapport des dépendances (ligne `IND-I1-21`).

## 5. Exclusions et NOT RUN

* **Émission à l'écran** (`vorqalux-tx send` sans `--offscreen`, `selftest`, interface graphique,
  test `hardware_selftest_every_display` de `apps/desktop/tests/cli.rs`, seul test de ce fichier
  marqué `#[ignore]` parce qu'il ouvre une diffusion plein écran) : exclue, aucune fenêtre n'est
  ouverte. Les 16 autres tests de `cli.rs` sont relevés (§ 2.3) : ils sont refusés avant toute
  fenêtre (`--display 99`, contrôles d'arguments) ou passent par `--offscreen` et `simulate`. Le
  chemin hors écran partage producteur d'états, rendu et journal avec le chemin fenêtre
  (`apps/desktop/src/fast_offscreen.rs`) ; le rendu GPU et la présentation réelle ne sont pas
  couverts.
* **Rejeu natif `vq_ffi_fast_replay` de F-r3** : exclu. Sans cadence (`--free`), un rejeu sans
  refus exige une file d'entrée qui contienne toute la capture (7,2 Go de copies sur une machine
  de 16 Gio) ; avec cadence, les refus dépendent de la vitesse de la machine. Le rejeu natif est
  relevé sur la capture de l'essai croisé (140 images). **Reprise de la session native**
  (`vq_ffi_fast_replay --resume`) : non relevée (l'exemple n'a pas d'option de coupure ; il
  faudrait fabriquer une capture partielle) ; la persistance propre au runtime de vq-ffi
  (`crates/ffi/src/session/store.rs`) n'est couverte que par les tests `session_e2e` et
  `fast_lifecycle` (résultats relevés).
* **Essai croisé pleine résolution à plusieurs récepteurs** (`research/tools/ff1h_croise.sh`, G-A et G-C) :
  exclu (plusieurs Go d'images brutes et de jeux filmés, durée ; le script refuse sous 6 Go libres).
  Les états G-A et G-C rendus hors écran sont relevés (§ 2.1) ; le décodage FF1-H est couvert
  par le résultat du test `vorqalux ff1h_e2e` (petit format, § 2.3), pas par des empreintes de
  sorties.
* **Tests `regenerate`** (`vq-fast ff1_golden`, `vq-softfec int_vectors`) : non lancés, ils
  réécrivent des fichiers suivis. Le test non ignoré de chacun compare la génération aux vecteurs
  figés octet pour octet (relevé, § 2.3).
* **`tools/sim/p0_reference.py`** : NOT RUN (cv2, numpy absents).
* **Espace de travail du laboratoire** (`research/lab/`, dont `vq-lab-core/tests/golden.rs`) et **bancs**
  (`crates/fast/devbench`) : non lancés (espaces de travail séparés ; `research/lab/Cargo.lock` intouché).
* **Application Android, JNI, Kotlin** : non exécutés (gradle exclu) ; leurs fixtures sont hachées,
  l'ABI JNI est relevée par ses signatures (§ 2.3), les instantanés de `vq-ffi` par leur structure.
* **Benchmarks et mesures** (`vorqalux bench`, `--realtime`, bancs ignorés) : exclus par nature.

## 6. Usage pendant la migration et points ouverts

À chaque étape MIG-1a à MIG-10 : relancer la commande du § 1 dans un dossier neuf avec
`--comparer research/reports/data/empreintes_reference/releve.json --invariants-seulement` ; le code 0
prouve l'identité des sorties invariantes (même `empreinte_invariante`) ; les écarts des entrées
`outils/*` se lisent avec le rapport des dépendances. Une étape qui renomme un paquet ou un binaire
(MIG-1b) devra adapter les commandes de l'outil (`-p vorqalux-tx`, `cargo test -p …`) : un écart
de commande est alors dit, et la comparaison porte sur les fichiers.

Indépendance au nombre de fils (TEST, sur cette machine) : F-r3 est décodée avec `--threads 4`, et
son `codes.csv` est celui que `integ_TYPO2` et les lots L8b et L8c ont obtenu avec tous les cœurs ;
l'essai croisé est décodé avec tous les cœurs (32 fils logiques) et redécodé à un fil
(`croise-un-fil`) ; la boucle `sim` est relevée en démodulation parallèle et séquentielle. Le § 4
donne le résultat de ces deux comparaisons. Sur une machine d'un autre nombre de cœurs, elle n'est
pas vérifiée (NOT RUN).

Points ouverts : (1) `ff1-labreplay` est construit sans verrou suivi (`crates/fast/labreplay` n'a
pas de `Cargo.lock` suivi) : ses dépendances sont résolues hors ligne à chaque construction, son
binaire est relevé dans le `contexte` ; (2) relevé fait sur une seule machine (Windows, rustc
1.100.1) : la stabilité sur une autre plateforme n'est pas vérifiée (NOT RUN) ; les commandes sont
écrites sans suffixe ni antislash, mais d'autres différences (sortie de `cargo tree`, chemins
relatifs écrits par les programmes, `qpc_frequency_hz` du journal P0) restent possibles ; (3) le
relevé ne couvre ni les sorties du décodage FF1-H à plusieurs récepteurs en pleine résolution
(`ff1h_e2e` n'est relevé que par son résultat), ni le laboratoire, ni le rejeu natif de F-r3, ni la
reprise de la session native (§ 5) ; (4) intégration en CI non faite ; (5) les instantanés de
`vq-ffi` et le bilan complet de `vq_ffi_fast_replay` ne sont relevés que par leur structure.

**Correctifs de l'enquête G sur l'outil de diagnostic (2026-12-07, TEST et REJEU).** Les
correctifs de l'enquête G du 2026-12-07 sur le rejeu en coset ont été appliqués à l'outil de
diagnostic `ff1-labreplay ff1-run` (`crates/fast/labreplay/src/ff1run.rs` : rejeu du code affiché
au mot émis, colonne au mot nul publiée à part, codes de retour 7 et 8 ; test neuf
`crates/softfec/tests/coset_egalites.rs`) ; le code du produit est inchangé (`vorqalux.exe`,
`vorqalux-tx.exe` et `vq_ffi_fast_replay.exe` ont le même SHA-256 qu'au § 4). Les deux entrées
invariantes `reception/fr3/ff1-run-egaliseur` et `reception/fr3/ff1-run-sans-egaliseur` hachent
les sorties de cet outil sur F-r3 : elles changent par construction, dans les fichiers
`run/blocks.csv`, `run/state_codes.csv`, `run/summary.txt` et `run/verdict.json` et dans la valeur
`agreement` (trois clés de plus : `states_disagree_chain`, `states_disagree_coset_only`,
`fast_decode_differ`, toutes à 0 ; code de retour 0 et 0 désaccord, comme avant). `blocks.csv` et
`state_codes.csv` changent parce que les itérations du code affiché sont désormais celles du
décodage au mot émis, égales à celles du produit : au mot nul, une égalité `L = 0` retardait
l'arrêt d'une itération (`iter_sum` plus petit de 1 sur une partie des états, `iter_mean`
3,372 → 3,363 sans égaliseur et 2,104 → 2,101 avec). `summary.txt` et `verdict.json` portent les
champs et la ligne nouveaux. Toutes les autres entrées invariantes sont identiques au relevé de
MIG-0 (preuve : `comparaison_correctifs_ff1run.txt`, comparaison complète et
`--invariants-seulement` ; les seuls autres écarts sont ceux, déjà notés au § 4, des entrées
évolutives `outils/check_deps/*`). Le relevé archivé (`releve.json`, `releve.txt`) est désormais
celui d'après ces correctifs (révision `169ad88`, arbre modifié par ce lot ; 76 entrées, 75 OK,
1 NOT RUN). Empreinte invariante : ancienne
`36cab6ba91c3870bdd64e42825d522392f284109385ea080b8a61f557657d6df`, nouvelle
`2f5e03b4363104313a40cce4c89ed2ecb54489d79c1779569e8d3acc0ce27ec5` ; empreinte globale nouvelle
`a13ec23bb9af892836a062fcc56d1eeaa16f07bc6f594e78ebbe9eb653ef65f7`. `ff1-labreplay.exe` :
`635d4bd6…` (valeur complète dans le `contexte`). Le dossier de travail de ce relevé était sur un
autre disque que les précédents (le script de l'essai croisé exige 6 Go libres sur le disque du
dossier de travail) ; les chemins sont masqués et le relevé n'en dépend pas.

## Relevé après les lots multi-sources (2026-12-09)

Le relevé archivé (`releve.json`, `releve.txt`) est désormais celui de la révision `496a2ba`, arbre
propre (76 entrées, 75 OK, 1 NOT RUN, 0 échec), après les lots de réception multi-sources et
d'acquisition multicapteur. Comparé au relevé précédent (`comparaison_multi_sources.txt`, invariants
seuls) : 8 écarts, tous attendus. `formats/abi-jni` (4 lignes) : 30 → 33 déclarations Kotlin et
fonctions Rust (trois fonctions par source ajoutées, ABI 2, mineure 1). `formats/vecteurs-figes`
(2 lignes) : 35 → 36 fichiers, un vecteur natif à deux sources ajouté pour les tests JVM.
`reception/ff1/ffi-fast-replay-croise` (2 lignes) : le bilan porte quatre champs de plus
(`frames.refused_unknown_source`, `config.max_pipeline_threads`, `config.fusion_symbol_window`,
`config.fusion_state_window`) ; ces quatre champs retirés, `bilan_stable.json` redonne exactement
l'empreinte précédente `a4c677ae…dd91e` (recalculé avec la normalisation de l'outil). Aucun écart
d'émission, de format optique ni de valeur de décodage. Empreinte invariante : ancienne
`2f5e03b4363104313a40cce4c89ed2ecb54489d79c1779569e8d3acc0ce27ec5`, nouvelle
`96aff81879fb11b10e8431d8ee036ea67a13b3d211cfa26935ff79e9b74f2a76` ; empreinte globale nouvelle
`22e3d0bf949af69bab8a86c28dba422e79dc022336916c038313618d24328824`.

## Relevé après MIG-1b (2026-12-09)

Le relevé archivé est désormais celui de la révision `7de059f`, arbre propre, après le renommage
du paquet de l'application de bureau en `vorqalux-desktop` et la création de la façade
`vorqalux-tx`. Comparé au relevé précédent (`comparaison_mig1b.txt`, invariants seuls) : 2 écarts,
`formats/test/vorqalux-tx/cli` et `formats/test/vorqalux-tx/ff1_croise`, « commandes différentes »
seulement (`-p vorqalux-tx` devient `-p vorqalux-desktop`), sorties identiques. Aucun écart
d'émission, de format ni de réception. Empreinte invariante : ancienne
`96aff81879fb11b10e8431d8ee036ea67a13b3d211cfa26935ff79e9b74f2a76`, nouvelle
`d9a1cab61314ccd2519136707ee37c623949af2a122efea8b91fed47a24de6b5` ; empreinte globale nouvelle
`f7530a4179f5391ddd219e92a8cd769069afe51feca1bfe808f3daa3ba542ac7`.

## Relevé après MIG-4 (2026-12-10)

Le relevé archivé est désormais celui de la révision `86bad4b`, arbre propre (76 entrées, 75 OK,
1 NOT RUN, 0 échec), après le second lot de réception multi-sources (veille d'une source, compteurs
de visée, `4acbfa5`), MIG-2 (`vq-frame`), MIG-3 et MIG-4 (`vq-ff1`). Comparé au relevé précédent
(`comparaison_mig4.txt`, invariants seuls) : 2 écarts, tous deux sur
`reception/ff1/ffi-fast-replay-croise`, et dus au seul lot multi-sources : le bilan stable porte dix
champs de plus (`config.standby_after_frames`, `standby_every`, `standby_exempt`,
`standby_single_source` ; `frames.skipped_standby` ; `pipeline.counters.states_never_seen_between`,
`states_never_seen_no_banner`, `states_never_seen_standby`, `type_excluded`, `type_skipped`), tous
les autres champs ont la même valeur (comparaison ligne à ligne des deux bilans normalisés : aucune
ligne retirée ni changée). Les trois étapes de migration ne changent aucune entrée invariante : les
relevés faits après le lot multi-sources, après MIG-3 et après MIG-4 ont la même empreinte
invariante. Empreinte invariante : ancienne
`d9a1cab61314ccd2519136707ee37c623949af2a122efea8b91fed47a24de6b5`, nouvelle
`fce4495e73db18e84f58447c78b4df136e27d18435046ef5e7b8402696082615` ; empreinte globale nouvelle
`5607a0afac1d04508c7cc339b2bd00d9fe2acb9bfe3de4d3f38440da5b860d76`. La procédure du § 6 (code 0 de
la comparaison des invariants) est rétablie à partir de cette révision.

## Relevé après MIG-5 (2026-12-10)

Relevé fait sur l'arbre de travail de MIG-5 avant son commit (`2c6c2db` ; option `--arbre-modifie`),
comparé au relevé archivé (`comparaison_mig5.txt`, invariants seuls) : code 0, « aucun écart sur les
entrées », 75 OK et 1 NOT RUN, empreinte invariante inchangée
(`fce4495e73db18e84f58447c78b4df136e27d18435046ef5e7b8402696082615`). L'extraction de `vq-p0` ne change
aucune sortie invariante. Le relevé archivé reste celui de la révision `86bad4b` ; ses entrées
évolutives `outils/check_deps/*` décrivent donc le graphe d'avant MIG-5.

## Relevé après MIG-6 bis (2026-12-10)

Relevé fait sur l'arbre de travail de MIG-6 bis avant son commit (option `--arbre-modifie`), comparé
au relevé archivé (`comparaison_mig6b.txt`, invariants seuls) : 75 OK et 1 NOT RUN, **1 écart**, sur
`formats/test/vq-ffi/diagnostics_e2e`, fichier `snapshot_frame_dump.json`. Cet écart ne vient pas de
MIG-6 bis (DIAGNOSTIC) :

- le fichier relevé est la structure d'un instantané (chemins des clés) ; ses clés
  `funnel_rates.instant` et `funnel_rates.average` valent nul quand moins de 0,5 s séparent deux
  relevés de l'entonnoir pendant le test, un objet de 18 champs sinon ;
- le relevé a tourné sur une machine ralentie (session Windows verrouillée, 2 440 s contre une
  quinzaine de minutes d'ordinaire) : les deux objets étaient présents ;
- le binaire de test construit AVANT MIG-6 bis (celui du relevé d'après MIG-5), relancé trois fois
  sur la machine dans cet état, donne les deux objets présents, comme le binaire d'après (trois fois
  aussi).

Correction de l'outil (`tools/empreintes_reference.py`, table `FEUILLES_SCHEMA`) : pour ce fichier,
la structure s'arrête à ces deux clés, sans descendre ; la règle est déclarée dans le champ
`normalisation` du fichier. L'entrée rejouée seule avec l'outil corrigé (`--filtre diagnostics_e2e`,
arbre de MIG-6 bis) rend pour ses deux instantanés les empreintes du relevé archivé
(`99bab3d4…e740` et `f42773f6…409c`). La création de `vq-sys` ne change donc aucune sortie
invariante relevée. Comme la règle déclarée entre dans l'empreinte de l'entrée, l'empreinte
invariante globale change avec l'outil corrigé : le relevé archivé (révision `86bad4b`) est à
régénérer sur un arbre propre ; d'ici là, la comparaison fichier par fichier reste valable.

## Relevé après MIG-7a et nouvelle référence archivée (2026-12-10)

Deux relevés sur arbre propre encadrent MIG-7a (descente du runtime de réception de `vq-ffi` dans
`vorqalux-rx`) : celui de la révision `12da64d` (après MIG-6 bis, gardé hors dépôt) et celui de la
révision `2aaa80f` (après MIG-7a, 1 836 s, 76 entrées, 75 OK et 1 NOT RUN). Leur comparaison
(`comparaison_mig7a.txt`, invariants seuls) liste 17 écarts, dont aucun ne vient du code (CALCUL,
comparaison champ par champ des deux relevés) :

- 16 entrées `emission/ff1/*` : tous les fichiers ont les mêmes empreintes ; seul change le texte
  de la règle de normalisation de `console.txt`, enregistré dans l'entrée, parce que l'outil a
  gagné entre les deux relevés la substitution de la durée réelle de `--verify` ;
- `emission/ff1/petit-c1-t8-verify`, `console.txt` : une seule ligne diffère, « ; 0,2 s » dans
  l'ancien relevé contre « ; <durée> » dans le nouveau (cette même substitution).

Toutes les entrées de réception et de formats sont identiques, y compris les tests de `vq-ffi`
(`diagnostics_e2e`, `fast_e2e`, `fast_lifecycle`, `fast_refusals`, `funnel_e2e`, `session_e2e`) et
le rejeu croisé `reception/ff1/ffi-fast-replay-croise`, qui passent désormais par le runtime
déplacé. Les entrées évolutives `outils/check_deps/*` changent, comme attendu (arêtes de `vq-ffi`
et de `vorqalux-rx`).

**Le relevé archivé (`releve.json`, `releve.txt`) est désormais celui de la révision `2aaa80f`**,
arbre propre, produit par l'outil corrigé (tables `FEUILLES_SCHEMA` et `TEXTE_DUREES`) : empreinte
invariante `88320022ac818a4cb2d8241dfd0c1a3178e379621d61c968c8c176f988e12de4`, empreinte globale
`a8aa5160856033287acc7074f606db236442f31e731bcc8b9bb2db23466dee21`. Les empreintes invariantes
citées plus haut (`fce4495e…2615`) valent pour l'outil d'avant ces deux corrections.

## Relevé après MIG-8c et REC-H-01, nouvelle référence archivée (2026-12-11)

Relevé sur arbre propre de la révision `3fb6051` (après MIG-8c, descente du runtime d'émission dans
`vorqalux-tx`, et après REC-H-01, seuil de pureté des règles latérales réglable) : 1 147 s,
76 entrées, 75 OK et 1 NOT RUN (`formats/oracle/p0_reference`, faute de cv2 et de numpy). Sa
comparaison complète à la référence précédente (`comparaison_rec_h_01.txt`) liste 7 écarts :

- 5 entrées évolutives `outils/check_deps/*` (arbre des dépendances et sorties de l'outil) :
  attendues, elles datent de MIG-8c (arêtes de `vorqalux-desktop` et de `vorqalux-tx`, règle des
  outils de recherche). Le relevé de MIG-8c seul (arbre modifié, gardé hors dépôt) n'avait aucun
  écart invariant : empreinte invariante `88320022…12de4` inchangée ;
- une seule entrée invariante, `reception/ff1/ffi-fast-replay-croise` (`bilan.json` et
  `bilan_stable.json`) : la configuration tracée de la session gagne le champ
  `snapshot.config.ruler_purity = 0.95` ; aucune autre clé ajoutée, retirée ou changée (CALCUL,
  comparaison aplatie des deux bilans).

Toutes les entrées de décodage (fichier reconstruit, blocs, états, rejeu F-r3 et `ff1-labreplay`
compris) sont identiques : le réglage est sans effet à sa valeur par défaut.

**Le relevé archivé (`releve.json`, `releve.txt`) est désormais celui de la révision `3fb6051`** :
empreinte invariante `b6005f747b24990c3807be1704ddef19a174408a86f1920880e4f190b996ef58`, empreinte
globale `8515fbdbb83961be2e38c81eff15bc0ee1ce909a5e2c596154bbe3a7b5486056`.

## Relevé après le défaut de pureté 0,70 et MIG-9b, nouvelle référence archivée (2026-12-13)

Relevé sur arbre propre de la révision `70a7f8e` (après REC-H-01 décidé, défaut du seuil de pureté
du récepteur FF1 passé de 0,95 à 0,70, et après MIG-9a et MIG-9b) : 1 593 s, 76 entrées, 75 OK et
1 NOT RUN (`formats/oracle/p0_reference`, faute de cv2 et de numpy). Sa comparaison complète à la
référence précédente (`comparaison_purete_070.txt`) liste 97 écarts dans 12 entrées :

- 3 entrées évolutives `outils/check_deps/*` : attendues (arêtes de MIG-8d, features de MIG-9a et
  de MIG-9b, plus aucune dérogation DEP-3 dans l'outil) ;
- 9 entrées de réception FF1 (`reception/fr3/*` : `fast-decode` et `ff1-run`, sans et avec
  égaliseur ; `reception/ff1/*` : `croise-synthetique`, `croise-un-fil`, `croise-reprise`,
  `magasin-avant-reprise`, `ffi-fast-replay-croise`) : c'est l'effet voulu du nouveau défaut. Dans
  chacune, le fichier reconstruit, les blocs, les états, les verdicts et les octets du magasin sont
  identiques ; changent les rangées admises propres (F-r3 sans égaliseur : somme des fractions de
  rangées propres 759,4 vers 931,5), les observations par état, les itérations LDPC (F-r3 : moins
  1,2 à 1,5 % ; caméra synthétique de l'essai croisé : plus 5 à 7 %) et la configuration tracée
  (`ruler_purity` 0.95 vers 0.7). Aucune charge fausse, aucun bloc perdu (CALCUL sur les deux
  relevés, lot du 2026-12-12).

Aucune entrée d'émission ni de formats ne change (22 et 35 entrées identiques). Preuve que seul le
défaut a changé (TEST, lot du 2026-12-12, mêmes binaires que son relevé) : rejouées avec 0,95 donné
(`--ruler-purity 0.95`, `{"ruler_purity":0.95}`), huit de ces neuf entrées redonnent les empreintes
de la référence précédente, exactement pour la session native, et pour les sept autres après
retrait, au hachage seulement, de la ligne et du champ qui tracent un seuil donné hors défaut ;
`croise-synthetique` n'est pas rejouable à 0,95 (son script n'a pas d'option de seuil : NOT RUN),
ses fichiers de décodage sont ceux de `croise-un-fil`. Le relevé du lot du seuil seul (arbre
modifié, avant MIG-9b, gardé hors dépôt) a la même empreinte invariante que celui-ci : MIG-9b ne
change aucune entrée invariante.

**Le relevé archivé (`releve.json`, `releve.txt`) est désormais celui de la révision `70a7f8e`** :
empreinte invariante `ad994ed9771b82b2567f6e99e59457a8b0043458e54863e7cbbfe71297bead33`, empreinte
globale `1b380d80f79a26c5b9c0979b1302358ae94b24c5c38347ee9b59ffe8b4cab687`.

## Relevé après MIG-9c, MIG-9d et MIG-9e, nouvelle référence archivée (2026-12-13)

Relevé sur arbre propre de la révision `2b792a5` (après MIG-9d, réception sans horloge ni fil
imposés, MIG-9c, stockage de la réception derrière le trait `Storage`, et MIG-9e, feature
`experimental`) : 1 446 s, 76 entrées, 75 OK et 1 NOT RUN (`formats/oracle/p0_reference`, faute de
cv2 et de numpy). Sa comparaison complète à la référence précédente
(`comparaison_mig9c_mig9e.txt`) liste 6 écarts dans 4 entrées :

- 3 entrées évolutives `outils/check_deps/*` (4 écarts) : attendues (DEP-3 sans violation depuis
  MIG-9c, motifs DEP-2 propres à la façade `vorqalux-rx` et features nouvelles depuis MIG-9e) ;
- l'entrée invariante `formats/vecteurs-figes` (2 écarts) : un vecteur figé de plus,
  `crates/rx/tests/vectors/storage_ops.txt` (suite d'opérations de stockage figée par MIG-9c),
  36 fichiers vers 37 ; les 36 autres fichiers ont la même empreinte. L'empreinte invariante
  change donc par ce seul ajout. Le relevé du lot MIG-9c (arbre modifié, fichier pas encore
  suivi) avait l'empreinte invariante de la référence précédente ; celui du lot MIG-9e (arbre
  modifié) a les mêmes empreintes globale et invariante que celui-ci (TEST, deux relevés).

Aucune entrée d'émission, de réception ni de formats autre que ce décompte ne change : fichiers
reconstruits, blocs, états, verdicts et octets des magasins identiques ; le magasin archivé
d'avant MIG-9 (`magasin_avant`) se rouvre.

**Le relevé archivé (`releve.json`, `releve.txt`) est désormais celui de la révision `2b792a5`** :
empreinte invariante `d8d74216bb4ec59e6e67982c5c512cfd0ca2a04ca5e4bc4a965736fc2ae836c2`, empreinte
globale `f2ceeb09f90d15222c8494c96c809f018cc52efe541fe2a84b9e5604c064af82`.

## Relevé après la progression exacte (ABI 2.5) et MIG-10a, nouvelle référence archivée (2026-12-13)

Relevé sur arbre propre de la révision `e91272b` (code de `16476fe` : progression exacte de la
réception, couche commune `vq-abi`, applications Envoyer / Recevoir, émission Android, crate
`vq-replay`) : 911 s, 76 entrées, 75 OK et 1 NOT RUN (`formats/oracle/p0_reference`, faute de cv2
et de numpy). Sa comparaison complète à la référence précédente
(`comparaison_progression_exacte.txt`) liste 9 écarts dans 5 entrées :

- 3 entrées évolutives `outils/check_deps/*` (5 écarts) : attendues (crates `vq-replay`,
  `vq-ffi-tx` et `vq-abi`, arête de l'application de bureau vers `vq-webcam-rx`) ;
- `formats/test/vq-ffi/funnel_e2e` (2 écarts : schémas de `snapshot_funnel.json` et de
  `snapshot_funnel_resumed.json`) et `reception/ff1/ffi-fast-replay-croise` (2 écarts :
  `bilan.json` et `bilan_stable.json`) : l'objet `progress` des instantanés de session gagne les
  deux champs `symbols_needed` et `symbols_useful`, et `abi_minor` passe de 4 à 5. Ce sont les
  écarts annoncés avant le relevé par le lot qui a ajouté ces champs, et les seuls.

Aucune entrée d'émission ni de formats autre que ces instantanés ne change ; fichiers
reconstruits, blocs, états, verdicts et octets des magasins sont identiques. L'empreinte
invariante change donc par ces seuls champs ajoutés. Un premier relevé de la même révision de
code, fait pendant qu'un fichier Kotlin de l'application Android était modifié, a rendu les
mêmes empreintes globale et invariante (TEST, deux relevés).

**Le relevé archivé (`releve.json`, `releve.txt`) est désormais celui de la révision `e91272b`** :
empreinte invariante `a22c872b605f29a5d8c95167d673357235c0ba485f68e2fc21e96e9e783ac154`, empreinte
globale `bac8402a3adaef80bf99f38fd582e106f48a8fd9f6fc5031a7d31a2a176f4fc6`.

## Relevé après les noms publics et la version 0.3.0 (IND-I2-13, IND-I5-31), nouvelle référence archivée (2026-12-16)

Relevé sur arbre propre de la révision `5f3393c` : 965 s, 76 entrées, 75 OK et 1 NOT RUN
(`formats/oracle/p0_reference`, faute de cv2 et de numpy). Son code Rust et ses outils sont ceux de
`d592588` (depuis, seuls l'application Android et des documents changent) : noms publics des
binaires (application `vorqalux`, ex-`vorqalux-tx` ; outil de recherche `vorqalux-lab`, paquet et
binaire, ex-`vorqalux`), version 0.3.0, et, sans effet attendu sur le relevé, écran Recevoir et
réception par webcam de l'application de bureau et programme d'émission par défaut d'Android. Les
binaires étaient à jour (non reconstruits par le relevé) et ont le même SHA-256 au début et à la fin.
Un premier relevé de `d592588`, le 2026-12-13, avait été interrompu par l'arrêt du poste (échecs de
lancement `STATUS_DLL_INIT_FAILED` en série jusqu'à la fin, aucun relevé écrit).

Sa comparaison complète à la référence précédente (`comparaison_noms_030.txt`) liste 85 écarts dans
41 entrées (80 écarts dans 38 entrées invariantes), tous dus au renommage et à la version :

- commandes de 36 entrées : `<cible>/release/vorqalux-tx` devient `<cible>/release/vorqalux`
  (19 commandes), `<cible>/release/vorqalux` devient `<cible>/release/vorqalux-lab` (15), et
  `cargo test -p vorqalux` devient `-p vorqalux-lab` (4) ; les noms d'entrées
  `formats/test/vorqalux/…` et `formats/test/vorqalux-tx/…` sont gardés (`NOM_ENTREE_PAQUET`) ;
- objet `software` du journal d'émission et du bilan (`txlog.jsonl` et `bilan.json` des 17 entrées
  `emission/ff1/*`, `tx_txlog.jsonl` et `tx_report.json` de l'essai croisé) : `name` `vorqalux-tx`
  vers `vorqalux`, `version` `0.2.1` vers `0.3.0` ;
- textes de provenance : `synth.json` et `cap/synth.json` de l'essai croisé (« émetteur vorqalux »),
  `cap/meta.json` (« vorqalux-lab fast-synth »), `bilan_tx.json` des deux entrées
  `reception/p0/optique-synthetique*` (« émetteur simulé de vorqalux-lab sim ») ;
- deux textes qui nomment l'outil de recherche, non annoncés par le lot des noms mais issus du même
  commit : raison d'ignorer le test `t07_with_10_percent_loss` (`formats/test/vorqalux/t07_resume`)
  et configuration de l'égaliseur citée par `ff1-labreplay` (`run/summary.txt` et
  `run/verdict.json` de `reception/fr3/ff1-run-egaliseur`) ;
- 3 entrées évolutives `outils/check_deps/*` (5 écarts) : nom de paquet `vorqalux-lab`, versions
  0.3.0 des crates du dépôt, empreintes du verrou, des manifestes et des sources lues ; mêmes 704
  arêtes et mêmes 256 crates tierces (CALCUL, arbre de `cargo tree` comparé après neutralisation du
  renommage et des versions des crates du dépôt).

Hors de ces valeurs, aucune clé ni ligne ne change (CALCUL : comparaison aplatie de toutes les
copies normalisées des deux relevés) : états rendus, images, fichiers reconstruits, blocs, états,
verdicts, octets des magasins, vecteurs figés, ABI JNI, tests lancés et leur issue (mêmes lignes
`test result`), instantanés de `vq-ffi` et session native sont identiques. Les § 1 et § 2 nomment les binaires d'avant IND-I2-13 :
`vorqalux-tx` y désigne l'application `vorqalux`, et `vorqalux` l'outil `vorqalux-lab`.

**Le relevé archivé (`releve.json`, `releve.txt`) est désormais celui de la révision `5f3393c`** :
empreinte invariante `1fe75797653842afb2fcaeb2f77f86017d62e9343396d1b5d8ecb074ca65ea36`, empreinte
globale `e952158cec17f985f7f81157c395ce8cc7ecf8b3467dc2d23dcc54baad8b5261`.

## Relevé après MIG-10 (interface C 3.0, SDK Kotlin), nouvelle référence archivée (2026-12-16)

Relevé sur arbre propre de la révision `06ca413` (branche `lot/mig10` recalée sur `main`
`93d2f52`) : 2 108 s, 76 entrées, 75 OK et 1 NOT RUN (`formats/oracle/p0_reference`, faute de cv2
et de numpy). Les binaires ont été reconstruits par le relevé et ont le même SHA-256 au début et à
la fin. Sa comparaison complète à la référence précédente (`comparaison_mig10.txt`) liste 7 écarts
dans 4 entrées :

- `formats/test/vq-rx/resume` (2 écarts, entrée invariante) : le test
  `persisted_session_waits_for_confirmation_when_asked`, ajouté par la correction C5 de MIG-10
  (une session persistée ne reprend qu'avec l'accord quand l'hôte le demande, réglage désactivé
  par défaut), fait passer l'essai de 8 à 9 tests ; les 8 tests d'avant sont les mêmes, avec la
  même issue (lignes `test` comparées) ;
- 3 entrées évolutives `outils/check_deps/*` (5 écarts) : crates nouvelles de MIG-10
  (`vq-capi`, `vorqalux-capi-rx`, `vorqalux-capi-tx`), leurs arêtes et la racine d'émission
  `vorqalux-capi-tx` (dépendances `jni` et `cc` déjà présentes dans le verrou).

Aucune entrée d'émission, de réception ni de formats autre que cet essai ne change : fichiers
reconstruits, blocs, états, verdicts, octets des magasins, vecteurs figés et ABI JNI 2 sont
identiques. Le même code relevé avant le recalage (révision `51f427a`) avait rendu les mêmes
empreintes globale et invariante (TEST, deux relevés).

**Le relevé archivé (`releve.json`, `releve.txt`) est désormais celui de la révision `06ca413`** :
empreinte invariante `dacc9c7340da42487ad508391abdf12495b1be5d9ca1a57e6aeaaee2f125caa2` (avant :
`1fe75797653842afb2fcaeb2f77f86017d62e9343396d1b5d8ecb074ca65ea36`), empreinte globale
`f662b085c92bb921dec16f772110f07d0b14ca6e886c909c9ad26c8ac563eed7`.

## Relevé après le rangement du dépôt, nouvelle référence archivée (2026-12-17)

Relevé sur arbre propre de la révision `ad5be56` (branche `lot/rangement` : kit d'origine sous
`docs/spec/`, scripts de recherche sous `research/tools/`, laboratoire sous `research/lab/`,
rapports sous `research/reports/`) : 1 526 s, 76 entrées, 75 OK et 1 NOT RUN
(`formats/oracle/p0_reference`, faute de cv2 et de numpy, comme dans la référence). Les
constructions avaient été faites à part, sur deux fils, faute de mémoire sur le poste ; le relevé
les a retrouvées à jour. Sa comparaison complète à la référence précédente
(`comparaison_rangement.txt`) liste 29 écarts, dont 24 dans des entrées invariantes ; aucun ne
porte sur une sortie du logiciel :

- `formats/vecteurs-figes` (20 écarts) : les six fichiers du kit changent de nom (trois vecteurs
  JSON et trois scripts, auparavant à la racine du dépôt, désormais sous `docs/spec/`),
  avec le même SHA-256 sous l'ancien et le nouveau nom (comparés un à un) ; six fichiers nouveaux,
  les données de test copiées sous `apps/cli/tests/fixtures/m3_essai2/` et
  `crates/rx/tests/vectors/` avec leurs notices ; le compte passe de 37 à 43 ; les 31 autres
  vecteurs ont la même empreinte ;
- `formats/oracle/reference_vectors`, `research_vectors`, `v3_vectors` et
  `reception/ff1/croise-synthetique` (4 écarts) : seule la commande change (chemin du script) ;
  les sorties hachées sont identiques ;
- 3 entrées évolutives `outils/check_deps/*` (5 écarts) : crates et arêtes ajoutées sur `main`
  depuis la référence précédente (récepteur et émetteur Web, interface C sous Linux) ; entre
  `main` et la branche rangée, la sortie de `tools/check_deps.py` ne diffère que d'un numéro de
  ligne cité (commentaire de `crates/vq-p0/src/haar.rs`).

Aucune entrée d'émission ni de réception ne change : fichiers reconstruits, blocs, états,
verdicts, octets des magasins et ABI JNI sont identiques, et les statuts des 76 entrées sont les
mêmes. L'entrée `reception/ff1/magasin-avant-reprise` est rejouée depuis son nouvel emplacement
(`research/reports/data/empreintes_reference/magasin_avant/`).

**Le relevé archivé (`releve.json`, `releve.txt`) est désormais celui de la révision `ad5be56`** :
empreinte invariante `f4fe7445f5669806768d06700e3ab1711b0b512f9874d48aa9f91d3f78e63d7d` (avant :
`dacc9c7340da42487ad508391abdf12495b1be5d9ca1a57e6aeaaee2f125caa2`), empreinte globale
`56a2eca0c6c4dfc0c31229a8c05b0685d06f62c4ac8382efa991b76c19b06a54`.

## Relevé après la version 0.3.1 de l'application Windows (IND-I2-24), nouvelle référence archivée (2026-12-18)

Relevé sur arbre propre de la révision `b798a67` (`main` : application Windows en 0.3.1, avec sa
propre version dans `apps/desktop/Cargo.toml` ; application Android en 0.3.3 ; essai `vq-ffi`
corrigé, IND-I2-22) : 870 s, 76 entrées, 75 OK et 1 NOT RUN (`formats/oracle/p0_reference`, faute
de cv2 et de numpy, comme dans la référence). Les constructions avaient été faites à part, sur
deux fils. Sa comparaison complète à la référence précédente (`comparaison_windows_031.txt`) liste
39 écarts, dont 36 dans des entrées invariantes ; aucun ne porte sur un état émis ni sur un
fichier reçu :

- les 17 entrées `emission/ff1/*` et `reception/ff1/croise-synthetique` (36 écarts) : le bilan
  (`bilan.json`, `tx_report.json`) et le journal d'émission (`txlog.jsonl`, `tx_txlog.jsonl`)
  portent la version de l'application dans leur objet `software`, passée de 0.3.0 à 0.3.1.
  Vérifié fichier par fichier (CALCUL) : en remplaçant `0.3.1` par `0.3.0` dans chacun des 36
  fichiers normalisés du nouveau relevé, on retrouve l'empreinte de la référence précédente. Les
  empreintes des états rendus (`states.jsonl`), des résumés (`summary.json`) et des consoles sont
  identiques ;
- 2 entrées évolutives `outils/check_deps/*` (3 écarts) : `Cargo.lock` porte la nouvelle version
  du paquet `vorqalux-desktop`.

Les statuts des 76 entrées sont les mêmes. Un premier relevé, sur la révision `f748b2c`, avait
rendu l'entrée `formats/test/vorqalux-tx/cli` en échec (15 essais réussis sur 16) : l'exécutable
d'essai, compilé dans un autre dossier de travail avec le même cache de compilation, lisait un
chemin de sources qui n'existait plus. Après `cargo clean -p vorqalux-desktop`, l'essai passe
(16 sur 16) et le relevé a été rejoué en entier ; c'est celui qui est archivé.

**Le relevé archivé (`releve.json`, `releve.txt`) est désormais celui de la révision `b798a67`** :
empreinte invariante `9d678fc2df7224443dc80abd017884c3bd64e37a32968eef0b6083c9114e4647` (avant :
`f4fe7445f5669806768d06700e3ab1711b0b512f9874d48aa9f91d3f78e63d7d`), empreinte globale
`b86f18234b54490d85d0c9351a37e8d56aca629272d250bd4a89be413d378100`.

## Relevé partiel après la fonction JNI nativeClassifyDelivered (ADR 0019, interface JNI 2.6), 2026-12-20

Relevé PARTIEL sur arbre propre de la révision `cf57b85` (branche `lot/0019-android`) : partie
`formats`, entrées `formats/abi-jni` et `formats/vecteurs-figes` seulement (`--filtre
'abi-jni|vecteurs-figes' --sans-construction`, binaires release construits à part sur deux fils
pour satisfaire le contrôle de présence du script), 2 entrées, 2 OK. Le relevé complet n'a pas
été rejoué (NOT RUN) : il recompile une trentaine de cibles d'essai sur quatre fils, ce que la
mémoire du poste ne permettait pas en même temps que les autres lots.

Comparaison à la référence (`comparaison_abi_jni_0019.txt`) : `formats/vecteurs-figes` est
identique ; `formats/abi-jni` a 4 écarts, tous attendus : `abi_jni.txt` passe de
`157089d1…` à `6d86cb08…`, `fonctions_rust` et `declarations_kotlin` de 33 à 34, `sha256_noms`
change. Vérifié ligne à ligne (CALCUL, mêmes expressions régulières sur `b00b1bf` et sur la
tête) : aucune ligne retirée, deux lignes ajoutées, la fonction Rust
`Java_com_vorqalux_receiver_core_NativeCore_nativeClassifyDelivered(…, name: JString<'l>, bytes:
JByteArray<'l>) -> JString<'l>` et sa déclaration Kotlin `nativeClassifyDelivered(name: String,
bytes: ByteArray): String`. Les 74 autres entrées de la référence sont absentes du relevé partiel
(comptées comme écarts par la comparaison, sans signification).

Le fichier de réponses de la fonction relu par les essais JVM de l'application
(`apps/android/app/src/test/resources/delivered-fixtures/classify.json`) est hors des motifs des
vecteurs figés : il n'entre pas dans `formats/vecteurs-figes`. `abi_minor` passe de 5 à 6 dans
la sortie de `nativeVersion` et dans l'objet `runtime` de `vqrx_engine_info_json` de l'interface
C (dont la version 3.0 ne change pas) ; aucune entrée relevée ne hache ces sorties, d'après la
lecture du script (non vérifié par un relevé complet).

**La référence archivée (`releve.json`, `releve.txt`) n'est PAS remplacée** : elle reste celle de
la révision `b798a67`. Le relevé partiel est archivé à côté (`releve_partiel_abi_jni_0019.json`
et `.txt`, empreinte `d79f6b4797e663a681e9f79244b19eee126d68f6920f6054a4d5b41c9e0d254e` pour ces
deux entrées). Le prochain relevé complet doit trouver, du fait de ce lot, exactement ces 4 écarts
de `formats/abi-jni` ; il deviendra alors la nouvelle référence.
