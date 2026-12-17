# Plan opérationnel de la comparaison des architectures multirésolution (ADR 0013)

Date : 2026-12-05, corrigé après les cinq relectures adverses du même jour (tours 1 à 5 ; table
des constats et de leur suite à la fin de l'ADR 0013) et simplifié par la décision D-j (toute
accumulation entre états, régime M1, est un axe d'étude hors critères : ADR, annexe A). Compagnon de
`docs/adr/0013-comparaison-des-architectures-multiresolution.md` (ADR 0013) : l'ADR fixe les
architectures, l'équité, les métriques, les critères K1 à K16 et KG et le registre des prédictions
D9 ; ce document dit **qui fait quoi, dans quels fichiers, avec quelles commandes, dans quelles
séances**. Rien n'y est exécuté ; aucune durée n'est une performance (les durées de développement et
de séance sont des HYPOTHÈSES de conduite) ; volumes : CALCUL sur la luminance 8 bits (largeur ×
hauteur octets par image ; × 1,5 avec la chrominance), images = ⌈secondes × cadence⌉ + 2 comme le
générateur de plan, Gio = 2³⁰ octets, Go = 10⁹ octets. Calculs refaits à la relecture :
`research/reports/data/architectures_plan/` (`volumes`, `famille_d1`, `tour2` à `tour5`, `.py` et
`.out` ; régénération par `commandes.txt` et la ligne d'usage de l'en-tête de chaque `tourN.py`)
(CALC).

Étiquettes : MESURE, REJEU, REJEU NON VALIDÉ, TEST, SIMULATION, CALCUL, NOT RUN, HYPOTHÈSE.

Pièces de conception hors dépôt (lecture) : `D:/dev/VORQALUX/work/q123/conception/` (trois
propositions `proposition_information.md`, `proposition_modulation.md`, `proposition_reel.md` ; note
de faisabilité `multi_rendement.md` et ses scripts).

## 0. Ce qui est figé, ce qui ne l'est pas

- Figé par l'ADR 0013 (à committer avant toute analyse de C0) : huit architectures et leurs
  variantes, conventions de débit (NET D5 à ε = 10 % fixe, couche par couche ; débit de fichier),
  repère R* = 2 048,4 × GMI Kio/s (repère, jamais critère), régime M0 pour tout point jugé, même
  menu de codes des deux côtés de toute comparaison (ADR D2.5), règles E1 à E9, récepteurs R1 à
  R5, métriques M1 à M10, critères, prédictions P1 à P6, P10 à P20 (et P15b), protocole et critère
  du point G, de la G partielle et de G-bis. Non décidé : toute accumulation entre états (P7 à P9,
  émulation et révision au lot A16 ; ADR, annexe A).
- Fixé plus tard par une règle déjà écrite : **menu** (codes 0 à 6, plus 1/4 et 1/6 si le lot A3
  les construit et qu'ils passent son test), déclaré dans le rapport de A3 avant A4 ; **registre de
  G** (`registre_G.json` : menu, types et programme de 8-MR, mode faible retenu par K4 (R3, ou R2
  en branche (ii)), codes de FF1* et des ancres binaires 2, 3, 4, 8 px, taille et SHA-256 du
  fichier ; règle à une pose de l'ADR D2.8), produit de C0 par le lot A4 et committé avant tout
  code du lot A5 ; **registre de S2** (`rendements_S2.json` : menu, codes des couches de chaque
  candidat, des ancres et de FF1*, règle D2.7), produit de S1 par le lot A9 et committé avant S2 ;
  **registre de G-bis** (`registre_Gbis.json` : architecture désignée, ses codes repris de
  `rendements_S2.json`, taille et SHA-256 du fichier), committé après A10 et avant tout code du lot
  A5b ; aucun registre ne contient de programme d'accumulation ; branche de la porte P1 ; candidate
  de G-bis (K16) ; paramètres de simulateur (si K3) ; placement de Z-30 (anneau ou carte, après
  C0) ; effectif de S2 (K15) ; taille du fichier de G (t95, D10).
- Contrainte de calendrier : un autre lot (L8 puis L8c) modifie aujourd'hui `crates/ffi`,
  `apps/android`, `tools/` et `crates/fast` ; aucun lot de ce plan ne touche ces chemins avant leur
  clôture, sauf `crates/fast/labreplay` (outil hors workspace) sur autorisation donnée par délégation du
  propriétaire.

## 1. État des connaissances à ce jour

| Question | État | Étiquette | Source |
|---|---|---|---|
| Débit utile de FF1 en 4K | 977,8 à 1 990,5 Kio/s, fichiers reconstruits, quatre rafales (la plus rapide : F-r4, code 5 expérimental, tenue 6) | MESURE (décodage hors ligne) | `FF1_seanceB.md` |
| Information par cellule en 4K, avec l'égaliseur | 0,81 à 0,91 → 0,94 à 0,98 bit | REJEU | `FF1_bord_gauche.md` § 10 |
| Falaise de FF1 en 2560 × 1440, 1920 × 1080, 1280 × 720 | code 0 sans perte à ÷2 sans flou ajouté ; rien à flou 0,8 | REJEU NON VALIDÉ | `MULTIRECEPTEURS_preuves.md` § 4.2 |
| Flou réel des modes moins définis | inconnu | NOT RUN | - |
| Rejeu réduit fidèle à une capture directe | inconnu | NOT RUN | - |
| Synchronisation FF1 en 1280 × 720 | non rejouée à ÷3 ; marge géométrique 4,2 pixels capteur par bande | CALCUL | proposition « réel » § 1.2 |
| Haar sous contrainte de crête | 0,0 % de gain | CALCUL | `MULTIRECEPTEURS_preuves.md` § 6 |
| Piste (3) {1,3} au fort | −17 % (produit), −24 % (détecteur conjoint) | REJEU (champ i.i.d. conditionné) | `ARCHITECTURES_mesures_preliminaires.md` |
| Piste (3) au faible | ≈ binaire libre ; + 6 % au plus faible seulement | REJEU NON VALIDÉ | idem |
| Cellule minoritaire isolée | noire isolée fausse à 82,5 % au fort | REJEU | idem § 4 |
| Multi-rendement 8-MR, NET D5 de l'ADR D1 (ε = 10 % fixe) | garantir 100 / 250 / 500 Kio/s au faible ÷2 sans flou : programme de la règle D2.8 (type dense code 3 sans égaliseur, code 4 avec) D(R1) = 1 497,3 / 1 341,2 / 1 081,1 Kio/s sans égaliseur, 1 663,5 / 1 471,1 / 1 150,2 avec ; bornes au meilleur code a posteriori (hors D2.8) : coût 7,2 / 17,9 / 35,8 % sans égaliseur (7,7 / 19,3 / 38,6 % avec) ; rien à flou 0,8 | CALCUL sur REJEU NON VALIDÉ | CALC `tour2.out` § 3 et `famille_d1.out` (mêmes données que la note `multi_rendement.md`, dont les 10 à 34 % sont à ε adaptatif) |
| Accumulation entre états (8-CH, 8-IR, couches accumulées) | gains calculés sous indépendance des bruits ; un programme 8-IR vaut nominalement le partage du temps entre ses deux rendements ; axe d'étude hors critères (ADR, annexe A) | CALCUL + HYPOTHÈSE | proposition « information » § 2 ; CALC `tour3.out` § 2, `tour4.out` § 2 |
| Branche prédite de la porte P1 (K4) | flou 0 : (i), type robuste code 0 en R3 ; flou 0,8 : rien en R3 ; en R2, 1/4 admis si A3 le construit (branche (ii)), sinon (iii) | CALCUL sur REJEU NON VALIDÉ + HYPOTHÈSE | CALC `tour5.out` § 2 et § 3 (ADR P20) |
| Part stable du résidu | 83 à 89 % | REJEU | `CAPACITE_budget.md` § 2.2 |
| Modulations (3), (5), (6), (7), Haar optimisé, (8) | jamais affichées | NOT RUN | - |
| Chrominance sur le téléphone réel | jamais essayée | NOT RUN | `CAPACITE_budget.md` § 6 |
| Temps réel FF1 sur le S24+ bridé | tenu à 4 fils de front, marge × 1,25 à × 1,5 | TEST | `FF1_L8_banc_S24.md` |
| Énergie | non mesurée (impossible en charge) | NOT RUN | idem § 5 |
| Deux récepteurs sur une même émission | jamais tenté | NOT RUN | `MULTIRECEPTEURS_preuves.md` § 1 |
| 120 et 240 i/s en YUV | pas de session haute vitesse dans l'application | HYPOTHÈSE | proposition « réel » § 1.1 |

## 2. Règles de conduite (toutes séances)

- `df -h /d` avant chaque séance et avant chaque rapatriement. **Deux bornes des bruts locaux** :
  (i) **bruts gardés** (étapes en ÉCHEC copiées sur la machine de calcul par `vqremote.sh offload
  <étape> --include-failed`, qui ne supprime jamais leur brut local) **≤ 12 Go (11,18 Gio)** à la
  fermeture de chaque groupe ; (ii) à tout instant, bruts locaux ≤ bruts gardés + groupe en cours,
  reprises comprises (≤ 7,90 Gio par la règle de reprise ci-dessous) ≤ 11,18 + 7,90 = 19,08 Gio
  (20,48 Go) pour C0 (CALC `tour4.out` § 1). **Place
  exigée avant la première rafale : plus grosse étape de la séance + 2 Gio (marge exigée par
  `--finish`, `lab-run.sh` l. 763-770) + 12 Go (11,18 Gio, plafond des bruts gardés)** ; pour C0 :
  7,20 + 2 + 11,18 = **20,38 Gio** (CALC `tour2.out` § 5, `tour4.out` § 1). La plus grosse étape
  suffit, et non le plus gros groupe : `--finish` contrôle la place **étape par étape** (jeu de
  l'étape + 2 Gio, l. 763-770) et décharge chaque étape valide avant de rapatrier la suivante ;
  avant chaque rapatriement, les bruts locaux sont donc au plus les bruts gardés à la fermeture du
  groupe (≤ 11,18 Gio), et il reste 20,38 − 11,18 = 9,20 Gio libres, ce qu'exige la plus grosse
  étape (7,20 + 2). Si les bruts gardés dépassent ce plafond en cours de groupe, `--finish` peut
  refuser un rapatriement faute de place (code 1, jeu laissé sur le téléphone, rien de perdu) et la
  séance s'arrête au plus tard à `gardes` (§ 3.2). Relevé du 2026-12-05 : 22 984 400 Kio libres (`df -Pk /d`), soit 21,92 Gio
  (21 Gio arrondis par `lab-run.sh`) : suffisant, de 1,54 Gio seulement (sorties d'analyse et
  journaux comprises : HYPOTHÈSE qu'elles restent sous ce jeu) ; aucun autre travail n'écrit sur D:
  pendant la séance.
- **Déchargement réglé et éprouvé avant toute rafale (préalable de chaque séance : C0, S1, S2, C1,
  SC, ST, G, G-bis).** `--finish … --offload` appelle `vqremote.sh offload`, qui échoue en code 2
  sans `OFFLOAD_SSH` (`vqremote.py` l. 216-219) : `lab-run.sh` sort alors en code 2 et **garde le
  brut en local** (l. 497-505). Or le `session.env` de C0 ne contient que `SERIAL`, `EXPOSURE_US`,
  `DISPLAY_A` et `ISO`, `tools/env.sh` ne définit rien d'`OFFLOAD`, et aucune séance antérieure n'a
  de clé `OFFLOAD` (la séance B a déchargé à la main : `offload_manuel.json`). Sans ce préalable, C0
  aurait 13,2 Gio en local après G1 et G2 et s'arrêterait au plafond de 12 Go dès G2. Donc :
  (1) `bash $R --session "$VQLAB_SESSION" --set OFFLOAD_SSH=… --set 'OFFLOAD_DIR=~/…'` (valeurs
  données au moment de la séance, jamais dans le dépôt ni dans un rapport ; « ~ » entre apostrophes) ;
  (2) **essai réel** de la chaîne de déchargement avant l'arrivée de l'utilisateur (§ 3.2) ;
  (3) chaque groupe est fermé par `fin` (§ 3.2), qui rend 0 quand chaque étape du groupe est
  rapatriée, contrôlée et **soit déchargée** (étape valide : copie vérifiée, brut local supprimé),
  **soit copiée en ÉCHEC** (copie vérifiée, brut gardé en local) ; aucune rafale de plus tant que
  `fin` ne rend pas 0. **Étape en ÉCHEC** (contrôle `check_run.py` en ÉCHEC : cadrage raté,
  rafale écourtée, émetteur qui n'affichait pas…) : `lab-run.sh --finish … --offload` ne la
  décharge jamais (« étape non valide : brut ni déchargé ni supprimé », `lab-run.sh` l. 509-511 ;
  code de l'étape = celui du contrôle, l. 841-842, soit 1, `check_run.py` l. 537) et
  `vqremote.sh offload "$VQLAB_SESSION"` rend alors 8 (brut local sans copie vérifiée,
  `vqremote.py` l. 1689-1696 ; étape en ÉCHEC refusée sans `--include-failed`, l. 877-879).
  Conduite, écrite dans `fin` : `lab-run.sh --status "$VQLAB_SESSION"` (colonne « contrôle »)
  l'identifie ; `vqremote.sh offload --include-failed` (option l. 13 et 1574 ; sur l'étape, ou
  dans `fin` sur la séance, qui décharge du même coup les étapes valides) la copie
  et vérifie la copie des deux côtés en **gardant** le brut local (l. 894-895 et 1043-1046), écrit
  un `offload.json` vérifié, si bien que l'étape compte « local+déchargé » et non plus « local »
  (l. 1579-1604, 1620) : la séance redevient déchargeable en code 0, et `--finish … --offload` ne
  la reprend plus (`needs_work`, `lab-run.sh` l. 946), **sauf si elle reste « en attente »**
  (suppression sur le téléphone ou rejeu multires non faits, `sessiontool.py` l. 622-646 : voir
  le cas (b) ci-dessous) ; un **cadrage** en ÉCHEC voit en plus son
  `luma.raw` supprimé après cette copie (≈ 63 Mio, CALC `tour3.out` § 1 ; il ne sert qu'à la
  consigne) ; une **rafale** en ÉCHEC est refaite une fois avec `--suffix bis` (`lab-run.sh`
  l. 107 ; F-r1 : `--suffix c0-bis`). **Règle de reprise, cumulative** : les reprises d'un groupe,
  dans l'ordre de capture, entrent dans le groupe suivant tant que ce groupe plus **toutes** les
  reprises qu'il reçoit font ≤ 7,90 Gio (garde-fou de 8 Gio, 0,10 Gio laissé aux arrondis de la
  colonne `gib`) ; les reprises en trop forment **aussitôt**, avant le groupe suivant, un ou
  plusieurs groupes à elles seules, de ≤ 7,90 Gio chacun, dans l'ordre de capture ; les reprises
  du dernier groupe forment de tels groupes après lui (CALC `tour4.out` § 1 place chaque rafale
  seule et **chaque paire** de rafales en ÉCHEC d'un même groupe : plus gros groupe formé 7,66 Gio,
  G2 + A-d3). Un second ÉCHEC de la même étape la laisse en échec, publié (K14), sans troisième
  essai. **Étape non filmée** : une étape dont le dossier n'a pas de `run.json` (refus avant la
  capture, code 1 « lab-run : … » ; ou étape sautée par l'arrêt du groupe, § 3.2 `cap`). Le dossier
  seul ne prouve rien : `lab-run.sh` crée `<étape>/capture` (l. 1256) **avant** de lancer `lab-tx`
  (l. 1410-1439) et n'écrit `run.json` qu'au moment d'envoyer la capture (l. 1488) ; un `lab-tx`
  qui s'arrête au démarrage ou ne donne pas de signe d'affichage (`die`, l. 1437-1439) laisse donc
  un dossier sans `run.json`, que `--step` refuse ensuite (« existe déjà », l. 1158). Pour une
  étape `--ff1`, l'outil met lui-même le dossier de côté (`<étape>-avant-capture-HHMMSS`,
  `ff1_abort_before_capture`, l. 1360-1366). `reste` (§ 3.2) applique la même convention à toute
  étape du groupe sans `run.json` (dossier renommé `<étape>-avant-capture-HHMMSS`), la signale, et
  l'étape est reprise **avec la même commande que la première fois, suffixe d'origine compris**
  (F-r1-c0 : `cap F-r1 --suffix c0 --ff1 $F`), jamais avec « -bis », sous la même règle cumulative ; un second refus de la même
  étape arrête la séance. Les dossiers mis de côté n'ont ni `run.json`, ni contrôle, ni brut : ni
  `--finish`, ni `vqremote.sh` (étapes désignées par `run.json`, `vqremote.py` l. 671-688), ni
  `gardes`, `a_refaire` ou `sans_controle` ne les comptent. Le brut gardé compte dans la borne (i) ;
  **arrêt de la séance** si elle serait dépassée (deux rafales de 7,20 Gio en ÉCHEC : 14,40 >
  11,18 Gio), si `--include-failed` ne rend pas 0 (machine injoignable, place, vérification :
  codes 3 à 6 ; code 8 : voir le cas (a)), et sur tout autre code de `fin` (téléphone 20,
  rapatriement 21, suppression 22 ; capture « à vérifier » 26 : `--discard <étape>`, consigné dans
  `finish.json`, puis `fin` à nouveau et reprise de la rafale comme ci-dessus). Tout code de `cap`
  autre que 0, 1 et 23 (téléphone 20, HDR 25, garde-fou 27…) interrompt le groupe (`break`) : `fin`
  ferme ce qui a été filmé, puis les étapes non filmées sont reprises comme ci-dessus ; un code 27
  n'arrive pas sous la règle cumulative si le téléphone ne porte pas d'autre jeu, et sa répétition
  arrête la séance. Les bruts locaux ne dépassent donc jamais **un groupe, reprises comprises, plus
  les bruts gardés en ÉCHEC** (borne (ii)).
  **Cas (a), rafale du labo dont l'analyse échoue** (`A-m*`, `A-d*`, `A-a2`, cadrage : brut
  tronqué, ou `frame_count` de `meta.json` différent du nombre de lignes de `frames.jsonl`,
  `research/lab/crates/vq-lab-core/src/capture.rs` l. 127-132 et 158-161) : `vqlab analyze` échoue,
  `lab-run.sh` sort de `post_capture` avant `check_run.py` (l. 443-446), il n'y a donc **ni
  `check.json` ni verdict ÉCHEC**, et `vqremote.sh offload --include-failed` refuse l'étape
  (contrôle et analyse exigés quelle que soit l'option, `vqremote.py` l. 870-876 : code 8) ; aucun
  chemin outillé ne copie ce brut. C'est une rafale ratée, mais **ce cas arrête la séance** : `fin`
  le reconnaît (`analyse.log` présent, `check.json` absent) et le nomme avant tout autre essai.
  Conduite, sans nouvelle rafale : `lab-run.sh --check-only <étape>` (écrit
  `check.json`, verdict ÉCHEC « analyse : report.json absent », `check_run.py` l. 426-428) ; copie
  manuelle du dossier d'étape sur la machine de calcul, SHA-256 vérifiés des deux côtés et
  consignés dans `<étape>/copie_manuelle.json` (comme `offload_manuel.json` de la séance B) ; brut
  gardé en local, compté dans la borne (i). L'étape restant en attente pour `--finish` et
  inéligible pour `vqremote.sh`, la séance ne reprend pas avec les outils actuels : les étapes non
  filmées et la reprise `--suffix bis` vont à une séance suivante (pose neuve, déclarée), après
  un lot outil qui rend éligible à `--include-failed` une étape dont l'analyse a échoué (hors de
  ce plan, comme l'émetteur continu du § 5.6). Publié (K14).
  **Cas (b), étape en ÉCHEC encore en attente** après le premier `--finish` (suppression sur le
  téléphone non faite, dont le code 22 est masqué par le code 1 du contrôle, `lab-run.sh`
  l. 842-843 ; ou rejeu multires non fait) : le second `--finish` de `fin` la reprend et rend de
  nouveau 1. `fin` n'arrête alors la séance que si une étape encore en attente n'a pas à la fois
  un `check.json` en ÉCHEC et un `offload.json` vérifié, ou si son jeu n'est pas supprimé du
  téléphone (il compterait dans le garde-fou) : message « suppression sur le téléphone non faite
  (code 22 masqué par le code 1) », ou « rapatriement non fait », avec le nom de l'étape ; une
  étape en ÉCHEC copiée dont seul le rejeu multires manque est admise (publiée, K14).
- **Garde-fou du téléphone, règle unique** : avant toute rafale, les rafales non rapatriées encore sur
  le téléphone plus le volume prévu de la rafale ne dépassent pas **8 Gio** (garde-fou
  `--max-unpulled-gib` de `research/lab/tools/lab-run.sh`, 8 par défaut, refus en code 27 sinon ; il
  remplace l'ancienne règle « ≤ 10 Go filmés entre deux rapatriements », plus lâche que l'outil).
  Chaque séance est donc découpée d'avance en groupes de ≤ 8 Gio (volumes du plan), terminés par un
  `--finish` avant le groupe suivant. **Jamais de `--allow-unpulled`**, jamais de
  `--max-unpulled-gib` relevé. Au plus **7,2 Gio (7,7 Go) par capture** (taille de F-r1, tenue en
  séance B) ; au plus **12 Go de bruts gardés en local** (borne (i) ci-dessus).
- `--finish` prend un **chemin** : celui du dossier de séance (`"$VQLAB_SESSION"`) ou d'un dossier
  d'étape ; un mot comme « seance » n'est pas un chemin valide (`lab-run.sh` l. 953-956 : ni
  dossier, ni sous-dossier de la séance, refus « dossier introuvable »).
- Chaque brut est rapatrié (SHA-256 vérifié, `lab-run.sh --finish`), contrôlé, puis déchargé sur la
  machine de calcul (`--offload`, SHA-256 vérifié des deux côtés) avant suppression locale, étape
  par étape dans l'ordre de capture ; étape en ÉCHEC : copie vérifiée, brut gardé (conduite
  ci-dessus). Machine de calcul injoignable ou déchargement en échec : aucune rafale de plus
  (règle ci-dessus) ; arrêt de la séance en tout cas si les bruts gardés dépasseraient 12 Go.
- **Décodages FF1 hors ligne après la séance** (≈ 10 min par rafale 4K de 932 images, MESURE du lot
  L6 citée dans `lab-run.sh`), hors présence de l'utilisateur : brut rapatrié de la machine de calcul
  (`vqremote.sh fetch-raw`), `--finish <étape> --ff1-decode`, puis nouveau déchargement
  (`vqremote.sh offload <étape>`, qui supprime la copie locale après vérification).
- Rapatriement : 11 à 22 Mio/s (MESURE, `MULTIRECEPTEURS_preuves.md` § 7), compté dans la durée.
- HDR coupé et vérifié (`vorqalux-tx displays`) avant chaque rafale ; PC au repos (aucun lot lourd ni
  compilation pendant une rafale ; drapeau `PAUSE_SEANCE` des workflows).
- Une pose = une position du téléphone sur le support ; l'utilisateur ne touche pas le téléphone dans
  une pose ; tout changement de mode passe par le banc adb du poste de conduite.
- Présence de l'utilisateur visée : ≤ 1 h par séance, dont l'essentiel en début (pose, cadrage, HDR) et
  aux changements de pose.
- Machine locale : un seul travail lourd à la fois, `cargo -j 6 --offline`, `RAYON_NUM_THREADS=6` ;
  rejeux lourds de préférence sur la machine de calcul.
- Dans le dépôt : CSV, scripts de régénération, journaux, empreintes ; ni bruts, ni numéro de série,
  ni adresse, ni chemin personnel.

## 3. Première séance : C0, calage multi-modes (prête)

Dossier : `D:/dev/VORQALUX/work/lab/seanceC0-20261205/` (`session.env`, `plan_C0.tsv`, hors dépôt). Le
plan existant est repris tel quel ; les ajouts ci-dessous sont à porter à la préparation de la séance (ce
plan ne modifie pas le dossier de séance). Une seule pose pour toute la séance.

### 3.1 Étapes, volumes, groupes de rapatriement

Groupes de ≤ 8 Gio (colonne `gib` du plan, CALC `volumes.out`, qui montre aussi que les groupes 1, 2
et 3 de la version d'avant relecture, à 8,19 / 9,28 / 8,53 Gio, auraient été refusés en code 27).

| Groupe (Gio) | Étape | Mode | Contenu | Gio (plan) |
|---|---|---|---|---|
| - | cadrage | `--cadrage` (1920 × 1080, ≈ 1 s) | échelle 4K visée 1,00 à 1,05 ; capture rapatriée et supprimée aussitôt, non comptée par le garde-fou | ≈ 0,1 |
| G1 (6,29) | A-m1, A-m5, A-m3, A-m6 | R1, R2, R3, 1280 × 720 à 30 i/s | campagne multirécepteurs (P1, `binary_mix`, `bin-c4`, `bin-c8`), tenue 8 | 2,89 + 1,28 + 0,72 + 0,32 |
| G1 | A-d3, A-d6 | R3, 1280 × 720 à 30 i/s | campagne modulations (`bin-c1` à `bin-c8`, PAM, P0, P1, mélanges) | 0,75 + 0,33 |
| G2 (6,91) | A-d1, A-d5 | R1, R2 | modulations | 2,98 + 1,33 |
| G2 | F-m3 | R3 | FF1 code 1, tenue 8 | 1,80 |
| G2 | F-z6 | 1280 × 720 à 30 i/s | FF1 code 0, tenue 8 | 0,80 |
| G3 (7,20) | **F-r1 `--suffix c0`** (dossier F-r1-c0 ; rendu obligatoire) | R1 | FF1 code 1, tenue 8, `f24m.bin` : la 4K FF1 de la même pose, indispensable à K2 | 7,20 |
| G4 (7,20) | **F-r6** (ajout de la relecture, ligne de plan) | R1 | FF1 code 3, **tenue 6**, `f24m.bin` : 4K de la même pose et de la même tenue que F-t3 ; paire de la porte P1 (K4), FF1* du registre de G | 7,20 |
| G5 (7,20) | **F-t3** (ajout, ligne de plan), juste après F-r6 | R3 | FF1 code 0, **tenue 6** : paire de K4 ; effet de la cadence commune | 1,80 |
| G5 | F-z3 | R3 | FF1 code 0, tenue 8 | 1,80 |
| G5 | **F-z3b** (ajout, ligne de plan) | R4 1920 × 1080 à 60 i/s | FF1 code 0, tenue 8 (information seulement pour K4) | 3,60 |
| G6 (6,40) | F-m5, F-z5 | R2 | FF1 code 1 puis code 0, tenue 8 | 3,20 + 3,20 |
| G7 (2,57) | **F-z6b** (ajout, ligne de plan) | R5 1280 × 720 à 60 i/s | FF1 code 0, tenue 8 | 1,60 |
| G7 | **A-a2** (ajout, étape existante du plan) | 1920 × 1080 à 30 i/s, `chroma=true` | photométrie HDR inactif : aplats 33 sRGB, 17 linéaires, R, V, B seuls, PAM en 8 et 16 px ; **premier essai de la chrominance sur le téléphone réel** | 0,97 |

Totaux (CALCUL) : plan existant 21,40 Gio ; avec F-r1-c0 28,60 ; avec F-t3, F-z3b, F-z6b, A-a2
36,57 ; avec F-r6 **43,77 Gio (47,0 Go)**. Le plus gros groupe du plan fait 7,20 Gio (marge
0,80 Gio sous le garde-fou) ; avec des reprises, un groupe peut atteindre 7,90 Gio (règle
cumulative du § 2 ; 7,66 Gio au plus pour une ou deux rafales en ÉCHEC d'un même groupe, CALC
`tour4.out` § 1). Rapatriement total 34 à 68 min (43,77 Gio à 22 puis 11 Mio/s). Si le temps ou le disque
manque, couper dans l'ordre : F-z6b, F-z5, A-a2 (reporté en tête de C1) ; jamais F-r1-c0, F-r6, F-t3,
F-z3, F-z3b.

Lignes à ajouter à `plan_C0.tsv` à la préparation (même format que les lignes F-z, séparateur
tabulation ; `frames` = ⌈31 × cadence⌉ + 2 ; `gib` contrôlé par CALC) :

```
F-r6	2	ff1:code=3,hold=6,file=f24m.bin	A	3840x2160	30	-	S	false	31.0	-	932	7.20	1	1	séance C0, ajout ADR 0013 (relecture) : FF1 code 3 (2/3), tenue 6, f24m.bin, filmé en 3840×2160 à 30 i/s : 4K de la même pose et de la même tenue que F-t3 (paire de la porte P1)
F-t3	2	ff1:code=0,hold=6,file=f24m.bin	A	1920x1080	30	-	S	false	31.0	-	932	1.80	1	1	séance C0, ajout ADR 0013 : FF1 code 0 (1/3), tenue 6, f24m.bin, filmé en 1920×1080 à 30 i/s (R3 à la tenue de la comparaison ; paire de F-r6)
F-z3b	2	ff1:code=0,hold=8,file=f24m.bin	A	1920x1080	60	-	S	false	31.0	-	1862	3.60	1	1	séance C0, ajout ADR 0013 : FF1 code 0 (1/3), tenue 8, f24m.bin, filmé en 1920×1080 à 60 i/s (R4)
F-z6b	2	ff1:code=0,hold=8,file=f24m.bin	A	1280x720	60	-	S	false	31.0	-	1862	1.60	1	1	séance C0, ajout ADR 0013 : FF1 code 0 (1/3), tenue 8, f24m.bin, filmé en 1280×720 à 60 i/s (R5)
```

### 3.2 Commandes (poste de conduite, Git Bash)

Préalable, **avant l'arrivée de l'utilisateur** (aucune rafale ; § 2) :

```sh
cd /d/dev/VORQALUX/VORQALUX_V3 && source tools/env.sh
export VQ_PLAN=D:/dev/VORQALUX/work/lab/seanceC0-20261205/plan_C0.tsv
export VQLAB_SESSION=D:/dev/VORQALUX/work/lab/seanceC0-20261205
F=D:/dev/VORQALUX/work/ff1/seanceB/f24m.bin
R=research/lab/tools/lab-run.sh
VQR=research/lab/tools/remote/vqremote.sh
# (1) déchargement réglé dans le session.env de C0 (valeurs données au moment de la séance, jamais dans le
#     dépôt ; remplacer les <…>, refusés tels quels par --set)
bash $R --session "$VQLAB_SESSION" --set OFFLOAD_SSH="<commande ssh>" --set 'OFFLOAD_DIR=~/<dossier>'
grep -c '^OFFLOAD_\(SSH\|DIR\)=' "$VQLAB_SESSION/session.env"             # 2 attendu
# (2) essai réel de la chaîne sur un petit jeu déjà analysé et contrôlé (cadrage de la séance B :
#     luma.raw de 63 Mio conforme à meta.json, analyse présente, verdict ALERTE, donc éligible ;
#     aucun émetteur ne tourne), avec les réglages de C0 (--env) :
#     déchargement (brut local supprimé après vérification), rapatriement vérifié, redéchargement
CADB=D:/dev/VORQALUX/work/lab/seanceB-20261204/A-reglage-cadrage-150154
E="$VQLAB_SESSION/session.env"
bash $VQR offload "$CADB" --env "$E" && bash $VQR fetch-raw "$CADB" --env "$E" \
  && bash $VQR offload "$CADB" --env "$E" && echo "CHAÎNE DE DÉCHARGEMENT : OK"
df -Pk /d | awk 'NR == 2 { printf "%.2f Gio libres (20,38 exigés)\n", $4 / 1048576 }'
```

Tout code non nul, « OK » absent ou moins de 20,38 Gio libres : la séance ne commence pas (rien
n'est filmé). Séance (l'utilisateur présent) :

```sh
ECH='"verdict": "ÉCHEC"'                # verdict d'échec de check.json (json.dump, ensure_ascii=False)
STT() { python -I -B -X utf8 research/lab/tools/seance1/sessiontool.py "$@" | tr -d '\r'; }   # lecture seule
cap() {   # une rafale ; 1 (rafale en échec, ou refus avant capture) et 23 (émetteur) : groupe
          # poursuivi, verdict au fin ; tout autre code (20, 25, 27…) interrompt le groupe (§ 2)
  local rc=0; bash $R --step "$@" --defer-pull || rc=$?
  case $rc in 0|1|23) return 0 ;; *) echo "GROUPE INTERROMPU : $1 en code $rc ; fin, puis reprises (§ 2)"; return 1 ;; esac
}
reste() {   # étapes du groupe sans run.json (refus avant capture, ou sautées) : reprises (§ 2)
  local s d n=""
  for s in "$@"; do
    d=$VQLAB_SESSION/$s
    [ -f "$d/run.json" ] && continue
    if [ -e "$d" ]; then   # dossier créé avant lab-tx, sans capture : mis de côté (convention de lab-run.sh)
      mv "$d" "$d-avant-capture-$(date +%H%M%S)" || { echo "ARRÊT : $s : dossier sans run.json non déplaçable"; return 1; }
    fi
    n="$n $s"
  done
  [ -z "$n" ] || echo "NON FILMÉES (reprises avec la commande d'origine, règle cumulative du § 2) :$n"
}
sans_controle() {   # cas (a) du § 2 : analyse en échec, aucun check.json ; rend 0 s'il y en a une
  local d t=1
  for d in "$VQLAB_SESSION"/*/; do
    d=${d%/}
    [ -f "$d/analyse.log" ] && [ ! -f "$d/check.json" ] && { t=0
      echo "ARRÊT : $(basename "$d") : analyse en échec (analyse.log), ni contrôle ni copie outillée (§ 2, cas (a))"; }
  done
  return $t
}
attente_admise() {   # cas (b) du § 2 : chaque étape encore en attente est-elle en ÉCHEC, copiée, téléphone vidé ?
  local d t=0
  for d in $(STT pending "$VQLAB_SESSION"); do
    if ! STT stages "$d" | grep -qx pulled; then
      echo "ARRÊT : $(basename "$d") : rapatriement non fait (--status)"; t=1
    elif ! STT stages "$d" | grep -qx phone_deleted; then
      echo "ARRÊT : $(basename "$d") : suppression sur le téléphone non faite (code 22 masqué par le code 1)"; t=1
    elif ! { grep -qsF "$ECH" "$d/check.json" && grep -qs '"verified": *true' "$d/offload.json"; }; then
      echo "ARRÊT : $(basename "$d") : en attente sans ÉCHEC copié (--status)"; t=1
    fi
  done
  return $t
}
gardes() {   # bruts gardés en local (étapes en ÉCHEC copiées) : borne (i) du § 2, 11,18 Gio
  du -cb "$VQLAB_SESSION"/*/capture/*/luma.raw "$VQLAB_SESSION"/*/capture/*/chroma.raw 2> /dev/null \
    | awk 'END { g = $1 / 2^30; printf "bruts gardés : %.2f Gio (plafond 11,18)\n", g; exit (g > 11.18) }'
}
a_refaire() {   # rafales en ÉCHEC sans reprise ; une reprise au plus (« -bis »), cadrages exclus
  local d
  for d in "$VQLAB_SESSION"/*/; do
    d=${d%/}; grep -qsF "$ECH" "$d/check.json" || continue
    case $d in
      *-cadrage-*) ;;
      *-bis) echo "$(basename "$d") : second ÉCHEC, publié en échec (K14), sans troisième essai" >&2 ;;
      *) [ -d "$d-bis" ] || basename "$d" ;;
    esac
  done
}
fin() {   # ferme un groupe : rapatrie, contrôle, DÉCHARGE, ou copie l'ÉCHEC ; aucun décodage
  local rc=0 d
  df -h /d
  bash $R --finish "$VQLAB_SESSION" --offload || rc=$?
  if [ "$rc" = 1 ]; then              # 1 : contrôle en ÉCHEC (ou erreur) d'au moins une étape
    bash $R --status "$VQLAB_SESSION"                               # colonne « contrôle »
    sans_controle && return 1                                       # cas (a) : arrêt, cause nommée
    bash $VQR offload "$VQLAB_SESSION" --include-failed \
      || { echo "ARRÊT : copie vérifiée impossible (code $?, § 2)"; return 1; }
    for d in "$VQLAB_SESSION"/*-cadrage-*/; do                      # cadrage en ÉCHEC, copié
      d=${d%/}
      grep -qsF "$ECH" "$d/check.json" && grep -qs '"verified": *true' "$d/offload.json" \
        && rm -f "$d"/capture/*/luma.raw "$d"/capture/*/chroma.raw
    done
    rc=0; bash $R --finish "$VQLAB_SESSION" --offload || rc=$?     # le reste du groupe
    if [ "$rc" = 1 ]; then                                          # cas (b) : ÉCHEC encore en attente
      sans_controle && return 1
      attente_admise && rc=0
    fi
  fi
  [ "$rc" = 0 ] || { echo "ARRÊT : --finish --offload en code $rc (§ 2 ; 26 : --discard <étape>, puis fin)"; return 1; }
  bash $VQR offload "$VQLAB_SESSION" --include-failed \
    || { echo "ARRÊT : un brut reste en local sans copie vérifiée (§ 2)"; return 1; }
  gardes || { echo "ARRÊT : bruts gardés au-delà de 12 Go (§ 2)"; return 1; }
  local todo; todo=$(a_refaire)
  [ -z "$todo" ] || echo "À REFAIRE (--suffix bis, une fois, § 2) : $(echo $todo)"
  return 0
}
bash $R --cadrage --play                                              # consigne « bon » attendue
sans_controle && exit 1                                               # cadrage sans analyse : cas (a)
# G1 (6,29 Gio)
for s in A-m1 A-m5 A-m3 A-m6 A-d3 A-d6; do cap $s --play || break; done
fin || exit 1; reste A-m1 A-m5 A-m3 A-m6 A-d3 A-d6 || exit 1
# G2 (6,91 Gio)
ok=1; for s in A-d1 A-d5; do cap $s --play || { ok=0; break; }; done
[ $ok = 1 ] && for s in F-m3 F-z6; do cap $s --ff1 $F || break; done
fin || exit 1; reste A-d1 A-d5 F-m3 F-z6 || exit 1
# G3 (7,20 Gio)
cap F-r1 --suffix c0 --ff1 $F
fin || exit 1; reste F-r1-c0 || exit 1
# G4 (7,20 Gio) puis G5 (7,20 Gio) : F-t3 en tête de G5, paire de K4
cap F-r6 --ff1 $F
fin || exit 1; reste F-r6 || exit 1
for s in F-t3 F-z3 F-z3b; do cap $s --ff1 $F || break; done
fin || exit 1; reste F-t3 F-z3 F-z3b || exit 1
# G6 (6,40 Gio)
for s in F-m5 F-z5; do cap $s --ff1 $F || break; done
fin || exit 1; reste F-m5 F-z5 || exit 1
# G7 (2,57 Gio)
cap F-z6b --ff1 $F && cap A-a2 --play
fin || exit 1; reste F-z6b A-a2 || exit 1
bash $R --status "$VQLAB_SESSION"            # chaque étape « déchargée », ou en ÉCHEC copiée
```

Reprise d'une rafale en ÉCHEC, quand `fin` l'annonce (« À REFAIRE »), et d'une étape non filmée,
quand `reste` l'annonce (« NON FILMÉES ») : **règle cumulative du § 2** (le groupe suivant plus
toutes les reprises qu'il reçoit ≤ 7,90 Gio, dans l'ordre de capture ; les reprises en trop
aussitôt, avant lui, en groupes à elles seules de ≤ 7,90 Gio ; placement de chaque rafale seule
et de chaque paire : CALC `tour4.out` § 1). Exemples : `cap F-t3 --suffix bis --ff1 $F; fin ||
exit 1` (F-t3 ne tient pas dans G6 : 6,40 + 1,80 = 8,20 Gio) ; `cap F-r1 --suffix c0-bis --ff1 $F`
pour F-r1-c0 ; A-m3 et A-d3 toutes deux en ÉCHEC : `cap A-d3 --suffix bis --play; fin || exit 1`
aussitôt, puis `cap A-m3 --suffix bis --play` ajoutée à G2 (6,91 + 0,72 = 7,63 Gio) ; F-m5 et
F-z5 toutes deux en ÉCHEC : `cap F-z5 --suffix bis --ff1 $F; fin || exit 1` aussitôt, puis F-m5
« -bis » ajoutée à G7 (2,57 + 3,20 = 5,77 Gio) ; une étape non filmée se reprend avec sa commande d'origine (suffixe d'origine compris)
(`cap A-m3 --play`). Après chaque groupe de reprises, `fin` puis `reste` sur ses étapes, comme
ci-dessus. `a_refaire` ne cite plus une étape dès que son dossier « -bis » existe. Le contrôle final
de `fin` passe `--include-failed` à l'échelle de la séance : sans cette option, une étape en ÉCHEC
n'est sautée que si la séance compte plusieurs dossiers d'étape (`vqremote.py` l. 1682-1683) ; avec
elle, le code 0 signifie « chaque brut local a une copie vérifiée » (l. 1689-1696, bruts déjà
copiés seulement revérifiés, l. 949-952). Une reprise de F-r6 ou de F-t3 reste
dans la même pose (une seule pose pour la séance) : la paire de K4 est alors déclarée « non
consécutive », avec l'écart en minutes. Une reprise prend place dans la durée (§ 3.3) et, si le temps
manque, l'ordre de coupe du § 3.1 s'applique aux reprises comme aux étapes.

(`exit 1` : à lire « s'arrêter là » si les lignes sont tapées une à une.) Après la séance, hors
présence de l'utilisateur (décodages FF1 hors ligne, un brut local à la fois ; F-m3 d'abord, et
son `decode.json` relu avant de lancer la suite ; chaque étape FF1 **valide**, reprises « -bis »
comprises ; une étape en ÉCHEC n'est pas décodée ici, son contrôle et sa copie sont publiés, K14) :

```sh
for d in "$VQLAB_SESSION"/F-*/; do
  d=${d%/}
  [ -f "$d/run.json" ] || continue                                        # mis de côté avant capture
  grep -qF '"verdict": "ÉCHEC"' "$d/check.json" && { echo "$(basename "$d") : ÉCHEC, non décodée"; continue; }
  [ -f "$d/decode.json" ] && continue                                     # déjà décodée
  bash $VQR fetch-raw "$d" \
    && bash $R --finish "$d" --ff1-decode \
    && test -f "$d/decode.json" \
    && bash $VQR offload "$d" || { echo "ARRÊT sur $(basename "$d")"; break; }
done
```

(L'ordre alphabétique des dossiers ne met pas F-m3 en tête : lancer d'abord la boucle avec
`"$VQLAB_SESSION"/F-m3/` seul, relire son `decode.json`, puis la boucle entière, qui saute les
étapes déjà décodées ; `decode.json` n'est de toute façon jamais refait, `lab-run.sh` l. 65-75.)
Un code 1 rendu par `cap` **avant** la capture (message « lab-run : … » : plan, ISO, place, ou
`lab-tx` arrêté au démarrage), comme une étape sautée par le `break` d'un groupe interrompu, n'est
pas une rafale en ÉCHEC et ne laisse aucun `run.json` : `reste`, appelée après chaque `fin` avec
les étapes du groupe, met de côté le dossier éventuel (`<étape>-avant-capture-HHMMSS`, § 2), la
signale (« NON FILMÉES »), et l'étape est filmée comme une reprise, avec sa commande d'origine, sous la règle
cumulative du § 2 ; la liste finale de `--status` est encore comparée aux
étapes du § 3.1. La boucle de décodage ci-dessus saute les dossiers sans `run.json`.

Aucune option ne relève ni ne contourne le garde-fou. `--finish … --dry-run` sort avant
`finish_step` et `ff1_decode` (`lab-run.sh` l. 997) et ne vérifie rien ; la chaîne est éprouvée par
: (a) l'essai réel du préalable (2), qui exerce `offload`, `fetch-raw` et le redéchargement avec les
réglages de C0 (un essai sur une étape FF1 d'une séance antérieure est impossible, aucune n'ayant
d'`offload.json` : `fetch-raw` la refuserait en code 8, `vqremote.py` l. 1088-1092) ; (b) pour le
décodage, la lecture de
`lab-run.sh` : `--finish <étape>` sur une étape dont le jeu est déjà supprimé du téléphone saute le
rapatriement et la suppression (l. 744-748 et 803-805), puis `post_capture 1` appelle `ff1_decode`
avant le contrôle (l. 476-478), qui décode si `luma.raw` est local et écrit `decode.json`
(l. 522-601) ; (c) le premier passage réel de la boucle, sur F-m3, s'arrête au premier échec.

### 3.3 Rôle de l'utilisateur et durée

Poser le téléphone sur le support en paysage, vérifier au poste de conduite que le HDR est coupé,
suivre la consigne de cadrage, **ne plus toucher le téléphone jusqu'à la fin** (une seule pose), le
rebrancher si la liaison décroche. Présence active ≈ 15 min. Séance ≈ 2 h 30 à 3 h 30 : 19 rafales
(G1 6 + G2 4 + G3 1 + G4 1 + G5 3 + G6 2 + G7 2, CALC `tour2.out` § 5) et le cadrage, sept
rapatriements (34 à 68 min au total, CALC), contrôles, analyses du labo et décharges (HYPOTHÈSE de
conduite), **plus les reprises éventuelles** d'étapes en ÉCHEC ou non filmées (une au plus par
étape, dans le groupe suivant ou en groupes de reprises, chacun avec son rapatriement et sa copie ;
nombre inconnu d'avance, non compté) ; le préalable de déchargement (§ 3.2) se fait avant, sans l'utilisateur. Les décodages
FF1 ne sont **pas** dans cette durée : dix rafales après la séance, ≤ 1 h 40 de décodage si aucune ne coûte plus qu'une rafale 4K de 932 images
(HYPOTHÈSE), plus les rapatriements depuis la machine de calcul (durée non mesurée).

### 3.4 Ce que C0 doit trancher

| Question | Données | Analyse (lot A2, A4) | Critère, prédiction |
|---|---|---|---|
| Position physique de la falaise par code et par mode | F-r1-c0, F-r6, F-m5, F-z5, F-m3, F-z3, F-t3, F-z3b, F-z6, F-z6b | rejeu en coset des codes 0 à 6 (+ 1/4, 1/6 dès A3) sur chaque capture | K1 ; P1, P2 |
| Information par cellule par mode, avec et sans égaliseur | idem | `ff1-run`, `ff1-edge` (et `fast-decode --neighbor-eq` si L8c est livré) | P3, P18 ; repère R* recalculé |
| Le rejeu réduit tient-il lieu de capture directe ? | F-r1-c0 ÷1,5, ÷2, ÷3 contre F-m5 / F-z5, F-m3 / F-z3, F-z6 ; F-r6 ÷2 contre F-t3 ; A-m1, A-d1 ÷r contre A-m*, A-d* | flou du rejeu choisi sur A-m et A-d, vérifié sur F-m, F-z, F-t | K2 |
| Porte P1 : branche (i), (ii) ou (iii) | **paire F-r6 / F-t3** (même pose, tenue 6) ; F-z5, F-m5 (R2, tenue 8) pour la branche (ii) ; F-z3b en information | rejeu de 8-MR au menu déclaré (A3), estimations ponctuelles, marge écrite, t95 | K4 (lot A4) ; registre de G (D2.8) ; P6, P20 |
| Synchronisation, bandeaux et états en R5 et à 60 i/s | F-z6, F-z6b, F-z3b | images verrouillées, bandeaux lus, états identifiés, cadence | condition pour garder R4, R5 comme récepteurs de référence |
| Effet de la tenue 6 | F-t3 contre F-z3 (R3) ; F-r6 contre F-r1-c0 (R1, codes différents : en coset) | pertes par code, états vus en entier | E2 : falaise à tenue 6 pour le programme de G |
| Effet de 60 i/s en 1080p | F-z3b contre F-z3 | idem | information (R3 reste le mode faible de G) |
| Champ de vue de chaque mode | toutes | échelle et position par homographie | M3 ; recadrage du traitement d'image décelé ou non |
| Carte du flou 8 × 5 | F-r1-c0, F-r6 | `ff1-edge` : pourtour (22 zones) contre intérieur (18 zones) | choix anneau ou carte pour Z-30 (ADR D3 (4)), écrit avant S1 |
| Rapport 2 px / 4 px au faible | A-d3, A-m3 (`bin-c2`, `bin-c4`) | information par unité de surface | K12 (a) ; P4 |
| Chrominance exploitable | A-a2 | `chroma.raw` présent, plans U, V verrouillables, aplats R, V, B séparés | K13 (6) |
| Haar et `binary_mix` par défaut en capture directe | A-m*, A-d* | `multirecepteurs.py --nature MESURE` | rappel de MR § 7.3 ; données pour K3 |
| G-0 possible ? | F-m5, F-z5 | un code avec R1 < 0,1 % et un mode entre 20 et 80 % de pertes | D10 (prédit : non en R3) |

## 4. Lots

### A0 : Enregistrement (0,5 jour)

- Fichiers : `docs/adr/0013-comparaison-des-architectures-multiresolution.md`, ce plan,
  `research/reports/data/architectures_plan/`.
- Action : relecture adverse, commit par chemins précis avant toute analyse de C0 ; mention dans
  `STATUS.md`.
- Critère : commit antérieur au premier fichier d'analyse de C0.

### A1 : Séance C0 (MESURE)

§ 3. Sorties hors dépôt : dossiers d'étape de la séance ; dans le dépôt (lot A2) : CSV et journaux.
Critères : aucune rafale refusée par le garde-fou, aucun `--allow-unpulled`, chaque groupe fermé
par `fin` en code 0 (étapes déchargées, ou en ÉCHEC copiées avec `--include-failed` et reprises une
fois sous la règle cumulative du § 2), étapes sans `run.json` mises de côté et reprises (`reste`), bruts gardés
≤ 12 Go, bruts locaux ≤ 19,08 Gio, décodages FF1 après la séance ; étapes en ÉCHEC, reprises et
arrêt éventuel du cas (a) publiés (K14).

### A2 : Analyse de C0 (REJEU, 2 à 4 jours)

- Fichiers à créer : `research/reports/C0_calage.md` ; `research/reports/data/c0_calage/` (scripts
  `falaise_directe.sh` adapté de `research/reports/data/multirecepteurs/falaise_ff1_codes.sh` pour des
  captures directes, `validation_rejeu.py` pour K2, `tableau.py` qui régénère tous les nombres,
  `SHA256SUMS` des bruts déchargés).
- Commandes types : `ff1-labreplay ff1-run --capture <jeu> --file f24m.bin --txlog <étape>/tx_log.jsonl
  --out <rép.> --codes ff1` sur chaque capture FF1 ; `ff1-labreplay ff1-edge` (mêmes options) pour
  l'égaliseur et la carte 8 × 5 ; `vqlab downscale` de F-r1-c0, de F-r6 et de A-m1 / A-d1 aux
  facteurs des modes ; `research/lab/tools/seance1/multirecepteurs.py --point … --nature "MESURE"` sur A-m*.
- Tests : identité du rejeu en coset du code affiché avec `fast-decode` (blocs et SHA-256), comme
  « RÉFÉRENCE COHÉRENTE » de MR § 4.2.
- Critères : K1, K2 publiés ; P1 à P4 et P18 confrontés ; synchronisation R4, R5 conclue (verrou ≥ 95 %
  des images et bandeau lu sur ≥ 95 % des états, sinon le mode est retiré des récepteurs de référence
  et la décision est écrite) ; repère R* recalculé ; choix anneau ou carte pour Z-30 écrit ; décision
  G-0 écrite.

### A3 : Outils de l'axe codage (REJEU, 3 à 6 jours ; `crates/fast/labreplay`, hors workspace)

- Fichiers à créer : `crates/fast/labreplay/src/ff1axe.rs` (sous-commandes `ff1-multirate`,
  `ff1-complete`), `crates/fast/labreplay/src/ff1onion.rs` (`ff1-onion` : ON-D4, ON-D9, ON-P4, flux u
  et d en coset, aux codes du registre ; **suite des blocs décodés état par état** au format commun
  de `ff1-complete` (`pose,etat,couche,blocs_emis,blocs_decodes`), pour le décodeur limité au flux
  u et pour le décodeur complet (u et d), sur les captures `bin-c2` de S1 et de S2 (R3 pour G-bis ;
  ancre toujours filmée : 122 500 bits u par état en ON-D9, 275 625 en ON-D4, CALC `tour3.out` § 3),
  poses numérotées dans l'ordre de la séance ; sans cette sortie, (5) ne peut pas être candidate de
  G-bis, ce qui est écrit), extension de `ff1blocs.rs` (variantes H3, G3, H4 conditionnées,
  **H4{2,6,10,14} à quatre classes** et **R8 de profondeur 3** conditionné niveau par niveau, biais
  déclaré dans la sortie) ; `crates/fast/labreplay/src/codes_bas.rs` (LDPC 1/4 et 1/6 construits
  comme `research/lab/crates/vq-lab-core/src/ldpc.rs`) ; tests `crates/fast/labreplay/tests/ff1_axe.rs`,
  `ff1_onion.rs`. À modifier : `main.rs` (enregistrement des sous-commandes).
- Émulation de 8-MR : combinaison exacte des pertes rejouées par code et par état, programme par
  programme, NET D5 de D1 (ε = 10 % fixe, chaque type couvert), jamais à ε adaptatif, au menu de
  l'ADR D2.5 (le même pour les deux types, FF1* et les ancres).
- `ff1-complete` : durée de complétion t95(X, F) (ADR D10), **seul outil de t95 pour G et pour
  G-bis**. Entrée : un CSV au format commun (une ligne par état et par couche ou type ; décodeur
  limité à la couche robuste, et toutes couches à côté), écrit par le rejeu d'une capture FF1
  directe (`ff1-multirate` : F-t3 pour G, F-z5 pour la G partielle), par `vqlab codes` du lot A6
  (captures R3 de S2 pour G-bis : (2), (3), (4), (7)) ou par `ff1-onion` (captures R3 de `bin-c2`
  de S2 : (5)). Prolongation par rééchantillonnage par blocs de 20 états : circulaire sur les états
  consécutifs d'une capture longue (F-t3 : 620 états, 31 blocs), **par poses entières** quand chaque
  pose n'a que 20 états d'une condition (S2 : poses concaténées dans l'ordre, un bloc par pose,
  tirage avec remise ; CALC `tour2.out` § 7) ; injection dans le carrousel et la fontaine (même
  logique que `vorqalux fast-logical`), départ uniforme, 1 000 tirages ; aussi pour G-R (N captures,
  récepteur persistant).
- Tests : à un seul code, CSV identiques octet pour octet à `ff1-run` ; codes 1/4 et 1/6 à ≤ 1 dB de
  la limite à 1 % d'erreur de bloc sur canal BI-AWGN synthétique (SIMULATION ; sinon retirés du
  menu) ; t95 d'un motif de pertes synthétique connu à ± 2 % de `vorqalux fast-logical`
  (SIMULATION), dans les deux modes de rééchantillonnage, et lecture d'un CSV d'exemple au format
  commun (TEST) ; décodeurs ON-D : aller-retour sans canal à 0 bit faux et bijection vérifiée sur les
  2^n motifs ; `ff1-onion` : suite de blocs d'un canal synthétique relue par `ff1-complete`,
  décisions du décodeur limité au flux u identiques à celles du décodeur complet sur u (TEST) ;
  `ff1-blocs` : sur canal synthétique propre, 2 bits de classe et l'arrangement entier retrouvés
  pour H4{2,6,10,14} (TEST).
- **Menu déclaré** (ADR D2.5) dans le rapport du lot : codes 0 à 6, plus 1/4 et 1/6 s'ils passent
  leur test ; committé avant A4.
- Commandes : `cargo test --release -j 6 --offline` dans `crates/fast/labreplay` ; rejeux sur la
  machine de calcul (F-r1 à F-r4 et captures de C0).
- Les émulateurs d'accumulation (`ff1-chase`, `ff1-ir`, famille compatible en rendement, `ff1-sr`)
  ne font pas partie de A3 : lot A16 (a), hors chemin critique.

### A4 : Porte P1 (1 jour)

- Fichiers : `research/reports/ARCHITECTURES_porte1.md`, `research/reports/data/architectures/porte1/`,
  `research/reports/data/architectures/registre_G.json` (et son SHA-256 dans le rapport).
- Contenu : menu déclaré en A3 ; registre de G par la règle à une pose (ADR D2.8 : perte ≤ 0,1 % et
  R / GMI ≤ 0,80 au mode cible), pour les deux types de 8-MR, FF1* **et les ancres binaires 2, 3, 4,
  8 px** en R1 (A-m1 / A-d1) et au mode faible (A-m3 / A-d3 en R3 ; A-m5 / A-d5 en R2 pour la
  branche (ii)), rejeu en coset ; points (D(R1) ; D(faible)) de 8-MR (tous programmes, programme de
  la règle de l'ADR D3 (8) marqué), sur la **paire F-r6 / F-t3** (et F-z5, F-m5 si la branche (ii)
  est examinée : tenue 8, écart déclaré, effet de la tenue lu sur F-t3 contre F-z3 et publié à
  côté), même fichier, NET D5 de D1, **estimations ponctuelles** (aucun intervalle par états
  présenté comme preuve) ; marge appliquée (× 1,2 au mode faible, × 1,05 en R1) ; t95(faible, F)
  pour 16, 24, 32 Mio et taille du fichier de G (ou G-R, ou « pas de G ») ; R4 et la séance B (F-r1
  à F-r4) en information ; **surcoût de la famille (8)** publié (S contre FF1* du registre de G,
  écart à l'enveloppe au même D(faible), ancres aux codes D2.8 du registre, tenue 8 de C0 déclarée ;
  enveloppe à tous les codes publiée comme borne seulement) ; application mot à mot de K4 et
  branche retenue ((i) G, (ii) G partielle, (iii) aucune G avec (8)) ; P6 et P20 confrontées ;
  **seuils de confirmation** que la session 1 devra atteindre, écrits d'avance dans la grandeur de
  K4 (NET D5, sans marge : D(faible) ≥ 100 et D(R1) ≥ 1 024 Kio/s).
- Critère : décision et registre committés avant tout code du lot A5.

### A5 : Lot produit du signal de G (8-MR ; après clôture de L8 et L8c ; lot de type L4, HYPOTHÈSE)

Seulement en branche (i) ou (ii) de K4.

- `apps/cli/src/fastdecode.rs` : `--resume` (rouvre le magasin `<out>/store` d'une capture
  précédente au lieu de le refuser, l. 705-714 aujourd'hui) pour G-R, rapport par type, `--types
  robuste` ; ADR : section « Révision » ajoutée à l'ADR 0012 (D1, D2, D4, D5, D10) avant le code ;
  jamais d'émetteur 8-CH, aucun code d'accumulation entre états.
- FF1-H (8-MR), d'après la note de faisabilité : `crates/fast/src/ff1/banner.rs` (`same_session`
  sans cellule ni code, drapeau bit 1), `geometry.rs` (deux géométries), `front.rs` et
  `receiver.rs` (pas de nouvelle époque sur changement de type), `decode.rs` (un décodeur par type,
  politique de saut), `crates/sched/src/fast.rs` (`FastCarousel` à plusieurs m, un tourniquet par
  type), `apps/desktop/src/fast_args.rs`, `fast_prod.rs`, `fast_log.rs` (programme, journal),
  `crates/fast/labreplay/src/ff1run.rs` ; tests `crates/fast/tests/` (sessions à types mêlés,
  hostile) ; codes 1/4 et 1/6 dans `crates/softfec` seulement s'ils sont au registre de G.
- Tests et critères : `cargo test --workspace -j 6 --offline` vert sans régression (référence du
  moment, 731 / 0 / 17 au lot L8) ; `vorqalux fast-logical` (SIMULATION) SHA-256 identique pour 16 et
  100 Mio, pertes 0, 1, 3 %, arrivée en cours d'émission, interruption puis reprise sur deux
  captures avec `--resume` (fragments persistés) ; décodeur limité aux états robustes qui
  reconstruit seul ; empreintes de décodage de F-r3 identiques (FF1 à un code inchangé) ; P0
  inchangé ; `cargo clippy` et `cargo fmt --check` propres.

### A5b : Lot produit de G-bis (après A10 et `registre_Gbis.json`, si K16 désigne une candidate)

Même structure que A5 pour l'architecture à couches désignée (émetteur à symboles nouveaux à toutes
les couches ; récepteur ; décodeur limité `_s0` ; `--resume` ; révision de l'ADR 0012), mêmes
critères. La faisabilité t95 de G-bis a été calculée avant la désignation (K16) par `ff1-complete`
(A3) sur la suite de blocs écrite par `vqlab codes` (A6) pour les captures R3 de S2, ou par
`ff1-onion` (A3) sur les captures R3 de `bin-c2` de S2 si la candidate est (5) ; pour (5), A5b
écrit aussi l'émetteur (inversion de polarité, ADR D3 (5)), que l'évaluation en coset n'exigeait
pas.

### A6 : Labo, modulations et codes (2 à 3 semaines, HYPOTHÈSE ; `research/lab/`)

- Fichiers à créer : `research/lab/crates/vq-lab-core/src/weight.rs` (`weight_class` : H2{1,3}, H3{2,7}, R4,
  témoin `fixed_arrangement`, `base_hold`, démappeurs (a) et (b), décodeurs `_s0`, `_s1`) ;
  `research/lab/campaigns/architectures/archi_v1.json` et `archi_v1_inverse.json` (§ 5.2).
- Fichiers à modifier : `modulation.rs` (enregistrement) ; `haar.rs` (une plage codée par étage,
  démappeur conjoint, seuil sur pilotes, points Haar-D1-E, Haar-D1-R, Haar-D2) ; `mixed.rs`
  (`placement: "ring"` et placement par carte du flou, `holds` par classe) ; `coded.rs` et
  `codebench.rs` (LDPC par classe dans `vqlab codes`, menu de l'ADR D2.5 dont 1/4 et 1/6 s'ils
  passent le test de A3 ; **suite des blocs décodés état par état**, par condition, au format
  commun de `ff1-complete`, pour le décodeur limité `_s0` et pour le décodeur complet, poses
  numérotées dans l'ordre de la séance) ; `research/lab/docs/MODULATIONS.md`, `CODES.md`, `FORMAT.md`
  (paramètres).
- Tests : aller-retour sans canal à 0 bit faux pour chaque variante et chaque profondeur ; vecteurs
  dorés des tables de mots (table H2{1,3} de l'ADR, rang colex H3{2,7}) ; identité des décisions
  `_sK` / complet ; suite de blocs d'une campagne simulée relue par `ff1-complete` (TEST) ;
  contraintes Δw ≥ 2 et classes symétriques refusées au contrôle si violées ; `vqlab validate` sur
  les nouvelles campagnes.
- Sans la suite de blocs : faisabilité de G-bis non calculable pour (2), (3), (4), (7), aucune
  d'elles désignée, ce qui est écrit (ADR K16) ; (5) dépend de la même sortie de `ff1-onion` (A3).
  Aucune émulation d'accumulation des couches : avec 20 états par condition et par pose, S1 et S2
  ne le permettent pas (ADR, annexe A).
- Commandes : `cd research/lab && CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/lab cargo test --workspace -j 6
  --offline` ; `vqlab validate research/lab/campaigns/architectures/archi_v1.json`.

### A7 : Simulateur et présélection (3 à 5 jours)

- Fichiers : `research/reports/ARCHITECTURES_simulation.md`, `research/reports/data/architectures/simulation/`.
- Contenu : calage par mode sur C0 au paramètre retenu (tableau publié), K3 ; si K3 tient, points
  Haar-D2 et Haar-D2-R5, option H3{2,7} optimisée, parts de (4) par la même procédure ; sinon
  paramètres par défaut de l'ADR ; placement de Z-30 (anneau, ou carte du flou de C0) figé.
- Critère : paramètres et placement de `archi_v1` figés et committés avant S1.

### A8 : Séance S1, sélection (MESURE), § 5.2

### A9 : Analyse de S1 (3 jours)

- Fichiers : `research/reports/ARCHITECTURES_S1.md` ; `research/reports/data/architectures/rendements_S2.json`
  (+ SHA-256 dans le rapport).
- Contenu : K5 à trois conditions (débit, opérations par cellule M5a, pente de flou M4a ; M5a publié
  pour toutes les variantes, retirées comprises ; (7a) et (7b) gardées, avec leurs jumeaux H2{1,3}
  et Z-25 gardés d'office en S2 comme témoins de K13 (7), quel que soit leur verdict K5) ; K8
  (fuite) ; menu (ADR D2.5) et codes par la règle D2.7 **des couches de chaque candidat, des ancres
  binaires (2, 3, 4, 8 px) aux modes R1, R3, R5, et de FF1***, inscrits dans le registre (aucun
  programme d'accumulation) ; bornes a posteriori à côté ; σ_d de la marge au seuil ; effectif de
  S2 (K15) ; confrontation de P10 à P17.
- Critère : registre committé avant S2.

### A10 : Séances S2, validation (MESURE) et analyse, § 5.3 ; rapport `research/reports/ARCHITECTURES_S2.md`

Critères K6, K7, K9, K12, K13 (7) (critère chiffré de l'ADR : au repos en R3 et en R5, à la main
en R3 seul), K16 et candidate de G-bis appliqués, tous en régime M0 ; faisabilité t95 de chaque
architecture à couches par `ff1-complete` sur la suite de blocs de A6 (et de `ff1-onion`, A3, pour
(5)) ; frontière M0 publiée ; `registre_Gbis.json` committé si une candidate est désignée.

### A11 : Chrominance (après A2 ; 1 à 2 semaines si K13 le permet)

- C1 d'abord (campagne de capacité Y/U/V de `CAPACITE_budget.md` § 9 : conditions `rgb` à 2 et 4 px,
  `bin-c2` témoin avec `chroma=true`) ; puis `research/lab/crates/vq-lab-core/src/lumachroma.rs` et
  `research/lab/campaigns/architectures/couleur_v1.json` ; séance SC.

### A12 : Cadences et zone (point E de la directive)

- Séance ST1 : rafales T5 (tenue 5) et T4a, T4b, T4c (tenue 4) de `CAPACITE_budget.md` § 9, M = 12
  filmé en R1 et en R5.
- Récepteurs, en rejeu (`crates/fast/labreplay`, après L8) : (a) décision sur l'état dominant, sur T5 ;
  (b) décodeur à deux prises (treillis à deux états par cellule, poids connus), sur T4a à T4c
  (`CAPACITE_budget.md` § 4, « semaines »). Critère de chacun : au moins 0,9 fois le gain
  d'information que `CAPACITE_budget.md` § 4 calcule pour ce récepteur sur les mêmes rafales ; sinon
  « non tenu », écrit.
- Séance ST2 : campagne (7c) à 30 états/s, **seulement si (b) tient son critère** ; sinon (7c) NOT RUN.

### A13 : Séance G (MESURE), § 5.6 ; A13b : Séance G-bis, § 5.7

### A14 : Complexité et énergie (TEST, MESURE)

- Fichiers : `crates/fast/devbench` (cas par finaliste, fort et faible séparés) après clôture de L8 ;
  journal `BatteryManager` (courant, tension, 1 Hz) dans l'application de capture du labo
  (`research/lab/android/app/src/main/java/com/vorqalux/lab/`, nouveau `BatteryLog.kt`), protocole M7 de l'ADR.
- Commandes : `research/tools/ff1_bench_phone.sh` étendu ; aucune installation sur le téléphone sans prévenir
  l'utilisateur.
- Critères : K10, M6 (mémoire de pointe) et M7 pour chaque finaliste.

### A15 : Rapport final

`research/reports/ARCHITECTURES_frontiere.md` : frontières en M0 par mode faible, ensemble non dominé
sur les sept axes, confrontation de P1 à P6 et P10 à P20, résultats négatifs, points de l'annexe A
de l'ADR publiés à part (« hors critères ») ; « Précisions » ajoutées à l'ADR 0013.

### A16 : Accumulation entre états, émulation, puis révision M1 de l'ADR (hors chemin critique)

- (a) Émulation (REJEU, publiée « à titre d'information, hors critères ») : `ff1-chase` (8-CH,
  v observations prises dans des états **et des positions** différents ; variante pessimiste à même
  position seulement si l'émetteur du labo réémet le même tour à l'identique, HYPOTHÈSE à vérifier
  dans `research/lab/docs/FORMAT.md` § 3), `ff1-ir` (famille compatible en rendement, mot mère 1/6, repli
  1/4 ; P = 2, 3, 4 ; T_P = 20 états), `ff1-sr` facultatif, accumulation du flux u de (5) dans
  `ff1-onion`, sur les captures FF1 longues : F-r6, F-t3, F-r1-c0, F-z3, F-z5, F-m5 de C0, F-r1 à
  F-r4 de la séance B, puis les captures R3 de G. Chaque point publie son programme, la fenêtre, le
  nombre de lots comptés et son équivalent en partage du temps au même menu (ADR, annexe A.2,
  A.3). Les couches robustes de (2), (3), (4), (7) ne sont pas émulées (20 états par condition et
  par pose en S1 et S2) : NOT RUN.
- (b) Révision de l'ADR 0013 après C0 et S1 : décide si M1 est ouvert, sur un critère écrit dans la
  révision avant toute donnée qui le jugera (ADR, annexe A.5). Fichiers : rapport
  `research/reports/ARCHITECTURES_accumulation.md`, section « Révision M1 » de l'ADR.
- Critère : rapport et révision committés avant toute séance qui jugerait un point M1 ; jusque-là,
  aucun programme d'accumulation dans un registre, aucun code produit d'accumulation.

## 5. Séances physiques suivantes

Toutes suivent le § 2 et les fonctions du § 3.2 : préalable de déchargement réglé et éprouvé avant
l'arrivée de l'utilisateur ; place sur D: ≥ plus grosse étape + 2 Gio + 12 Go ; groupes de ≤ 8 Gio
fermés par `fin` en code 0 (ÉCHEC copié, reprise unique sous la règle cumulative), suivis de
`reste` ; aucun `--allow-unpulled` ; décodages FF1 après la séance. En G, une capture faible en
ÉCHEC est reprise dans la même session d'émetteur (émetteur jamais touché), ce qui allonge la
session. Volumes : CALC `volumes.out`, `tour2.out` § 6 et `tour5.out` § 6.

### 5.1 G-0 (facultatif, fin de C0 ou séance courte)

Seulement si A2 trouve la zone partielle (D10) ; FF1 à un code, une session d'émetteur, R1 20 s
(≈ 4,6 Gio), rapatriement, puis le mode faible ≤ 120 s (≤ 6,96 Gio), rapatriement ; même préalable
outil que G (émetteur continu lancé à part, § 5.6) ; jugé par KG, publié comme répétition de
protocole s'il échoue.

### 5.2 S1, sélection (après A6 et A7)

- Campagne `archi_v1`, tenue 6, 20 états par condition, 15 conditions, tour de 15 s (CALCUL :
  15 × 20 / 20) :

  | N° | Étiquette | Architecture | Rôle |
  |---|---|---|---|
  | c01 | `bin-c2` | (1), (5) en coset, (8) en coset | ancre ; FF1* |
  | c02 | `bin-c3` | (1) | ancre |
  | c03 | `bin-c4` | (1) | ancre, extrémité robuste |
  | c04 | `bin-c8` | (1) | ancre pour R5 |
  | c05 | `haar-d1-e` | (2) | Δ 0,25, a 0,0833 |
  | c06 | `haar-d1-r` | (2) | Δ 0,40, a 0,0333 |
  | c07 | `haar-d2` | (2) | Δ 0,20, a₁ 0,06, a₂ 0,04 (ou point de A7) |
  | c08 | `wc-h2-13` | (3) | H2{1,3}, exemple de la directive |
  | c09 | `wc-h3-27` | (3) | H3{2,7} |
  | c10 | `wc-r4` | (3) | récursif, trois couches |
  | c11 | `wc-h2-13-fixe` | témoin | fuite de l'arrangement dans la base |
  | c12 | `mix-2-4-q25` | (4) | Z-25, placement R2 |
  | c13 | `mix-2-6-anneau-q30` (ou `mix-2-6-carte-q30`) | (4) | Z-30, placement figé en A7 |
  | c14 | `wc-h2-13-tenue4` | (7a) | base tenue 4 états |
  | c15 | `mix-2-4-q25-tenue4` | (7b) | classe 4 px tenue 4 états |

- Par pose, un tour à chaque mode, 16 s par rafale (tour + 1 s, comme le générateur de plan) : R1
  3,72 ; R2 1,65 ; R3 0,93 ; R4 1,86 ; R5 0,83 Gio, soit **8,99 Gio (9,66 Go)** (CALC) : au-delà du
  garde-fou d'un seul tenant. **Deux rapatriements par pose** : après R1 + R2 + R3 (6,31 Gio), puis
  après R4 + R5 (2,68 Gio) ; à l'ordre inverse (R5 d'abord), après R5 + R4 puis après R3 + R2 + R1.
  Rapatriement 7 à 14 min par pose. Ordre des conditions direct (`archi_v1`) aux poses impaires,
  inverse (`archi_v1_inverse`) aux poses paires.
- Étapes à générer dans le plan de S1 (`S1-R1` à `S1-R5`, répétition `--rep N` par pose), par pose :
  `for m in R1 R2 R3; do bash $R --step S1-$m --rep $N --play --defer-pull; done; fin` puis
  `for m in R4 R5; do …; done; fin`.
- 4 poses, 36,0 Gio (38,6 Go), une séance ; présence : pose et repose (≈ 5 min par pose), ≈ 1 h 15 au
  total (HYPOTHÈSE).

### 5.3 S2, validation (après A9)

- Conditions : **au moins 11**, gardées d'office : les quatre ancres binaires (FF1*), les trois
  points Haar (jamais retirés, K5), (7a) et (7b) **et leurs jumeaux non tenus H2{1,3} et Z-25**
  (témoins de K13 (7), ADR K5) ; plus les autres survivants de K5 (au plus les 15 de S1). Volume
  par pose aux cinq modes, tour + 1 s (CALC `tour2.out` § 6) :
  11 conditions 6,75 Gio (7,25 Go), 12 → 7,31, 13 → 7,87 Gio : **un rapatriement par pose jusqu'à
  13 conditions** ; 14 → 8,43 et 15 → 8,99 Gio : deux rapatriements par pose (R1 + R2 + R3, puis
  R4 + R5, comme S1). ≥ 8 poses (12 si K15) en deux séances : 54,0 à 71,9 Gio pour 8 poses, 81,0 à
  107,9 Gio pour 12.
- Robustesse, une pose chacune : défocalisation + 0,5 et + 1,0 dioptrie (`--focus`) en R1 et R3
  (6,99 Gio à 11 conditions, un rapatriement ; 9,31 Gio à 15, un rapatriement par dioptrie) ; pose
  lointaine (≈ 1,5 à 2 fois la distance) en R1 (2,80 à 3,72 Gio) ; rafale tenue à la main en R1 et
  R3 (3,50 à 4,65 Gio ; l'utilisateur tient le téléphone un tour + 1 s par mode, 12 à 16 s ;
  `--countdown` et « go » explicite, règle de `lab-run.sh`), juste après une pose sur support qui
  sert de référence D(support) (M4d). Elle sert aussi à juger (7a) et (7b), **en R3 seul**
  (ADR K13 (7) : rapport D(main) / D(support) de (7a) ou (7b) au moins 1,10 fois celui de son jumeau
  pour garder la variante ; le critère au repos porte sur R3 et R5 des poses sur support) ; le
  rapport en R1 est publié (M4d) sans effet sur K13.
- Présence : ≈ 1 h par séance.

### 5.4 C1 et SC, chrominance (après A2, si K13)

C1 : 3 × 10 s en 4K avec chrominance, 3,50 Gio par rafale (CALC) : rapatriement après les deux
premières (7,00 Gio), puis après la troisième. SC : campagne `couleur_v1` (`luma_chroma` 8 et 12 px,
`bin-c2` et `bin-c4` avec `chroma=true`), R1, R3, R5 avec chrominance, ≈ 3,3 Go par pose (un
rapatriement par pose), 4 poses.

### 5.5 ST, cadences et zone (point E)

ST1 : T5 (6,97 Gio, rapatriée seule), T4a, T4b, T4c (4,65 Gio chacune, un rapatriement après chacune :
deux font 9,30 Gio), M12 en R1 (4,65 Gio) et en R5 (20 s, 1,03 Gio), rapatriées ensemble. ST2 (après
le récepteur à deux prises, A12) : (7c) en R1, R4, R5 (≈ 4,3 Go par pose, un rapatriement par pose).

### 5.6 Séance G, ou G partielle (après A5)

- Préalables committés : décision P1 et registre de G (`registre_G.json` : menu, types et
  programme de 8-MR, mode faible, fichier de G et son SHA-256, taille par la règle t95 de D10),
  surcoût de la famille (8) publié, seuils de confirmation écrits (A4). Préalable de séance du § 2 :
  déchargement réglé et éprouvé ; place sur D: ≥ 6,96 + 2 + 11,18 = 20,14 Gio (plus grosse étape :
  la capture R3 de 120 s ; CALC `tour4.out` § 1 ; la G partielle, dont la plus grosse étape est la
  capture R1 de 29 s au plus, ≤ 6,74 Gio, exige moins).
- **Préalable outil** : l'émetteur de G est lancé **une fois** par session (`vorqalux-tx send …
  --loop --txlog …`) et n'est plus touché ; or `lab-run.sh --ff1` lance et arrête l'émetteur à chaque
  étape, ce qui violerait le point 1 de KG, et refuse aujourd'hui une étape FF1 sans `--ff1`
  (l. 1046 : « c'est lab-run.sh qui lance vorqalux-tx » ; `--simulate` y est aussi refusé). Un mode
  « émetteur continu lancé à part » (capture seule, journal de l'émetteur de la session rattaché à
  chaque étape, garde-fou inchangé) est donc à ajouter à `lab-run.sh` avant G (lot outil, hors de ce
  plan), vérifié par une répétition sans téléphone (`research/tools/ff1_croise.sh`) puis une séance à blanc.
- Par session (une pose) : lancement de l'émetteur (une fois) ; R1 25 à 29 s (5,8 à 6,7 Gio, soit 6,2
  à 7,2 Go), rapatriement ; R3 120 s (6,96 Gio, 7,47 Go ; en G partielle, R2 60 s : 6,19 Gio, 6,64 Go ;
  une capture R2 de 120 s ferait 12,37 Gio, CALC `tour5.out` § 6), rapatriement ; R1 10 s
  (2,33 Gio) et facultatif R5 60 s (3,09 Gio), rapatriement. Au plus 19,1 Gio (20,5 Go) par session,
  38,2 Gio (41,1 Go) pour deux sessions (CALC) ; rapatriement 15 à 30 min par session.
- **G-R** (si t95(R3, 16 Mio) est entre 110 et 330 s ; G partielle : t95(R2, 16 Mio) entre 50 et
  300 s) : N ≤ 3 captures R3 de 120 s (ou N ≤ 6 captures R2 de 60 s) consécutives de la même
  émission, un rapatriement après chacune (deux d'affilée dépasseraient le garde-fou), 5,4 à
  10,8 min (R3 ; 4,8 à 9,6 min en R2) de rapatriement entre deux captures, émetteur non touché, récepteur persistant (magasin
  de fragments, `--resume`).
- Session 2 : repose, émetteur relancé, ordre inversé (mode faible d'abord), **seulement après la
  confirmation de K4 par la session 1**, dans la grandeur de K4 : KG satisfait (G partielle : points
  1, 2, 4 et 5), et **NET D5** (ADR D1) calculés sur les captures de la session 1 (journal par type
  de `fast-decode`, ou rejeu aux codes du registre de G ; en G-R, sur les N captures) d'au moins
  100 Kio/s au mode faible et 1 024 Kio/s en R1, sans marge (A4). Le débit de fichier n'est pas
  confronté à ces seuils (KG point 4 seulement ; CALC `tour2.out` § 4). Décision écrite entre les
  deux sessions, à partir d'un décodage hors ligne de la session 1.
- Le téléphone n'est pas touché pendant ≈ 45 min par session ; présence active ≈ 10 min par session
  (HYPOTHÈSE).
- Décodage, après la séance (ou entre les sessions pour la confirmation) : `vorqalux fast-decode
  --expect-sha256 <empreinte>` sur chaque capture seule, à froid ; G-R : la suite des captures
  faibles avec `--resume` ; puis le décodeur limité aux états robustes sur la capture faible ;
  rapport KG point par point. Issue écrite **« G démontré hors ligne : un appareil (Galaxy S24+),
  deux modes de capture (3840 × 2160 et 1920 × 1080), en séquence, décodage hors ligne sur PC, sur
  une même émission, sans retour ni changement de profil »** (ou la forme G-R de l'ADR) ; en
  branche (ii), **« G partielle, non démonstrative »** avec 2560 × 1440 et le rapport de
  définitions 1,5 (ADR D10) ; jamais « validation finale ».
- G-2 (temps réel, seule « validation finale », DIR F) : même protocole, réception par l'application
  en R1 puis en R3, après portage du signal retenu dans `crates/ffi` et `apps/android` (lot à ouvrir
  après L8).

### 5.7 Séance G-bis (après A5b ; planifiée d'office)

Même protocole, mêmes préalables de séance et même critère KG que G, avec l'architecture à couches
désignée par K16 (ADR D10 : K8 à R3, D(R3) ≥ 100 Kio/s et D(R1) ≥ 1 024 Kio/s en NET D5, bornes
basses sur les poses de S2, faisabilité t95 par `ff1-complete` sur la suite de blocs de A6, ou de
`ff1-onion` (A3) pour (5) ; symboles nouveaux à toutes les couches, régime M0 ; ni K6 ni K10
exigés) ; son surcoût est publié et `registre_Gbis.json` committé avant le lot A5b. Session 2
seulement après la confirmation par la session 1 **dans la grandeur de K16** : KG satisfait et NET
D5 calculés sur les captures de la session 1 d'au moins 100 Kio/s en R3 et 1 024 Kio/s en R1
(estimations ponctuelles, sans marge) ; le débit de fichier ne sert qu'à KG point 4. Si aucune
architecture à couches ne remplit ces conditions, la séance n'a pas lieu et la raison est publiée
avec les chiffres.

## 6. Calendrier et chemin critique (HYPOTHÈSE de conduite)

```
C0 ─ A2 ─ A3 ─ A4 (porte P1 : branche (i), (ii) ou (iii)) ─ A5 (après L8, L8c) ─ G ou G partielle ─ G-2
       │    └─ A16 (a) émulation de l'accumulation (information) ─┐
       └─ A6 ─ A7 ─ S1 ─ A9 ───────────────────────────────────── A16 (b) révision M1 de l'ADR
                         └─ S2 ─ A10 ─ A5b ─ G-bis
                                  └─ A15
       └─ A11 (C1, SC)    └─ A12 (ST1, récepteurs, ST2)    └─ A14 (banc, énergie)
```

Ordre de grandeur : C0 cette semaine ; porte P1 une à deux semaines après C0 ; G (ou G partielle)
trois à cinq semaines après C0 (lot A5 compris), rien en branche (iii) ; révision M1 (A16 (b))
après S1, quatre à sept semaines après C0 ; S2 cinq à huit semaines après C0 ; G-bis deux à quatre
semaines après S2 (lot A5b compris).

## 7. Risques

| Risque | Effet | Parade écrite | Signal |
|---|---|---|---|
| Le flou réel ressemble au rejeu « flou 0,8 » | aucun code FF1 ne passe en R3 ; 8-MR sans type robuste en R3 | branche (ii) (G partielle en R2, 1/4 si A3 le construit) ou (iii) ; couches grossières de S1 ; G-bis | K1 en A2 ; P20 |
| Le rejeu réduit ne tient pas (K2) | présélection seulement sur captures directes ; plus de séances | S1 aux cinq modes de toute façon | A2 |
| R2 jugé à tenue 8 pour un signal à tenue 6 (branche (ii)) | type robuste admis à tort en R2 | effet de la tenue lu en R3 (F-t3 contre F-z3) et publié ; confirmation par la session 1 | A2, session 1 |
| Codes 1/4 et 1/6 non construits ou hors limite | menu réduit aux codes 0 à 6 ; branche (ii) inaccessible à flou 0,8 | menu déclaré en A3 avant A4, le même pour tous ; G-bis | tests A3 |
| Accumulation entre états jugée trop tôt | critères réglables, M1 non émulable sur S1 et S2 | hors critères (ADR, annexe A) ; émulation d'information A16 (a) ; révision A16 (b) après C0 et S1, sur un critère écrit alors | A16 |
| Faisabilité de G-bis non calculable | G-bis bloquée faute d'outil ; (5) exclue de fait | `vqlab codes` (A6) pour (2), (3), (4), (7) et `ff1-onion` (A3) pour (5) écrivent la suite de blocs par état (décodeur limité et complet) ; `ff1-complete` (A3) la lit ; rééchantillonnage par poses | tests A3, A6 |
| Étape en ÉCHEC (cadrage raté, rafale écourtée, émetteur absent) | `fin` en code 1, séance bloquée, brut gardé en local | conduite de `fin` (§ 2, § 3.2) : `--include-failed`, cadrage supprimé après copie, reprise `--suffix bis` une fois sous la règle cumulative (≤ 7,90 Gio par groupe, reprises comprises), étape encore en attente admise si copiée et téléphone vidé (cas (b)), bruts gardés ≤ 12 Go | code de `fin`, `--status`, sorties « À REFAIRE » de `fin` et « NON FILMÉES » de `reste` |
| Dossier d'étape créé sans capture (`lab-tx` arrêté au démarrage) | étape crue filmée ; `--step` la refuse ensuite (« existe déjà ») | `reste` teste `run.json`, met le dossier de côté (`<étape>-avant-capture-HHMMSS`) et fait reprendre l'étape sans suffixe | « NON FILMÉES » de `reste` |
| Confirmation de K4 lue dans une autre grandeur | G-R infirmée d'avance, session 2 impossible | confirmation en NET D5, seuils écrits en A4 ; débit de fichier pour KG point 4 seulement | session 1 de G |
| Marge de K4 mal choisie (décision sur une pose) | signal de G infirmé | confirmation par la session 1 ; porte rejugée sur deux poses | session 1 de G |
| Fichier de G trop gros pour le mode faible en une capture | G impossible en une capture | t95 et variante G-R (≤ 3 captures R3, ≤ 6 captures R2, récepteur persistant) | A4 |
| Mode réduit qui recadre le champ | échelles différentes des prévisions | échelle mesurée par homographie (M3) | A2 |
| Synchronisation perdue en R5 | R5 retiré des récepteurs de référence | décision écrite en A2 ; G sur R3 | F-z6, F-z6b |
| Chrominance inexploitable | (6) abandonnée sans développement | K13 | A-a2 |
| Lot produit plus long que prévu ou en conflit avec L8c | G retardé | A5 après clôture de L8 et L8c ; taille de L4 annoncée | - |
| `lab-run.sh --ff1` relance l'émetteur à chaque étape | point 1 de KG violé | mode « émetteur continu lancé à part » ajouté à `lab-run.sh` avant G (préalable outil, § 5.6) | répétition `research/tools/ff1_croise.sh`, séance à blanc |
| Rafale du labo dont l'analyse échoue (brut tronqué, `frames.jsonl` discordant) | ni contrôle ni copie outillée (`vqremote.sh` exige contrôle et analyse) : `fin` en arrêt, séance arrêtée | cas (a) du § 2 : arrêt nommé par `fin`, `--check-only`, copie manuelle vérifiée et consignée, reprise en séance suivante ; lot outil qui rend une telle étape éligible à `--include-failed` | message « analyse en échec » de `fin` |
| Disque (21,9 Gio libres le 2026-12-05, 20,38 exigés pour C0) et téléphone (écriture effondrée vers 10,7 Go d'affilée) | séance interrompue, images perdues | place exigée au § 2, garde-fou de 8 Gio, groupes du § 3.1 et du § 5, ordre de coupe de C0 | code 27, `df -h /d` |
| Déchargement non réglé ou en échec (`OFFLOAD_SSH` absent : code 2) | bruts gardés en local, `--finish` refuse le rapatriement suivant faute de place, rafales laissées sur le téléphone, garde-fou en code 27 : C0 arrêtée dès G2 | `--set OFFLOAD_*` et essai réel `offload` → `fetch-raw` → `offload` avant la séance ; `fin` en code 0 exigé avant chaque groupe (ÉCHEC copié, § 2) | code de sortie de `fin`, `--status` |
| Liaison adb qui décroche | rafale perdue | reprise sûre de `--finish` ; utilisateur prévenu | journaux |
| Bridage du téléphone pendant les longues séances | images perdues, pertes faussées | captures courtes, contrôle de couverture de `lab-run.sh` | `check.txt` |
| Biais d'auteur (thèse D0) | couches défavorisées | toutes filmées en S1 ; K5 jamais sur le seul débit ; même menu et mêmes règles de codes pour ancres et candidats ; G-bis d'office ; K12 de réfutation ; Haar et (3) défendus à leur meilleur | relecture adverse |
| Rendements figés sur une sélection courte | variante juste sous son seuil paraît nulle | marge au seuil publiée ; borne a posteriori publiée à côté, pour les ancres comme pour les candidats | A9 |
| Un seul appareil | « deux récepteurs » non démontré au sens fort | formulation imposée (KG) ; G+ NOT RUN déclaré | - |
| Énergie non mesurable avant A14 | axe vide sur la frontière | indicateur provisoire « secondes-cœur par Mio », dit tel quel | - |

## Révision après C0 : séance G à la main (2026-12-05)

Applique la « Révision après C0 (2026-12-05) » de l'ADR 0013, corrigée après relecture (décisions
D-k1 à D-k7, registre unique de la Rév. d, critère de G de la Rév. e). Remplace, pour la séance G :
§ 5.6 (téléphone sur support, deux sessions, confirmation par K4), la ligne « Une pose = une position
du téléphone sur le support » (§ 2, l. 204-205), § 3.3 (support, une seule pose) et, au § 6, la porte
P1 sur le chemin critique (désormais C0 → A5 paramétrable → G). G-R (récepteur persistant, § 5.6)
reste admise, en séance suivante. Volumes et durée de présence : CALC `apres_c0_seance.py` et `.out` ;
débits prédits et durées de capture : `apres_c0_registre.out` (§ 4, § 6). Corrections après
relecture : R-8.

### R-1 Préalables, sans l'utilisateur

1. **Lot A5 intégré** (ADR 0012, révision FF1-H) : `--program`, réception par type,
   `fast-decode --types exclude-densest`, `types.csv`. Tests en SIMULATION des programmes G-A et G-C du
   registre sur chaque récepteur de l'échelle (ADR 0012 § 6 bis) ; FF1 à un code inchangé (empreintes
   de F-r3).
2. **Outils** (lot outil, hors de ce plan) : (a) émetteur continu lancé une fois par émission, journal
   rattaché à chaque prise (§ 5.6) ; (b) cadrage dans le mode de la prise, fenêtre paramétrable
   (aujourd'hui `cadrage.py` vise 1,00 à 1,05, l. 56-57, et `lab-run.sh --cadrage` filme en
   1920 × 1080) ; (c) distance de chaque prise relevée (`--distance-cm`, `lab-run.sh` l. 262) ; (d)
   étape « programme » du plan de séance : colonne `campaign` de la forme
   `ff1h:program=c2:3x4+c2:2x3+c4:3x4+c8:0x5,hold=6,file=<fichier>`, le `+` devenant la virgule de
   `--program` ; (e) taille 640x360 admise par `--target-size` (`lab-run.sh` l. 318-319) ; (f) plage
   AE fixée à (30, 30) pour toutes les prises de G, et refus d'une cadence de capture inférieure à la
   cadence d'états (20 états/s à la tenue 6) : à 15 i/s, le battement caméra / états vaut 4 états,
   l'espacement de types rares (ADR 0012 § 7, tests).
3. **Registre figé** : `registre_G.json` (G-A et G-C ; fichiers aléatoires de 12 Mio et 512 Kio ;
   SHA-256 ; table T ; liste `--types` de la condition 5 ; configuration de décodage ; fonction de
   prédiction = `apres_c0_registre.py` à son SHA-256 ; planchers) committé ;
   fichiers copiés dans le dossier de séance. Aucune capture physique de FF1-H avant ce commit (D-k3).
4. **Place sur D:** : aucun déchargement pendant la séance (3,0 à 3,7 Mio/s, C0 § 1.2). Place exigée
   = volume filmé + 2 Gio : priorité 1, 16,97 Gio ; priorité ≤ 2, 20,91 Gio ; tout, 40,72 Gio (CALC).
   Relevé `df -Pk /d` avant la séance ; au-delà de la place libre, les prises de priorité 3 attendent
   un déplacement vérifié de bruts sur E: (accord de l'utilisateur).
5. HDR coupé et vérifié, PC au repos (`PAUSE_SEANCE`), téléphone vidé, `session.env` de la séance G
   (écran d'indice 0, comme C0), plan de séance avec les lignes de R-5.

### R-2 Déroulé (présence visée 45 à 60 min)

Ordre : émission G-C (toute l'échelle dans la même émission : P n'a de sens que sur une émission),
puis émission G-A, puis, si le temps le permet, les prises de priorité 3. GC-E4 ouvre la séance : elle
sert de porte d'interprétation pour E4 à E6 (taux de bandeaux lus et d'états typés par T, publiés ;
le front FF1 n'a jamais tourné en 720p). Le décodage ne peut pas se faire pendant la séance : le PC
émet (`PAUSE_SEANCE`). **Règle d'omission écrite d'avance** : si l'utilisateur annonce moins de 60 min
au début, les prises de priorité 2 de G-C sont omises et G-A suit GC-E3. Toutes les prises à la main ;
échelle visée 0,93 à 0,97 éq. 4K de près, 0,465 à 0,485 à double distance (D-k4). Volumes : luminance
8 bits, images = ⌈s × 30⌉ + 2 (CALC).

| Groupe | Étape | Émission, récepteur | Mode | Distance | s | Gio | Priorité |
|---|---|---|---|---|---|---|---|
| 1 | GC-E4 | G-C, E4 (porte d'interprétation) | 1280 × 720 | de près | 58 | 1,50 | 1 |
| 1 | GC-E1 | G-C, E1 | 3840 × 2160 | de près | 17 | 3,96 | 1 |
| 2 | GC-E3 | G-C, E3 | 1920 × 1080 | de près | 58 | 3,36 | 1 |
| 2 | GC-E5p | G-C, E5' | 640 × 360 | de près | 58 | 0,37 | 2 |
| 2 | GC-E5 | G-C, E5 | 1280 × 720 | double | 58 | 1,50 | 2 |
| 3 | GC-E2 | G-C, E2 | 2560 × 1440 | de près | 20 | 2,07 | 2 |
| 3 | GC-E6 | G-C, E6 (point négatif prédit) | 640 × 360 | double | 20 | 0,13 | 3 |
| 4 | GA-E1 | G-A, E1 | 3840 × 2160 | de près | 13 | 3,03 | 1 |
| 4 | GA-E3 | G-A, E3 | 1920 × 1080 | de près | 54 | 3,13 | 1 |
| 4 | GA-E4 | G-A, E4 (point négatif prédit) | 1280 × 720 | de près | 20 | 0,52 | 3 |
| 5 | GA-E1b, GA-E3b | G-A, seconde émission (réplication) | 4K, 1080p | de près | 13 / 54 | 6,16 | 3 |
| 6 | GT-r3, GT-t0 | FF1 code 3 (E1), code 0 (E3), 12 Mio : contrôle | 4K, 1080p | de près | 13 / 20 | 4,19 | 3 |
| 7, 8 | GC-E1b, GC-E3b ; GC-E4b | G-C, seconde émission (réplication) | 4K, 1080p ; 720p | de près | 17 / 58 ; 58 | 7,32 ; 1,50 | 3 |

Durées de capture (`apres_c0_registre.out` § 6, D-k6) : E1, au moins 1,25 F / D(E1) et 300 blocs du
type le plus rare (c8:0 de G-C : 16 s) ; E2, 1,25 F / D des types lus par E3 (monotonie en
résolution, HYPOTHÈSE), 20 s au moins ; E3 et au-delà, le type le plus robuste lu, SEUL (G-C : c8:0,
1,25 × 512 / 11,3 = 56,4 s ; G-A : c2:0, 52,2 s) ; point négatif prédit : 20 s. Groupes ≤ 7,90 Gio
(garde-fou de 8 Gio, règle cumulative du § 2). Étape GC-E5p : « p » pour E5' (une apostrophe n'entre
pas dans un nom d'étape).

Pour chaque prise :
1. l'utilisateur se place à la distance de la prise et tient le téléphone en paysage ;
2. cadrage dans le mode de la prise (outil (b) de R-1), consigne suivie, échelle relevée ;
3. capture de l'étape, émetteur continu (aucun `--ff1` : l'émetteur n'est pas relancé) ;
4. après le dernier pas du groupe : `fin` **sans** `--offload` (rapatriement vérifié, contrôle,
   téléphone vidé ; § 3.2), puis `reste` sur les étapes du groupe.

**Reprise.** Une prise en ÉCHEC au contrôle est refaite une fois (« -bis ») dans le groupe suivant,
sous la règle cumulative du § 2, dans la même émission si elle tourne encore. Sinon, la reprise se
fait dans une nouvelle émission déclarée, et l'autre mode du critère de G (E1 ou E3) est refilmé dans
cette émission (ADR 0013, Rév. e) ; pour G-C, une reprise dans une nouvelle émission n'entre pas dans
la plage de la première.

**Durée de présence** (`apres_c0_seance.out`). Modèle A, retenu pour les coupes : conduite mesurée
en C0, 40,8 min hors captures et rapatriements pour 11 prises (de 18 h 01 à 19 h 07), soit 3,71 min
par prise ; rapatriement aux débits mesurés de C0 (9,0 à 20,6 Mio/s ; 13,6 à 20,3 pour les prises
≥ 1 Gio ; 10,3, celui d'A-m6, pour les petites). Priorité 1 (5 prises, 14,97 Gio) : 34,5 à 40,7 min ;
priorité ≤ 2 (8 prises, 18,91 Gio) : 51,5 à 59,1 min ; tout (17 prises) : 106,5 à 122,2 min. Modèle B,
en information : dans un groupe de C0, 20 à 44 s entre la fin d'une capture et le début de la
suivante (médiane 25 s) ; les transitions de groupe ont coûté 22,2 et 13,3 min hors rapatriement, sans
cause écrite dans les pièces (lancement d'émetteur, cadrage, décisions). L'ancien modèle (0,5 à 1 min
de cadrage par prise, 1 min par émetteur) donnait 20,9 à 27,1 min pour la priorité 1 : il n'est pas
mesuré et n'est plus utilisé. Un écart à la baisse ne sera admis qu'avec les outils (a) et (b)
éprouvés et chiffrés sur une séance factice.

### R-3 Ce qui est coupé d'abord si le temps manque

1. groupes 7 et 8 (seconde émission de G-C) ;
2. groupe 6 (témoin FF1) : contrôle seulement ; NET*(E1) se lit par rejeu en coset des états de 2 px
   de GC-E1 et de GA-E1 (ADR 0013, D-k7) ;
3. groupe 5 (seconde émission de G-A) : « G non répliqué », écrit dans la conclusion ;
4. les points négatifs prédits : GA-E4, GC-E6 ;
5. GC-E2, puis GC-E5, puis GC-E5p (règle d'omission de R-2).

Jamais coupées : GC-E4, GC-E1, GC-E3, GA-E1, GA-E3. Si la séance s'arrête avant GA-E3, G n'est
jugeable que sur G-C, ce qui est écrit dans le rapport.

### R-4 Décodages et analyse, après la séance

- Déchargement vers la machine de calcul après le départ de l'utilisateur (3,0 à 3,7 Mio/s : 69 à
  85 min pour la priorité 1, 87 à 108 min pour la priorité ≤ 2, 179 à 220 min pour tout ; CALC),
  SHA-256 vérifiés des deux côtés.
- Chaque prise décodée seule, à froid, par le même binaire figé : `vorqalux fast-decode
  --expect-sha256 <empreinte> --neighbor-eq` (verdict), et sans `--neighbor-eq` (publié) ; la prise
  1920 × 1080 de chaque émission refaite avec `--types exclude-densest` (condition 5) ; rapport par
  type (`types.csv`).
- Admission D-k2 de chaque type (règle C3) : GMI par type par le rejeu en coset `ff1-run --txlog`
  (colonne `type`) ; états vus en entier sur 4 marqueurs par les colonnes de `types.csv` (ADR 0012
  § 4.6) et par les scripts de `research/reports/data/c0_calage/geometrie/` ; ε_D5 ; borne de
  Clopper-Pearson ; « non jugeable » sous 300 blocs.
- Géométrie de chaque prise (échelle médiane, étendue, vitesse du centre, images à 3 marqueurs).
- Prédictions : fonction figée du registre appliquée à l'échelle médiane mesurée de chaque prise ;
  par type « tenue », « dépassée » ou « démentie » ; prédictions croisées à part (ADR 0013, Rév. e).
- NET*(E1) et coût S : rejeu en coset des états de 2 px de GC-E1 et de GA-E1 (code par état :
  `ff1run.rs`, lot A5) ; témoin, s'il est filmé, en contrôle.
- Plage dynamique de G-C : D(r), contiguïté, planchers, η et η^menu, décomposition (ADR 0013, D-k7).
- Rapport `research/reports/G_seance.md` : critère de G point par point, par émission ; « G démontré »,
  « G répliqué », « plage large démontrée » ou non ; toutes les prises publiées (K14).

### R-5 Lignes à ajouter au plan de séance de G

Format de `plan_C0.tsv` (séparateur tabulation ; `frames` = ⌈s × 30⌉ + 2 ; `gib` : CALC). Colonne
`campaign` : outil (d) de R-1. Fichiers `gC_512k.bin` et `gA_12m.bin`, noms provisoires, SHA-256 au
registre.

```
GC-E4	1	ff1h:program=c2:3x4+c2:2x3+c4:3x4+c8:0x5,hold=6,file=gC_512k.bin	A	1280x720	30	-	S	false	58.0	-	1742	1.50	1	1	séance G, G-C, E4 : 1280×720 à 30 i/s, de près, 0,93 à 0,97 éq. 4K (porte d'interprétation)
GC-E1	1	ff1h:program=c2:3x4+c2:2x3+c4:3x4+c8:0x5,hold=6,file=gC_512k.bin	A	3840x2160	30	-	S	false	17.0	-	512	3.96	1	1	séance G, G-C, E1 : 3840×2160 à 30 i/s, de près, 0,93 à 0,97 éq. 4K
GC-E3	1	ff1h:program=c2:3x4+c2:2x3+c4:3x4+c8:0x5,hold=6,file=gC_512k.bin	A	1920x1080	30	-	S	false	58.0	-	1742	3.36	1	1	séance G, G-C, E3 : 1920×1080 à 30 i/s, de près, 0,93 à 0,97 éq. 4K
GC-E5p	2	ff1h:program=c2:3x4+c2:2x3+c4:3x4+c8:0x5,hold=6,file=gC_512k.bin	A	640x360	30	-	S	false	58.0	-	1742	0.37	1	1	séance G, G-C, E5' : 640×360 à 30 i/s, de près, 0,93 à 0,97 éq. 4K
GC-E5	2	ff1h:program=c2:3x4+c2:2x3+c4:3x4+c8:0x5,hold=6,file=gC_512k.bin	A	1280x720	30	-	S	false	58.0	-	1742	1.50	1	1	séance G, G-C, E5 : 1280×720 à 30 i/s, double distance, 0,465 à 0,485 éq. 4K
GC-E2	2	ff1h:program=c2:3x4+c2:2x3+c4:3x4+c8:0x5,hold=6,file=gC_512k.bin	A	2560x1440	30	-	S	false	20.0	-	602	2.07	1	1	séance G, G-C, E2 : 2560×1440 à 30 i/s, de près, 0,93 à 0,97 éq. 4K
GC-E6	3	ff1h:program=c2:3x4+c2:2x3+c4:3x4+c8:0x5,hold=6,file=gC_512k.bin	A	640x360	30	-	S	false	20.0	-	602	0.13	1	1	séance G, G-C, E6 : 640×360 à 30 i/s, double distance (point négatif prédit)
GA-E1	1	ff1h:program=c2:3x10+c2:0x6,hold=6,file=gA_12m.bin	A	3840x2160	30	-	S	false	13.0	-	392	3.03	1	1	séance G, G-A, E1 : 3840×2160 à 30 i/s, de près, 0,93 à 0,97 éq. 4K
GA-E3	1	ff1h:program=c2:3x10+c2:0x6,hold=6,file=gA_12m.bin	A	1920x1080	30	-	S	false	54.0	-	1622	3.13	1	1	séance G, G-A, E3 : 1920×1080 à 30 i/s, de près, 0,93 à 0,97 éq. 4K
GA-E4	3	ff1h:program=c2:3x10+c2:0x6,hold=6,file=gA_12m.bin	A	1280x720	30	-	S	false	20.0	-	602	0.52	1	1	séance G, G-A, E4 : 1280×720 à 30 i/s, de près (point négatif prédit)
GT-r3	3	ff1:code=3,hold=6,file=gA_12m.bin	A	3840x2160	30	-	S	false	13.0	-	392	3.03	1	1	séance G, témoin de contrôle : FF1 code 3, tenue 6, 3840×2160 à 30 i/s, de près
GT-t0	3	ff1:code=0,hold=6,file=gA_12m.bin	A	1920x1080	30	-	S	false	20.0	-	602	1.16	1	1	séance G, témoin de contrôle : FF1 code 0, tenue 6, 1920×1080 à 30 i/s, de près
```

Secondes émissions (groupes 5, 7, 8) : mêmes lignes, suffixe `b` au nom d'étape, priorité 3, émission
relancée et déclarée.

### R-6 Reprises de C0, par ordre de valeur (C0 § 10)

1. Paire de K4 refaite : couverte par G-A (deux types de 2 px dans une même émission, E1 et E3) et,
   en contrôle, par le témoin (groupe 6).
2. F-m5, F-z5, A-d5 (2560 × 1440) : GC-E2 couvre les cellules de 2 px (c2:2), 4 et 8 px en 1440p.
3. F-r1-c0 (4K, code 1, tenue 8) et F-m3 (1080p, code 1, tenue 8) : séance suivante.
4. F-z3 plus longue : remplacée par D-k6 (GA-E3 de 54 s).
5. Cadrage dans le mode cible : fait à chaque prise (D-k4).
6. A-d1, F-z6b, A-a2 : séance suivante ; F-z6 (front en 1280 × 720) : couverte par GC-E4 (front
   FF1-H du même produit).

### R-7 Risques ajoutés au § 7

| Risque | Effet | Parade écrite | Signal |
|---|---|---|---|
| Incident de cadrage à la main (comme F-r6) | pertes de 3 % sur une prise 4K | fenêtre D-k4 ; ε couvre ; règle D-k2 (C3) | `geometrie/`, images à 3 marqueurs |
| Types de 4 ou 8 px moins bons que prévu (prédictions croisées en E4 et au-delà) | G-C ne sert pas E4 ou E5 | chaque prise de E3 et au-delà dure assez pour le type le plus robuste seul (c8:0, 58 s) : la parade joue dans la prise elle-même ; G-A assure G | journal par type, `types.csv` |
| Front FF1-H non synchronisé en 720p ou à double distance | E4 à E6 non mesurés | GC-E4 en tête, porte d'interprétation ; M = 32 par la règle de l'ADR 0012 § 4.4, séance suivante | bandeaux lus, états typés par T |
| Séance écourtée | G-A non filmé | règle d'omission annoncée au début (R-2) ; G-A avant toute priorité 3 | durée annoncée |
| Transition d'émission longue (C0 : 13,3 et 22,2 min hors rapatriement) | moins de prises | deux émissions en priorité ≤ 2 ; outils (a) et (b) | heures des étapes |
| Disque plein avant les prises de priorité 3 | prises de priorité 3 perdues | place relevée avant ; priorité 3 conditionnelle | `df -Pk /d` |
| Émetteur relancé entre deux prises d'une émission | point 1 du critère de G violé | émetteur continu (outil (a)) ; une émission par programme | journal `--txlog` |

### R-8 Corrections après relecture (2026-12-05)

Numéros : table de l'ADR 0013, Rév. i (constats communs à l'ADR 0013 et au plan).

| Constat | Gravité | Suite donnée (lieu) |
|---|---|---|
| 1, 20. Programmes non émissibles (« syntaxe à fixer par A5 » pour p = 8, 4, 10) | bloquant | lignes de R-5 dans la grammaire de l'ADR 0012, p = 16 ; G-B retiré (R-2, R-5) |
| 3. GC-E3 de 20 s trop court pour le décodeur limité | important | E3 et au-delà dimensionnés pour le type le plus robuste seul : 58 s (R-2) |
| 4. Reprises « -bis » en nouvelle émission ; secondes prises sans effet | important | reprise en nouvelle émission ⇒ autre mode refilmé ; secondes émissions = « G répliqué » (R-2, R-3) |
| 7. Prise E1 de 12 s : un bloc perdu refuse un type rare | important | GC-E1 à 17 s (300 blocs de c8:0) ; règle C3 (R-2, R-4) |
| 8. Durée de présence fondée sur une conduite non mesurée | important | modèle A (conduite de C0) retenu ; priorités revues ; débits 9,0 à 20,6 et 10,3 Mio/s (R-2 ; `apres_c0_seance`) |
| 9. Parade de R-7 impossible (GC-E4 de 20 s) | important | GC-E4 à 58 s ; parade réécrite (R-2, R-7) |
| 10. 640 × 360 refusé par `lab-run.sh` | important | outil (e) ; GC-E5p ajoutée (R-1, R-2) |
| 11. Témoin coupé en 2e alors que S en dépendait | important | S par rejeu en coset de la même prise ; témoin de contrôle (R-3, R-4) |
| 12. Prédictions « confrontées » sans tolérance | important | règle de confrontation de l'ADR 0013 Rév. e appliquée en R-4 |
| 13. Captures possibles avant le gel | mineur | aucune capture physique de FF1-H avant le commit du registre (R-1) |
| 14. Aucune prise de G-R | mineur | G-R en séance suivante, écrit (introduction ; ADR 0013 Rév. d) |
| 17. Admission non calculable depuis le produit | mineur | chemin écrit : `ff1-run` et `geometrie/`, colonnes ajoutées à `types.csv` (R-4) |
| ADR 0012, tests (battement caméra / états à 15 i/s) | mineur | plage AE (30, 30) et cadence de capture ≥ cadence d'états (R-1, outil (f)) |

### R-9 Révision datée du 2026-12-06 : décisions D1 à D5, avant le gel du registre (ajout)

Décisions prises le 2026-12-06 par délégation du propriétaire, avant le gel du registre et avant toute
capture de FF1-H (ADR 0013, D-k3 : datées, motivées, fondées sur la SIMULATION et sur des pièces versées : relecture
« registre » du lot G0 et republication de l'essai croisé du lot A5). Elles s'AJOUTENT à R-1 à R-8, qui ne
sont pas réécrits : là où un chiffre de R-1 à R-8 change, la valeur de cette section fait foi. Texte,
date et raison de chaque décision : `registre_G.json → decisions` (écrit par `geler_registre_G.py`) ;
note datée de l'ADR 0013 (Rév. j).

1. **D1, clause (a) de D-k2 (R / GMI ≤ 0,80) : GMI AVEC égaliseur.** Elle se juge avec la GMI de la
   chaîne qui rend le verdict (`vorqalux fast-decode --neighbor-eq`), lue par
   `ff1-labreplay ff1-run --capture … --file … --txlog … --out … --neighbor-eq` (option nouvelle,
   type par type d'une capture mêlée ; `types_rejeu.csv`), et non par `ff1-edge`. La GMI sans
   égaliseur (même commande sans `--neighbor-eq`) est publiée à côté, pour information. Sans GMI avec
   égaliseur, le type est « non jugeable (a) » et compte 0 (jamais admis par défaut). R-4 : la « GMI
   par type » de l'admission est celle-là.
2. **D2, clause (c) : définition « 4 marqueurs » du PRODUIT.** Colonnes « 4 marqueurs » de `types.csv`
   telles que `vorqalux fast-decode` les calcule (critère par image, sans condition sur les cellules
   observées). Écart au texte de D-k2 (« vus en entier ») consigné comme décision datée ; lecture plus
   SÉVÈRE pour l'admission (les blocs perdus des états vus en partie comptent). R-4 : les scripts de
   `geometrie/` ne servent plus à cette clause (ils restent pour l'échelle médiane).
3. **D3, contiguïté de D-k7 par RANG : E5' et E5 de même rang.** E5' (640 × 360 de près) et E5
   (1280 × 720 à double distance) ont la même échelle (0,158) : rang 5 de l'échelle (E1 1, E2 2, E3 3,
   E4 4, E5' et E5 5, E6 6) ; chacun est jugé contre la contiguïté de E1 à E4 seulement. Un récepteur
   d'un rang plus faible exige toujours que TOUS les récepteurs filmés des rangs plus forts comptent
   (texte de D-k7, inchangé). Le bilan publie DEUX lectures de P en types admis : **lecture retenue**
   (un récepteur du rang compte s'il remplit lui-même D-k7) et **lecture stricte** (le rang ne compte
   que si TOUS ses récepteurs filmés comptent) ; aucune n'est cachée. Décision prise le 2026-12-06
   après la SIMULATION au flou 0,4, où E5' refuse c8:0 et E5 l'admet ; l'ordre entre deux récepteurs
   de même échelle n'était écrit nulle part et deux pièces de la chaîne le tranchaient en sens
   contraire. (Précision de pièces : E5 n'a pas été filmé dans l'essai croisé ; « E5 l'admet » vient
   du scénario de TEST de la relecture, résumés fabriqués sur la SIMULATION d'E5' ; E5 en SIMULATION :
   NOT RUN.) À rang égal (E5' et E5), r_min est le récepteur de plus grand D(r) (lecture prudente :
   elle ne gonfle jamais P), l'autre récepteur étant publié à côté (précision d'application de D3
   retenue le 2026-12-06, avant le gel et avant toute capture, par délégation du propriétaire ; voir
   les précisions d'application ci-dessous).
4. **D4, GC-E1 à 19 s** (572 images, 4,42 Gio, au lieu de 17 s, 512 images, 3,96 Gio) : 300 blocs de
   c8:0 attendus avec 18,75 % de marge (CALCUL : 19 × 20 × 5/16 × 3 = 356,25 blocs) au lieu de 6,25 %
   (318,75). La copie de seconde émission GC-E1b suit (R-5 : « mêmes lignes »). La durée de la fonction
   figée (`apres_c0_registre.out` § 6 : 17 s) n'est pas réécrite ; le registre porte la durée révisée
   et la règle de la fonction à côté.
5. **D5, E5' gardé.** Signal et capture inchangés. Le registre garde la prédiction de sa règle pour E5'
   (c8:0 admis, HYPOTHÈSE croisée) et note à côté que la SIMULATION au flou 0,4 la contredit (c8:0
   refusé, 60 / 1 089 blocs perdus sur 4 marqueurs, borne 0,0679 ; admis au flou 0) ; la séance
   tranchera ; un refus sera publié comme prédiction démentie. E5' n'est pas exigé pour « plage large
   démontrée » (ADR 0013 Rév. e : E1, E3, E4, et E2 s'il est filmé).

**Ligne de R-5 révisée (D4)** ; elle remplace la ligne GC-E1 du bloc de R-5 (lue ainsi par
`plan_g.py` et `geler_registre_G.py`) :

```
GC-E1	1	ff1h:program=c2:3x4+c2:2x3+c4:3x4+c8:0x5,hold=6,file=gC_512k.bin	A	3840x2160	30	-	S	false	19.0	-	572	4.42	1	1	séance G, G-C, E1 : 3840×2160 à 30 i/s, de près, 0,93 à 0,97 éq. 4K
```

**Chiffres qui en dépendent** (CALCUL : `apres_c0_seance.py` rejoué hors dépôt avec 19 s pour GC-E1
et GC-E1b, même modèle A ; les autres prises ne changent pas) :

| Grandeur | R-1 à R-8 | Révisé (D4) |
|---|---|---|
| GC-E1 (R-2, R-5) | 17 s, 512 images, 3,96 Gio | 19 s, 572 images, 4,42 Gio |
| Groupe 1 (GC-E4, GC-E1) | 5,45 Gio | 5,91 Gio |
| Groupe 7 (GC-E1b, GC-E3b) | 7,32 Gio | 7,78 Gio (≤ 7,90) |
| Place exigée (R-1.4), priorité 1 | 16,97 Gio | 17,44 Gio |
| Place exigée, priorité ≤ 2 | 20,91 Gio | 21,37 Gio |
| Place exigée, tout | 40,72 Gio | 41,65 Gio |
| Présence (R-2, modèle A), priorité 1 | 14,97 Gio, 34,5 à 40,7 min | 15,44 Gio, 34,9 à 41,3 min |
| Présence, priorité ≤ 2 | 18,91 Gio, 51,5 à 59,1 min | 19,37 Gio, 51,9 à 59,7 min |
| Présence, tout | 38,72 Gio, 106,5 à 122,2 min | 39,65 Gio, 107,4 à 123,4 min |
| Déchargement (R-4), 1 / ≤ 2 / tout | 69-85 / 87-108 / 179-220 min | 71-88 / 89-110 / 183-226 min |
| GC-E6 filmée seulement si (mode d'emploi) | ≥ 107 min annoncées | ≥ 108 min annoncées |

Le texte de la décision D4 écrivait « priorité 1 à 17,43 Gio » (16,97 + 0,46, sommes de valeurs
arrondies) ; le calcul exact donne 15,438 + 2 = 17,44 Gio, valeur retenue partout. La règle d'omission
(R-2) est inchangée : moins de 60 min annoncées, priorité 1 seulement (34,9 à 41,3 min) ; la priorité
≤ 2 tient encore sous 60 min à la borne haute (59,7 min).

**Place sur D: et ce qu'il faut libérer.** Relevé du 2026-12-06 (`df -Pk /d`) : 18,1 Gio libres
(« environ 19 Go » décimaux). À libérer AVANT la séance, au-delà de ce relevé, pour chaque niveau :
priorité 1 (17,44 Gio) : rien, mais la marge n'est que de 0,7 Gio ; toute construction, tout essai
ou tout fichier écrit sur D: d'ici la séance peut la faire tomber : la place se relit le jour même
(`preparer_seance_G.sh` l'affiche et rend 4 si la priorité 1 ne tient pas) ; priorité ≤ 2
(21,37 Gio) : au moins 3,3 Gio ; tout (41,65 Gio) : au moins 23,6 Gio. Formule : à libérer = place
exigée − place libre relevée le jour même. Libérer = déplacer des bruts de séances anciennes de D:
vers E: (copie vérifiée par SHA-256), avec l'accord écrit de l'utilisateur (R-1.4) ; rien n'est
effacé sans cet accord.

**Autres effets.** R-4 : admission D-k2 par la GMI avec égaliseur (D1) et les colonnes du produit (D2) ;
P publiée en deux lectures (D3). R-8, constat 7 : « GC-E1 à 17 s » devient 19 s (D4). Rien d'autre ne
change dans R-1 à R-8 (programmes, échelle, priorités, groupes, ordre de la séance).

**Précisions d'application (relecture adverse du lot G0-bis, 2026-12-06).** Elles ne changent aucune
des cinq décisions ni aucun seuil ; elles ferment des trous de la chaîne d'analyse relevés avant le
gel (détail : mode d'emploi de G, § 9 ; `registre_G.json → decisions → precisions_application`).

- D1 : la commande de GMI devient `ff1-run … --neighbor-eq --codes affiche --fast-decode
  <prise>/dec_eq/rapport`. La GMI ne juge la clause (a) que si `ff1run_eq/verdict.json` atteste que
  le rejeu est la chaîne du verdict (`exit_code` 0 ou 6, 0 état en désaccord, `fast-decode`
  identique état par état sur le rapport du verdict) ; sinon toute la prise est « non jugeable (a) ».
  La colonne jugée est `gmi_cellules_codees_bits` (cellules codées du code affiché, celles que lit
  le décodeur LDPC) : `gmi_bits` compte aussi le bourrage, sur lequel l'égaliseur est ajusté avec le
  vrai bit (biais de + 8e-6 à + 6,3e-5 bit, SIMULATION) ; la plus stricte des deux est retenue.
- D3 : un récepteur FILMÉ dont aucune prise n'est valide compte comme filmé ne comptant pas (D-k7
  (ii)), jamais comme non filmé ; D(E1) est celui du récepteur de rang 1 avec une prise valide, sinon
  P est non calculable ; r_min n'est jamais E1 ; dans la conclusion, la clause de plage s'écrit avec
  les DEUX lectures, même égales, suivies de la phrase de D3. La règle d'égalité de rang, « à rang égal
  (E5' et E5), r_min est le récepteur de plus grand D(r) (lecture prudente : elle ne gonfle jamais
  P), l'autre récepteur étant publié à côté », n'était pas écrite dans le texte de la décision D3 :
  c'est une précision d'application de D3 retenue le 2026-12-06, avant le gel et avant toute
  capture, par délégation du propriétaire.
- Registre : il cite R-9 et la Rév. j de l'ADR 0013 parmi les textes qui font foi, inscrit le
  SHA-256 de leur texte (recalculé par `--verifier`) et sonde le `ff1-labreplay` gelé (`ff1-run
  --neighbor-eq` doit être accepté).
