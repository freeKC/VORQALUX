# Enquête « rejeu en coset » de la séance G (REC-G-03, REC-G-04)

Enquête du 2026-12-07, postérieure aux mesures, sans effet sur le verdict de `research/reports/G_seance.md`. Pièces archivées dans `research/reports/data/g_enquete_20261207/` (voir son `LISEZMOI.md`) ; sauf mention contraire, les chemins de pièces cités ci-dessous sont relatifs à ce dossier.

Rédigée le 2026-12-07, corrigée le même jour après relecture adverse (§ 13). Enquête POSTÉRIEURE aux
mesures de la séance G du 2026-12-06 : elle ne change RIEN au verdict publié dans
`research/reports/G_seance.md` (règle gelée, registre `registre_G.json` figé au commit `ec2a81c`). Aucun
fichier du dépôt n'a été créé ni modifié ; les correctifs proposés sont des fichiers `.patch` NON
appliqués (§ 9).

Étiquettes : **MESURE** = pièce du registre déjà publiée (sorties des binaires Windows gelés, archivées
dans `research/reports/data/g_seance_20261206/`) ; **DIAGNOSTIC** = analyse ou décodage d'enquête sur les
captures réelles, avec un binaire construit hors gel ; **CALCUL** = dénombrement ou borne tirée de ces
sorties ; **SIMULATION** = canal synthétique ; **HYPOTHÈSE** = explication non séparée des autres par une
expérience ; **NOT RUN** = non fait. Notations : `<séance>` = dossier des bruts de la séance ;
« machine de calcul » = serveur Linux de l'enquête (8 cœurs, 4 fils pour ce lot).

## 1. Résultat

**Cause ÉTABLIE (DIAGNOSTIC) : la règle d'égalité du décodeur entier, `L ≤ 0 → 1`, n'est pas
symétrique sous la translation au mot nul, et le décodage réel s'est arrêté à la dernière itération
permise.** Deux pièces l'établissent : le miroir exact `L' = ±L` vérifié sur tous les blocs (§ 5.1),
d'où l'on déduit que les décisions des deux décodages ne diffèrent qu'aux égalités ; et une expérience
d'intervention faite à la relecture (§ 6.2) : au mot nul, la SEULE règle d'égalité du coset inversée
(`L < 0 → 1`), « produit seulement » tombe à 0 et « coset seulement » apparaît (GC-E2 sans égaliseur
9 → 0 et 0 → 4 ; GC-E3 avec égaliseur 14 → 0 et 0 → 12 blocs, 11 états), GMI identiques, code 4
conservé, comme prédit avant le calcul.

- Le rejeu « en coset » du code affiché décode le mot NUL à partir des LLR signés par les bits
  affichés, alors que le produit décode le mot de code émis. Le décodeur entier (`IntMinSum`, min-somme normalisé par
  couches) suit dans les deux cas EXACTEMENT la même trajectoire au signe près : vérifié sur 123 210
  blocs réels, 51 points de contrôle chacun, chaque bit, zéro écart (§ 5).
- La seule rupture de symétrie est la décision dure d'un a posteriori nul, toujours lue « 1 ». En
  réel, une égalité là où le bit de code vaut 1 est lue JUSTE ; ramenée au mot nul, la même égalité
  est lue FAUSSE. Le décodage réel peut donc trouver un syndrome nul (arrêt, bloc décodé) à une
  itération où le décodage au mot nul voit encore 2 ou 4 contrôles non satisfaits. Celui-ci
  continue, converge en général 1 à 4 itérations plus tard, et échoue si le réel s'est arrêté à la 50e
  et dernière itération.
- Les 24 blocs en désaccord des trois prises (14 de `c2:2` sur GC-E3, 1 de `c2:3` sur GA-E3, 9 de
  `c2:2` sur GC-E2 sans égaliseur) sont exactement les blocs décodés par le produit à la 50e itération
  avec une égalité sur un bit de code à 1 : 14 sur 14, 1 sur 1, 9 sur 9 ; aucun autre bloc n'est en
  désaccord, et aucun ne l'est dans l'autre sens (le coset ne peut réussir là où le réel échoue que
  si le réel s'est arrêté plus tôt sur un autre mot de code, refusé par le CRC, § 3.3 ; 0 cas sur
  123 210 blocs).
- Expérience d'intervention (relecture, § 6.2) : au mot nul, seule la règle d'égalité du coset
  inversée ; le sens de l'écart s'inverse, comme prédit, et rien d'autre ne change.
- Contrôle de cohérence (§ 6.1) : le même rejeu, où SEUL le décodage en coset du code affiché vise le
  mot émis au lieu du mot nul, rend le code 0 et 0 état en désaccord sur GC-E3, GA-E3 et GC-E2 sans
  égaliseur, et toutes les GMI à l'identique, à l'octet. L'accord y est attendu par construction
  (même entrée et même décodeur que `BlockCodec`) : ce contrôle montre que l'écart vient de la
  translation au mot nul et non de la chaîne (étalonnage, LLR, égaliseur), mais ne distingue pas à
  lui seul la règle d'égalité d'une autre asymétrie de la translation.

**Conséquence pour la grandeur jugée (DIAGNOSTIC + lecture du code) :** la GMI par type est calculée
AVANT tout décodage et sans lui ; le code 4 de GC-E3 et GA-E3 ne dit rien de la GMI de `c4:3`, `c8:0`
(GC-E3) ni de `c2:0` (GA-E3), ni même de celle de `c2:2` et `c2:3` : il ne touche que l'accord du
rejeu EN COSET avec le produit, alors que le rejeu RÉEL est identique au produit bloc pour bloc (§ 7).
Cela ne change pas le verdict de la séance : la règle gelée ne retient pas cet argument.

**Propositions (hors dépôt, datées du 2026-12-07, à décider par le propriétaire) :** (a) code de retour
7 (et 8) pour « écart du seul rejeu en coset, rejeu réel identique au produit rejoué et, avec
`--fast-decode`, produit rejoué identique au rapport comparé », écarts comptés par type dans
`verdict.json` ; (b) rejeu en coset du code affiché vers le mot émis, fidèle bloc pour bloc, avec le
décodage au mot nul gardé à côté comme mesure publiée du biais, et deux tests ; règle de recevabilité
de la clause (a) par type (§ 9, § 10). Les deux correctifs ont été construits et éprouvés sur la
machine de calcul (DIAGNOSTIC pour les rejeux de captures réelles, SIMULATION pour les tests ; § 9.3 et
§ 9.4).

**Constat annexe (DIAGNOSTIC, § 8) :** sur GA-E3, le rejeu Linux du commit gelé n'est PAS identique au
rejeu Windows gelé : 2 images au `rms_px` différent, 11 états aux erreurs dures différentes (jusqu'à
101 bits), 15 GMI d'état écartées jusqu'à 1,7e-4, 1 état à un bloc de `c2:3` de moins décodé
(`fast_decode.identical` 1 080 / 1 081) ; les GMI par type restent à 1e-6 près. L'équivalence établie
par la préparation sur GC-E1 et GC-E3 ne s'étend donc pas à toutes les prises.

## 2. Le fait à expliquer (MESURE)

Pièces : `research/reports/data/g_seance_20261206/<émission>/<prise>/ff1run_eq/verdict.json` et `produit_rejeu.csv` du registre (rejeu
Windows gelé, `ff1-labreplay ff1-run --neighbor-eq --codes affiche --fast-decode <prise>/dec_eq/rapport`),
et `GC-E2/ff1run/` sans égaliseur.

| Prise, rejeu | Code | États comparés ; en désaccord | Blocs en désaccord | Sens | Type | `real_block_diff` ; étalonnages différents ; charges fausses |
|---|---|---|---|---|---|---|
| GC-E3, avec égaliseur | 4 | 1 161 ; 12 | 14 (états 337257893 et 337257994 : 2 blocs) | tous « produit seulement » | `c2:2` | 0 ; 0 ; 0 |
| GA-E3, avec égaliseur | 4 | 1 081 ; 1 | 1 (état 3909474143, bloc 41) | « produit seulement » | `c2:3` | 0 ; 0 ; 0 |
| GC-E2, sans égaliseur | 4 | 402 ; 9 | 9 | tous « produit seulement » | `c2:2` | 0 ; 0 ; 0 |

Dans ces 22 états, le produit et le rejeu réel décodent le même nombre de blocs ; le rejeu en coset en
décode 1 (ou 2) de moins ; `coset_mots_faux` = 0. La règle gelée (registre `admission_D_k2.a_recevabilite`)
exige `exit_code` 0 ou 6 et `agreement.states_disagree` = 0 : la clause (a) est « non jugeable » pour TOUTE
la prise GC-E3 et TOUTE la prise GA-E3.

## 3. Lecture du code (commit gelé `ec2a81c`)

Les fichiers cités ne diffèrent de HEAD que par le retrait du tiret cadratin dans 3 lignes de
commentaire ou de message de `ff1run.rs` et dans la ligne 1 (commentaire d'en-tête) de `main.rs` ;
`int.rs` et `block.rs` sont identiques ; numéros de ligne identiques (vérifié par `git diff` en
lecture, le 2026-12-07).

### 3.1 Les trois décodages comparés

- **Produit** (`vorqalux fast-decode`, et récepteur du produit rejoué par `ff1-run`) : LLR `i8` des bits
  émis `t` → `BlockCodec::decode_batch_into` (`crates/softfec/src/block.rs` l. 295 à 354) : débrouillage
  par la suite `s` du bloc (`−128` lu `−127`, l. 371 à 383), décodeur entier `IntMinSum` (50 itérations
  au plus), puis CRC32C. Le mot visé est le mot de code émis `c = t ⊕ s`.
- **Rejeu réel** (`ff1run.rs` l. 562 à 629) : même chaîne `BlockCodec`, mêmes LLR que le rejeu en coset,
  graines vraies ; c'est lui que compare `real_block_diff` (0 partout).
- **Rejeu en coset** (`ff1run.rs` l. 540 à 554, puis `decode_int`, `main.rs` l. 839 à 858) : chaque LLR
  est signé par le bit AFFICHÉ (`saturating_neg` si `t = 1`), donc ramené au mot NUL ; même décodeur
  `IntMinSum::default()` par lots de 16 ; succès = « convergé ET toutes les décisions à 0 ».

« Coset » veut donc dire ici : décoder le mot reçu translaté par le mot affiché connu, vers le mot nul.
C'est la méthode du labo (`research/lab/docs/CODES.md` § 2.1), conçue pour les codes NON affichés, pour lesquels
les bits affichés ne sont pas un mot de code ; pour le code affiché elle sert de contrôle croisé.

### 3.2 Symétrie du décodeur entier sous la translation

`crates/softfec/src/int.rs` : entrées `i8` (`−128` lu `−127`, l. 338 et 379), messages ligne → colonne
bornés à ± 127, a posteriori `i16` sans débordement possible, normalisation entière `min(127, (α₈·m + 128)
>> 8)`, couches dans l'ordre fixe des lignes, voies d'un lot indépendantes.

| Élément | Symétrique sous la translation ? | Pourquoi |
|---|---|---|
| Saturation des entrées | oui | `saturating_neg(−128) = 127` et `−128` lu `−127` : le module 127 est le même des deux côtés |
| Saturation des messages, normalisation | oui | ne porte que sur des modules |
| Signe d'un extrinsèque nul (`sign(0)` = positif, l. 440 à 442) | oui en pratique | si un extrinsèque est nul, le minimum vaut 0 et tous les autres messages de la ligne sont nuls (signe sans effet) ; le message de l'arête nulle a le signe des autres, correctement reporté |
| Égalité des minima (`imin` = premier minimum strict, l. 228 à 231) | oui | mêmes modules des deux côtés, donc même indice |
| Ordre des nœuds, des couches, lots de 16 | oui | identique des deux côtés ; voies indépendantes (test `batch_lanes_equal_single_decoding`) |
| **Décision dure `L ≤ 0 → 1` (l. 19 à 20, 343, 387, `le0` l. 431)** | **NON** | une égalité est toujours lue « 1 » : juste en réel si `c = 1`, fausse au mot nul |
| **Arrêt anticipé** (syndrome des décisions, avant la 1re itération puis après chacune, l. 136 à 187) | **NON, par la décision** | le syndrome est calculé sur les décisions dures |

Le commentaire d'en-tête de `int.rs` (l. 9 à 11) le dit lui-même : décoder `c`, ou le mot nul avec les
signes ramenés, « donne la même issue aux égalités près ».

### 3.3 Ce que l'asymétrie permet, et ce qu'elle interdit

Soit, à une itération donnée, `L` les a posteriori du décodage réel ; ceux du coset valent exactement
`L' = L` là où `c = 0` et `L' = −L` là où `c = 1` (§ 3.2). Soit `e` l'erreur des décisions réelles
(décisions ⊕ `c`) et `z₁` l'ensemble des positions où `L = 0` et `c = 1`. Les décisions du coset valent
`e ⊕ z₁` (en `z₁`, le réel décide 1 = `c`, juste ; le coset décide 1 ≠ 0, faux ; une égalité où `c = 0`
est fausse des deux côtés).

- Le coset réussit à l'itération `k` (syndrome nul ET décisions nulles) ⇒ `e ⊕ z₁ = 0` ⇒ `e = 0` et
  `z₁ = ∅` ⇒ à `k`, le réel a le mot émis, donc s'est arrêté au plus tard à `k`. **Un écart « coset
  seulement » est impossible, sauf si le décodage réel s'est arrêté plus tôt, à `k' < k`, sur un AUTRE
  mot de code `d ≠ c`** : si `z₁ ≠ ∅` à `k'`, le syndrome du coset vaut celui de `z₁`, non nul ; le
  coset continue et peut atteindre le mot nul, alors que le produit a un mot refusé par le CRC (ou une
  charge fausse). Si `z₁ = ∅` à `k'`, le coset s'arrête sur `d ⊕ c`, compté `coset_mots_faux`. Dans
  les trois prises : 0 cas (code affiché, prises entières : `produit_crc_faux`, `reel_crc_faux`,
  charges fausses et `coset_mots_faux` tous nuls dans `produit_rejeu.csv`).
- Le réel s'arrête juste à `k` avec `z₁ ≠ ∅` : le syndrome du coset vaut celui de `z₁`, non nul ; le
  coset continue sur la même trajectoire (une voie arrêtée est seulement gelée), et réussit à une
  itération suivante si les égalités se lèvent, ou échoue si `k` était la dernière itération permise.
  **Hors du cas d'un arrêt réel sur un mot faux, seul l'écart « produit seulement » est possible.**

## 4. Reproduction sur la machine de calcul (DIAGNOSTIC)

Binaire de diagnostic : sources du commit gelé (copie de l'archive `ec2a81c` de la préparation), plus
des ajouts qui n'agissent que par variables d'environnement (`coset/scripts/patch_diag.py`) :
`IntMinSum::trace_pair` dans une COPIE de `vq-softfec` (deux décodages menés côte à côte, réel et coset,
50 itérations SANS arrêt anticipé, point de contrôle avant la première itération puis après chacune :
contrôles non satisfaits, bits faux, égalités par valeur de `c`, plus petit `|L|`, nombre de `|L| ≤ 2`,
écarts au miroir exact) ; dans `ff1run.rs`, `VQ_TRACE_DIR` (une ligne par bloc du code affiché, et la
trajectoire complète de tout bloc dont l'arrêt réel et l'arrêt en coset diffèrent) et
`VQ_COSET_CIBLE=emis` (§ 6). Construction : chaîne Rust 1.100.1 de la préparation, hors ligne, 4 fils,
43,2 s. Commande de chaque prise : celle de `decoder.sh` (`--neighbor-eq --codes affiche --fast-decode
<rapport Windows du verdict>`, ou `--codes affiche` sans égaliseur), 4 fils (`coset/scripts/rejouer_diag.sh`).

| Rejeu (trace, coset d'origine) | Code | Durée, pic mémoire | Sorties comparées aux sorties Windows gelées |
|---|---|---|---|
| GC-E3 avec égaliseur | 4 | 1 216 s, 2,36 Gio | identiques à l'octet, sauf durées et chemin du rapport : `produit_rejeu.csv`, `types_rejeu.csv`, `states.csv`, `gmi.csv`, `state_codes.csv`, `observations.csv`, `suite_blocs.csv`, `zones*.csv` |
| GC-E2 sans égaliseur | 4 | 631 s, 3,62 Gio | idem |
| GC-E2 avec égaliseur (témoin, aucun désaccord publié) | 0 | 491 s, 3,66 Gio | idem |
| GA-E3 avec égaliseur | 4 | 1 530 s, 1,80 Gio | **différentes** (front, § 8) ; le bloc en désaccord est le même |

La trace ne change aucune sortie de l'outil : à options égales, le binaire de diagnostic rend les
sorties du binaire gelé (GC-E3, GC-E2), le même code de retour et les mêmes 14, 1 et 9 blocs.

## 5. Les blocs en désaccord, un par un (DIAGNOSTIC)

### 5.1 Contrôles de la trace

| Contrôle (attendu) | GC-E3 éq. | GA-E3 éq. | GC-E2 brut | GC-E2 éq. |
|---|---|---|---|---|
| Blocs tracés (code affiché, piste figée) | 35 338 | 63 374 | 12 249 | 12 249 |
| Écarts au miroir `L' = ±L`, tous bits, 51 points (0) | 0 | 0 | 0 | 0 |
| Syndrome du coset prédit par le miroir, écarts (0) | 0 | 0 | 0 | 0 |
| Issue et itérations réelles prédites = chaîne `BlockCodec` | 35 338 / 35 338 | 63 374 / 63 374 | 12 249 / 12 249 | 12 249 / 12 249 |
| Issue et itérations en coset prédites = rejeu de l'outil | 35 338 / 35 338 | 63 374 / 63 374 | 12 249 / 12 249 | 12 249 / 12 249 |
| Blocs en désaccord de la trace = colonnes `produit_seulement` / `coset_seulement` | 14 = 14 | 1 = 1 | 9 = 9 | 0 = 0 |

### 5.2 Trajectoires

Les 24 blocs en désaccord ont TOUS la même histoire : le décodage réel s'arrête à la 50e itération
(`max_iter` = 50), avec 1 ou 2 a posteriori exactement nuls sur des bits de code à 1, et aucun ailleurs ;
le coset, à la même itération, a 1 ou 2 bits faux (ces égalités) et 2 ou 4 contrôles non satisfaits, et
n'a plus d'itération pour les lever. Aucun ne converge vers un
mot faux.

| Prise | État | Type | Bloc | Blocs décodés de l'état | Arrêt réel | Égalités `c = 1` / `c = 0` à l'arrêt | `|L| ≤ 2` à l'arrêt | Coset à la 50e : contrôles non satisfaits, bits faux |
|---|---|---|---|---|---|---|---|---|
| GC-E3 | 337257669 | c2:2 | 55 | 20 / 60 | 50 | 2 / 0 | 4 | 4, 2 |
| GC-E3 | 337257813 | c2:2 | 40 | 23 / 60 | 50 | 1 / 0 | 1 | 2, 1 |
| GC-E3 | 337257893 | c2:2 | 12 | 30 / 60 | 50 | 1 / 0 | 1 | 2, 1 |
| GC-E3 | 337257893 | c2:2 | 49 | 30 / 60 | 50 | 1 / 0 | 2 | 2, 1 |
| GC-E3 | 337257909 | c2:2 | 42 | 17 / 60 | 50 | 1 / 0 | 1 | 2, 1 |
| GC-E3 | 337257968 | c2:2 | 53 | 38 / 60 | 50 | 1 / 0 | 1 | 2, 1 |
| GC-E3 | 337257973 | c2:2 | 17 | 54 / 60 | 50 | 1 / 0 | 1 | 2, 1 |
| GC-E3 | 337257994 | c2:2 | 7 | 31 / 60 | 50 | 1 / 0 | 2 | 2, 1 |
| GC-E3 | 337257994 | c2:2 | 51 | 31 / 60 | 50 | 1 / 0 | 1 | 2, 1 |
| GC-E3 | 337258128 | c2:2 | 25 | 35 / 60 | 50 | 1 / 0 | 1 | 2, 1 |
| GC-E3 | 337258240 | c2:2 | 2 | 15 / 60 | 50 | 1 / 0 | 2 | 2, 1 |
| GC-E3 | 337258282 | c2:2 | 49 | 32 / 60 | 50 | 1 / 0 | 2 | 2, 1 |
| GC-E3 | 337258368 | c2:2 | 20 | 14 / 60 | 50 | 1 / 0 | 1 | 2, 1 |
| GC-E3 | 337258784 | c2:2 | 37 | 24 / 60 | 50 | 1 / 0 | 2 | 2, 1 |
| GA-E3 | 3909474143 | c2:3 | 41 | 56 / 59 | 50 | 1 / 0 | 1 | 2, 1 |
| GC-E2 brut | 337270501 | c2:2 | 38 | 34 / 60 | 50 | 1 / 0 | 1 | 2, 1 |
| GC-E2 brut | 337270533 | c2:2 | 18 | 44 / 60 | 50 | 1 / 0 | 2 | 2, 1 |
| GC-E2 brut | 337270581 | c2:2 | 23 | 33 / 60 | 50 | 1 / 0 | 1 | 2, 1 |
| GC-E2 brut | 337270592 | c2:2 | 28 | 44 / 60 | 50 | 1 / 0 | 1 | 2, 1 |
| GC-E2 brut | 337270608 | c2:2 | 25 | 29 / 60 | 50 | 1 / 0 | 1 | 2, 1 |
| GC-E2 brut | 337270645 | c2:2 | 41 | 24 / 60 | 50 | 2 / 0 | 4 | 4, 2 |
| GC-E2 brut | 337270677 | c2:2 | 32 | 31 / 60 | 50 | 1 / 0 | 1 | 2, 1 |
| GC-E2 brut | 337270736 | c2:2 | 35 | 41 / 60 | 50 | 2 / 0 | 2 | 2, 2 |
| GC-E2 brut | 337270773 | c2:2 | 34 | 44 / 60 | 50 | 1 / 0 | 3 | 2, 1 |

Exemple (GC-E3, état 337257669, bloc 55) : itération 48, réel 14 contrôles non satisfaits, coset 18 ;
itération 49, 9 et 9 ; itération 50, réel 0 (arrêt, bloc décodé, CRC juste), coset 4 (2 égalités).
Chaque égalité met 2 contrôles en défaut, sauf dans l'état 337270736 (2 égalités, 2 contrôles : les deux
bits partagent sans doute un contrôle). Que ces bits soient des bits de parité de degré 2 est une
HYPOTHÈSE (indice des bits non relevé).

Réponses aux questions posées : **tous au seuil** (arrêt réel à la dernière itération, états de 14 à
56 blocs décodés sur 59 ou 60, soit 5 à 77 % de pertes) ; **un seul sens** (« produit seulement » ; 0
« coset seulement » sur 123 210 blocs, conforme au § 3.3) ; marge nulle par construction (`min |L|` = 0
à l'arrêt), 1 à 4 bits à `|L| ≤ 2`.

### 5.3 Les égalités qui ne font PAS de désaccord

| | GC-E3 éq. | GA-E3 éq. | GC-E2 brut | GC-E2 éq. |
|---|---|---|---|---|
| Blocs décodés par le réel | 13 481 | 28 617 | 4 349 | 12 249 |
| dont avec égalité sur un bit `c = 1` à l'arrêt | 592 | 476 | 196 | 145 |
| arrêt du coset retardé de 1 / 2 / 3 / 4 itérations | 560 / 16 / 1 / 1 | 473 / 2 / 0 / 0 | 184 / 1 / 2 / 0 | 145 / 0 / 0 / 0 |
| coset en échec (réel arrêté à la 50e) | 14 | 1 | 9 | 0 |
| égalité sur un bit `c = 0` à un arrêt réussi (nul par construction : un arrêt réussi a toutes ses décisions égales à `c`, ce que contredit une égalité lue « 1 » sur un bit `c = 0` ; ligne de contrôle de la trace, pas une observation) | 0 | 0 | 0 | 0 |

Les égalités à l'arrêt sont fréquentes (1,2 à 4,5 % des blocs décodés) ; elles retardent le coset sans
changer son issue, sauf quand il ne reste plus d'itération. Elles ne touchent que les statistiques
d'itérations du rejeu en coset (`state_codes.csv`, `blocks.csv`).

## 6. Deux expériences sur le rejeu en coset (DIAGNOSTIC)

### 6.1 Contrôle de cohérence : rejeu en coset vers le mot émis

Avec `VQ_COSET_CIBLE=emis`, le binaire de diagnostic change UNE chose : pour le code affiché (piste
figée), le flux du rejeu en coset est ramené par la seule suite de brouillage `s` (exactement le
débrouillage de `BlockCodec`) et le succès est « décisions = mot émis `c` » ; même décodeur, même règle
`L ≤ 0 → 1`, mêmes lots ; les autres codes ne changent pas.

| Rejeu | Code (avant → après) | États en désaccord | Blocs coset / produit (type en cause) | Fichiers qui changent (même plateforme) |
|---|---|---|---|---|
| GC-E3 avec égaliseur (634 s) | 4 → **0** | 12 → **0** | `c2:2` : 8 306 → **8 320** / 8 320 | seulement les colonnes du coset : `coset_corrects`, `produit_seulement`, `produit_rejeu_concordants`, itérations du coset (`state_codes.csv`, `blocks.csv`) |
| GA-E3 avec égaliseur (616 s) | 4 → **0** | 1 → **0** | `c2:3` : 5 126 → **5 127** / 5 127 | idem |
| GC-E2 sans égaliseur (450 s) | 4 → **0** | 9 → **0** | `c2:2` : 2 551 → **2 560** / 2 560 | idem |

Dans les trois cas, `types_rejeu.csv` ne change que dans la colonne `coset_corrects` ; `gmi_bits`,
`gmi_sans_egaliseur_bits`, `gmi_cellules_codees_bits`, `gmi.csv`, `states.csv` (hors colonnes du coset),
`state_obs.csv`, `observations.csv`, `zones*.csv` sont identiques à l'octet (`coset/distant/sorties/cmp_*_cible_*.json`).
Pour GC-E3, la comparaison est faite directement contre la sortie Windows gelée du registre ; pour GA-E3
contre le rejeu Linux d'origine (§ 8).

Cette expérience confirme que l'écart vient de la translation au mot nul et non de la chaîne : un
étalonnage, un égaliseur ou des LLR différents entre rejeu et produit feraient persister l'écart.
L'accord y est toutefois attendu par construction : avec la cible « mot émis », le coset reçoit
exactement l'entrée débrouillée de `BlockCodec` et passe par le même `IntMinSum`. Elle ne distingue
donc pas, à elle seule, la règle d'égalité d'une autre asymétrie de la translation (saturation,
signe d'un extrinsèque nul, indice du minimum). Ce sont le contrôle du miroir (§ 5.1) et
l'expérience du § 6.2 qui isolent la règle d'égalité.

### 6.2 Expérience d'intervention : règle d'égalité du coset inversée, au mot nul (relecture)

Faite à la relecture adverse, le 2026-12-07, avec un binaire de diagnostic hors gel (copie des sources
gelées, `relecture_coset/scripts/patch_egalite0.py`), 4 fils. UN seul changement, commandé par
`VQ_EGALITE0=1` : dans le décodage EN COSET (`decode_int`, mot NUL visé, LLR signés par les bits
affichés comme au commit gelé), une égalité `L = 0` est lue « 0 » (`L < 0 → 1`), pour le test d'arrêt
et pour les décisions finales ; le décodage réel (`BlockCodec`) et le produit ne changent pas.

Prédiction écrite avant le calcul, tirée du miroir exact : coset réussi ⇔ erreurs réelles contenues
dans les égalités sur des bits `c = 0` ; donc « produit seulement » = 0 exactement, et « coset
seulement » devient possible (égalités sur `c = 0`). Si « produit seulement » restait non nul, la
cause annoncée serait réfutée. Le code de retour doit rester 4 (l'écart change de sens, il ne
disparaît pas).

| Rejeu (durée) | Code | États en désaccord | « produit seulement » (avant → après) | « coset seulement » (avant → après) | Blocs coset / produit, `c2:2` |
|---|---|---|---|---|---|
| GC-E2 sans égaliseur (379 s) | 4 | 9 → 4 | 9 → **0** | 0 → **4** (4 états) | 2 551 → 2 564 / 2 560 |
| GC-E3 avec égaliseur (462 s) | 4 | 12 → 11 | 14 → **0** | 0 → **12** (11 états) | 8 306 → 8 332 / 8 320 |

Hors de ces colonnes, `verdict.json` et `types_rejeu.csv` sont identiques à ceux du rejeu de
diagnostic d'origine (donc, pour GC-E3, au registre) : `gmi_bits`, `gmi_sans_egaliseur_bits` et
`gmi_cellules_codees_bits` de `c2:2` (0,634403 ; 0,408778 ; 0,634374), `mi_obs_bits`,
`mi_state_bits`, comparaison au rapport 1 161 / 1 161 ; `coset_mots_faux` du code affiché reste 0.
La prédiction est vérifiée sur les deux prises. Avec le miroir exact du § 5.1, elle sépare la règle
d'égalité des autres asymétries possibles de la translation : celles-ci ne dépendent pas de la lecture
de `L = 0` et n'auraient pas changé de sens. Pièces : `relecture_coset/sorties/GC-E2_brut_egalite0/`
et `GC-E3_eq_egalite0/` (`verdict.json`, `produit_rejeu.csv`, `types_rejeu.csv`, `summary.txt`).

## 7. Ce que le désaccord implique pour la grandeur jugée

1. **La GMI par type est calculée avant tout décodage, et sans lui.** Dans `Track::process`
   (`ff1run.rs` l. 510 à 538), la GMI de l'état et la GMI des cellules codées sont accumulées à partir
   des LLR de l'étalonnage figé (`llr`) et des bits affichés ; le rejeu en coset (l. 540 à 561) et la
   chaîne `BlockCodec` (l. 562 à 629) viennent après et n'écrivent que leurs propres compteurs
   (`ok`, `und`, `iter`, `clusters`, `chain`). Rien de ce qu'ils produisent ne revient dans les
   étalonnages ni dans l'égaliseur : ceux-ci ne sont nourris que par les cellules connues (pilotes et
   bourrage), et le retrait d'un état de la fenêtre dépend de l'accord des références (`refs`), pas du
   décodage (l. 1258 à 1263). La GMI sans égaliseur (`state_gmi`, l. 829) est de même.
2. **Vérifié par les expériences du § 6** : en changeant le seul décodage en coset (cible au § 6.1 sur
   les trois prises, règle d'égalité au § 6.2 sur GC-E2 et GC-E3), toutes les GMI restent identiques à
   l'octet.
3. **Le code 4 ne remet donc pas en cause la GMI de `c4:3` ni de `c8:0` (GC-E3), ni de `c2:0` (GA-E3)** :
   leurs états n'ont aucun écart, et même les GMI de `c2:2` (GC-E3) et `c2:3` (GA-E3), types où sont les
   blocs en désaccord, ne dépendent pas de ces blocs. Ce que le code 4 met en cause, c'est seulement la
   partie « rejeu en coset » de l'attestation « le rejeu est la chaîne du produit » ; la partie qui
   atteste la chaîne de la GMI (comparaison au rapport du verdict 1 161 / 1 161 et 1 081 / 1 081, rejeu
   réel identique au produit, étalonnages identiques, aucune charge fausse) est intacte dans le registre.
4. **Selon la règle gelée, rien ne change** : la clause (a) reste « non jugeable » pour GC-E3 et GA-E3,
   D(E3) = 0, la plage large reste non démontrée. Le § 5 de `G_seance.md` (« lecture hors règle ») publie
   déjà ce que donnerait la GMI de ces prises ; cette enquête établit que cette GMI ne dépend pas des
   blocs en désaccord, rien de plus.
5. **Rejeu en coset des codes NON affichés** (D-k7, NET*(E1), « pertes du rejeu en coset ») : il garde la
   même règle d'égalité, donc le même biais, dans le sens pessimiste (un bloc que le décodage réel d'un
   mot émis aurait décodé à la 50e itération peut y être compté perdu). Ordre de grandeur (CALCUL sur ce
   lot, code affiché) : 0,02 à 0,35 % des blocs décodés pour un type entre 30 et 90 % de pertes, 0 pour un
   type sans pertes (§ 7.1 ci-dessous). Effet sur les lectures de NET*(E1) du § 8 de `G_seance.md` : non
   mesuré (NOT RUN) ; HYPOTHÈSE de faible effet, à vérifier (§ 11).

### 7.1 Taux de désaccord attendu (CALCUL)

Un désaccord demande (i) un bloc décodé par le produit exactement à la dernière itération, puis (ii) une
égalité sur un bit de code à 1 à cet instant. Sur les quatre rejeux tracés : (ii) sachant (i) = 24 / 147
= 16,3 % (Clopper-Pearson à 95 % : 10,7 à 23,3 %) ; aucun bloc arrêté avant la 50e ne finit en désaccord
(1 385 égalités, retards de 1 à 4 itérations). D'où, par type :

`désaccords attendus ≈ 0,16 × N₅₀`, avec `N₅₀` = blocs décodés à la 50e itération.

| Type, prise | Pertes du type | Blocs décodés | N₅₀ (part) | Attendu | Observé |
|---|---|---|---|---|---|
| `c2:2`, GC-E3 éq. | 36,1 % | 8 320 | 90 (1,08 %) | 14,7 | 14 |
| `c2:2`, GC-E2 brut | 43,9 % | 2 560 | 50 (1,95 %) | 8,2 | 9 |
| `c2:3`, GA-E3 éq. | 87,1 % | 5 127 | 7 (0,14 %) | 1,1 | 1 |
| `c2:3`, GC-E3 éq. | 99,9 % | 12 | 0 | 0 | 0 |
| `c4:3`, `c8:0` (GC-E3, GC-E2), `c2:0` (GA-E3), tous types de GC-E2 éq. | 0 % | 1 089 à 23 490 | 0 (aucun bloc décodé après la 40e itération) | 0 | 0 |

(Les valeurs « attendu » sont calculées avec le même 16,3 % estimé sur ces données : c'est une cohérence,
pas une prédiction indépendante.) Par classe de pertes de l'ÉTAT (`coset/distant/sorties/*_trace.json`,
`taux_par_classe_de_pertes`) : 0 désaccord sur les états sans perte ; de l'ordre de 0,1 à 0,5 % des blocs
décodés sur les états entre 0 et 100 % de pertes exclus. N₅₀ ne suit pas les pertes moyennes du type
mais la part de ses états proches du seuil : GA-E3 `c2:3` (87 % de pertes) en a peu, ses états étant
soit presque tous décodés, soit presque tous perdus.

## 8. Constat annexe : rejeu Linux de GA-E3 différent du rejeu Windows gelé (DIAGNOSTIC)

À options égales, le rejeu Linux (commit gelé, 4 fils) de GA-E3 diffère de la sortie Windows gelée :
`frames.csv`, colonne `rms_px`, images 568 et 662 (Linux 0,746 et 0,756, Windows 0,745 et 0,758) ;
`observations.csv` 2 lignes (erreurs jusqu'à 7 bits, erreurs de pilotes 3) ; 11 états dont les
erreurs dures diffèrent (`states.csv` et `state_obs.csv`, jusqu'à 101 bits ; `mi_etat_bits` de ces
11 états jusqu'à 1,7e-4) ; 15 GMI d'état (`gmi_affiche_bits` de `states.csv`) écartées jusqu'à
1,7e-4 ; `iter_sum` de 11 lignes de `state_codes.csv` ; `zones.csv` 38 lignes et `zones_etats.csv`
133 lignes (erreurs, jusqu'à 49 et 48 bits) ; produit de l'état 3909473646 : 55 blocs décodés au lieu
de 56 (un bloc `c2:3` de plus non convergent) ; `fast_decode.identical` 1 080 / 1 081 ; les GMI PAR
TYPE restent à 1e-6 près (Linux contre Windows : `c2:3` 0,6825780 contre 0,6825776 ; `c2:0` 0,6807844
contre 0,6807846) ; `mi_obs_bits`, `mi_state_bits`, `ber_hard` à 2e-7 près
(`coset/distant/sorties/cmp_GA-E3_eq_trace_vs_windows.json`). Le désaccord en coset (état 3909474143, bloc 41) est
identique. Sur GC-E3 (avec égaliseur) et GC-E2 (avec et sans), les sorties sont identiques à l'octet
hors durées.

Conséquence : l'équivalence Linux / Windows établie par la préparation pour GC-E1 et GC-E3 ne vaut pas
pour toutes les prises ; un rejeu fait sur une autre plateforme que le verdict peut, sur une prise au
seuil, échouer au contrôle `identical` = `compared`. Cause : HYPOTHÈSE, la même que la préparation
(§ 5.2 de `preparation/PREPARATION.md` : fonctions mathématiques de la bibliothèque du système dans le front
géométrique, ou génération de code propre à la cible) ; NOT RUN : localisation de la première valeur
qui diffère.

## 9. Propositions de correction (hors dépôt, NON appliquées)

Fichiers : `patch_non_appliques/a_code_retour_coset.patch` (sur `crates/fast/labreplay/src/ff1run.rs`) et
`patch_non_appliques/ab_coset_mot_emis.patch` (a + b sur le même fichier, avec un test unitaire `coset_tests` dans
`ff1run.rs`, plus le nouveau test `crates/softfec/tests/coset_egalites.rs`). Ils s'appliquent par
`patch -p1` (ou `git apply`) sur l'arbre du commit `ec2a81c`. Aucun ne modifie le code du produit
(`vq-softfec`, `vq-fast`, `vorqalux`) : seul l'outil de rejeu change ; un test est ajouté dans
`crates/softfec/tests`. Version corrigée après relecture (§ 13) ; les versions d'origine sont gardées
dans `patch_non_appliques/avant_correction/`.

### 9.1 (a) Code de retour distinct

- L'écart de chaque état est séparé en deux : **écart de chaîne** (`real_diff > 0`, étalonnage différent,
  charge fausse, décomptes différents) et **écart du seul coset** (`coset_seulement`, `produit_seulement`,
  ou `coset_und ≠ lost_crc`, sans écart de chaîne).
- Avec `--fast-decode`, l'écart du produit rejoué au rapport comparé (états en commun dont les
  décomptes diffèrent, `compared − identical`) est publié dans `agreement.fast_decode_differ` ; non
  nul, il interdit d'attester la chaîne, donc les codes 7 et 8. (Correction de relecture : la première
  version ne le lisait pas et rendait 7 sur GA-E3 rejoué sous Linux, avec 1 080 / 1 081.)
- `verdict.json` : `agreement.states_disagree` garde son sens (somme) ; ajout de
  `agreement.states_disagree_chain`, `agreement.states_disagree_coset_only` et
  `agreement.fast_decode_differ` ; par type, ajout de `coset_only_blocks`, `product_only_blocks`,
  `states_disagree_coset_only`. `summary.txt` les écrit.
- Codes : **4** s'il y a un écart de CHAÎNE, ou un écart du seul coset avec `fast_decode_differ` > 0 ;
  sinon **7** (« RÉFÉRENCE COHÉRENTE, ÉCART DU SEUL REJEU EN COSET (rejeu réel identique au produit
  rejoué, produit rejoué identique au rapport fast-decode ; … ) ») ou **8** (même chose avec une
  référence partiellement incohérente) ; 0, 3, 5, 6 inchangés (sans écart en coset, un
  `fast_decode_differ` non nul laisse le code 0 ou 6, comme au commit gelé, et reste contrôlé par le
  bilan). Les codes 7 et 8 ne sont pas utilisés aujourd'hui (1 = erreur ; 0, 3, 4, 5, 6 pris).

### 9.2 (b) Rejeu en coset fidèle bloc pour bloc

Pour le code AFFICHÉ, le mot émis est connu : `c = t ⊕ s`. La fonction `coset_stream` ramène les LLR par
`s` seulement (exactement l'entrée du décodeur de `BlockCodec`, `−128` lu `−127`) et `decode_int_target`
juge « décisions = `c` ». Même décodeur, même règle d'égalité que le produit : l'issue et le nombre
d'itérations sont ceux du décodage LDPC de `BlockCodec`, bloc pour bloc (preuve : entrées identiques,
décodeur déterministe ; sans le CRC, qui ne peut que refuser un mot convergé, ce que compte déjà
`coset_und ≠ lost_crc`). Les codes non affichés gardent le mot nul : les bits affichés n'y sont pas un
mot de code ; leur biais pessimiste reste, documenté dans le commentaire (une variante possible :
viser un mot de code pseudo-aléatoire de chaque code, comme `--chain-coset`, que l'outil sait déjà
produire ; non proposée ici, à citer comme alternative pour tous les codes).

**Mesure du biais conservée (correction de relecture).** (b) seul supprimerait la mesure du biais du
mot nul, qui touche encore les codes non affichés : la comparaison coset / produit du code affiché
deviendrait redondante avec `real_block_diff`, et c'était le seul endroit où ce biais se mesurait sur
capture réelle. La version corrigée de (b) garde donc, pour le code affiché et l'étalonnage figé, le
décodage AU MOT NUL à côté, publié par type sans effet sur le code de retour : `verdict.json` →
`types[].coset_mot_nul_corrects`, `coset_mot_nul_mots_faux`, `produit_seulement_mot_nul`,
`coset_seulement_mot_nul`, `etats_ecart_mot_nul` (nuls ailleurs), et une ligne par type dans
`summary.txt`. Coût : un décodage de plus du code affiché par état. Les deux flux sont produits par
des fonctions pures (`emitted_word_stream`, `zero_word_stream`), que le test unitaire `coset_tests`
compare bloc pour bloc à `decode_blocks` (§ 9.3).

Garder (a) avec (b) : le code 7 devient alors le signal d'un défaut de l'outil (il ne doit plus sortir).

### 9.3 Épreuve des correctifs corrigés (machine de calcul, copies neuves des sources gelées)

Version corrigée après relecture, éprouvée le 2026-12-07 par `coset/scripts/verif_correction.sh` (4 fils ;
journaux `coset/distant/journaux/verif_correction.log` et `test_coset_tests.log`). Rejeux de captures
réelles : DIAGNOSTIC (binaire hors gel) ; tests : SIMULATION.

| Épreuve | Résultat |
|---|---|
| `patch -p1` des deux fichiers sur une copie neuve de `ec2a81c` | s'appliquent sans décalage ; le test créé est identique au fichier livré `patch_non_appliques/coset_egalites.rs` |
| Construction de `ff1-labreplay` avec (a), avec (a)+(b) (4 fils, hors ligne) | 31,1 s et 31,6 s, sans avertissement |
| `cargo test --release -p vq-softfec --test coset_egalites` (avec (a)+(b)) | 1 réussi, 1 ignoré (exploration) ; 4,1 s ; 50 itérations : 1 812 réels réussis, 1 811 au mot nul (1 écart), mot émis 0 écart ; 8 itérations : 230 contre 214 (16 écarts), mot émis 0 écart |
| `cargo test --release --bin ff1-labreplay coset_tests` (avec (a)+(b)) | 1 réussi ; 512 blocs (8 états de 64 blocs, cellules permutées) ; chaîne réussie 468 ; issue, convergence et itérations de `emitted_word_stream` + `decode_int_target` égales à celles de `decode_blocks` sur chaque bloc ; 0 bloc réussi au seul mot nul |
| GC-E2 sans égaliseur, binaire (a) | **code 7** ; `states_disagree` 9 dont chaîne 0, coset seul 9 ; `fast_decode_differ` 0 (option absente) ; `c2:2` : `product_only_blocks` 9 ; `produit_rejeu.csv` et `types_rejeu.csv` identiques à ceux de la première version de (a) |
| GC-E2 sans égaliseur, binaire (a)+(b) | **code 0**, 0 état en désaccord ; au mot nul, `c2:2` : `produit_seulement_mot_nul` 9 (9 états), `coset_seulement_mot_nul` 0, mots faux 0 ; autres types 0 ; `produit_rejeu.csv` et `types_rejeu.csv` identiques à ceux de la première version de (a)+(b) |
| GC-E3 et GA-E3 avec égaliseur | § 9.4 |

Les décomptes du test `coset_egalites.rs` cités ici sont ceux de la version livrée, retrouvés par la
relecture (`relecture_coset/journaux/verif_ab.log`) puis par `verif_correction.log`. Le journal archivé
d'abord, `coset/distant/journaux/verif_patchs.log`, est celui d'une version ANTÉRIEURE du test (canal
gaussien : « réel 1747 ; mot nul 1745 ; désaccords 2 ») : il ne porte pas ces chiffres.

Le test `coset_egalites.rs` (canal ENTIER : LLR `±6` plus somme de 4 entiers de `[−4, 4]`, aucun
flottant, donc mêmes décomptes sur toute plateforme ; LDPC(2016, 1008) ; 2 000 blocs) fige : (1) « mot nul
réussi ⇒ réel réussi » pour chaque bloc ; (2) le décodage vers le mot émis a l'issue ET les itérations de
`BlockCodec` pour chaque bloc (0 écart) ; (3) le défaut existe, exigé à 8 itérations (16 blocs) et
seulement affiché à 50 (1 bloc sur 2 000 : trop rare pour une assertion robuste). Il réimplémente la
cible au lieu d'appeler l'outil de rejeu ; c'est le test unitaire `coset_tests` de `ff1run.rs` (ajouté
par la version corrigée de (b)) qui exerce les fonctions réelles du rejeu, sans viser les égalités en
particulier.

### 9.4 Épreuve sur les prises 1920 × 1080 (DIAGNOSTIC)

Binaires corrigés, mêmes options que `decoder.sh`, 4 fils, machine de calcul :

| Prise, binaire | Code | `states_disagree` ; dont chaîne ; dont coset seul | `fast_decode` identiques / comparés | Par type : `product_only_blocks` (états) | Au mot nul (b) : `produit_seulement_mot_nul` (états) | Autres sorties |
|---|---|---|---|---|---|---|
| GC-E3 avec égaliseur, (a) (468 s) | **7** | 12 ; 0 ; 12 | 1 161 / 1 161 | `c2:2` : 14 (12) ; `c2:3`, `c4:3`, `c8:0` : 0 | sans objet | `produit_rejeu.csv`, `types_rejeu.csv`, `gmi.csv`, `states.csv` identiques à la première version de (a), elle-même identique à la sortie Windows gelée hors durées et chemin |
| GC-E3 avec égaliseur, (a)+(b) (493 s) | **0** | 0 ; 0 ; 0 | 1 161 / 1 161 | 0 partout | `c2:2` : 14 (12) ; autres : 0 ; mots faux 0 | `produit_rejeu.csv`, `types_rejeu.csv`, `gmi.csv`, `states.csv`, `state_codes.csv` identiques au rejeu « cible » du § 6.1 |
| GA-E3 avec égaliseur, (a) (518 s) | **4** | 1 ; 0 ; 1 | **1 080 / 1 081** (`fast_decode_differ` 1) | `c2:3` : 1 (1) ; `c2:0` : 0 | sans objet | identiques à la première version de (a) ; verdict « … le produit rejoué diffère du rapport fast-decode sur 1 états : chaîne non attestée » |
| GC-E2 sans égaliseur, (a) (387 s) | **7** | 9 ; 0 ; 9 | option absente | `c2:2` : 9 (9) ; autres : 0 | sans objet | § 9.3 |

Avec la PREMIÈRE version de (a), GA-E3 rendait 7 alors que `fast_decode.identical` valait 1 080 pour
1 081 comparés (front Linux, § 8) : la chaîne rejouée n'était PAS celle du verdict, et le code 7 ne
pouvait pas l'attester (constat de relecture). La version corrigée rend 4, comme attendu avant le
calcul. Le correctif (a) retrouve sur les pièces de la séance les écarts publiés (12, 1 et 9 états) ;
il rend le nouveau code quand la chaîne est attestée (GC-E3, GC-E2), comme le demande le critère de
REC-G-04 ; (a)+(b) rend 0, et la colonne au mot nul retrouve les 14 et 9 blocs du biais.

## 10. Règle de recevabilité par type : proposition datée du 2026-12-07 (à décider par le propriétaire)

Proposition pour un FUTUR registre (aucun effet sur la séance du 2026-12-06 ni sur `registre_G.json`) :

> **Clause (a), recevabilité, par type.** La GMI avec égaliseur (`gmi_cellules_codees_bits` de
> `ff1run_eq/types_rejeu.csv`) juge la clause (a) pour le type T de la prise P si et seulement si :
> 1. *(chaîne de la GMI attestée, pour la prise)* `ff1run_eq/verdict.json` porte `egaliseur` = oui ;
>    `fast_decode.neighbor_eq` vrai, `identical` = `compared` > 0, rapport = `<P>/dec_eq/rapport` ;
>    `agreement.real_block_diff` = 0, `calib_diff` = 0, `product_wrong_payload` = 0
>    (`states_disagree_chain` = 0 avec l'outil corrigé) ; `exit_code` ∈ {0, 6, 7, 8} ;
> 2. *(le type est mesuré)* T a au moins un état évalué et au moins 10⁶ cellules codées
>    (`cellules_codees_gmi` ; seuil proposé, à fixer) ;
> 3. *(rejeu sur la plateforme du verdict)* le rejeu est fait par le binaire gelé, sur la plateforme qui
>    a rendu le verdict ;
> 4. *(écart du rejeu en coset)* il n'entre PAS dans la recevabilité de la GMI, qu'il ne peut pas changer ;
>    il est publié par type. Avec un outil qui porte la correction (b), il doit être nul : un écart non
>    nul signale un défaut d'outil et rend non recevable la GMI du SEUL type où il apparaît, jusqu'à
>    explication. Avec un outil au mot nul (comme le binaire gelé de G), l'écart est toléré s'il va dans
>    le seul sens « produit seulement », sans mot faux (`coset_mots_faux` = 0), et s'il ne dépasse pas
>    max(3 ; 1 % des blocs décodés du type) : seuil calibré sur les prises de G (taux maximal 0,35 %,
>    GC-E2 sans égaliseur), donc choisi APRÈS avoir vu ces données, à revalider sur d'autres prises
>    avant de le figer.
>
> Une prise qui manque le point 1 reste « non jugeable (a) » pour tous ses types, comme aujourd'hui.

Clause transitoire possible, pour des pièces produites par un outil antérieur à (a) (à décider avec le
reste) : le point 1 est aussi tenu par `exit_code` 4 si `real_block_diff` = `calib_diff` =
`product_wrong_payload` = `counts_mismatch` = 0, `identical` = `compared` > 0, et si l'écart en coset
va dans le seul sens « produit seulement » (aucun bloc dans `coset_seulement` de `produit_rejeu.csv`).

En information seulement (ne change RIEN au verdict ; aucune décision n'est prise ici) : appliquée
LITTÉRALEMENT aux pièces gelées de G, cette règle échoue au point 1 pour GC-E3 et GA-E3 (`exit_code`
4, hors de {0, 6, 7, 8} ; pas de champ `states_disagree_chain`). Elle demanderait un rejeu par l'outil
(a) sur la plateforme du verdict, c'est-à-dire sous Windows : NOT RUN. Sur la machine de calcul (rejeu
Linux, binaire hors gel, DIAGNOSTIC, § 9.4), GC-E3 tiendrait les points 1 et 2 (code 7 ; 1 161 /
1 161) mais pas le point 3 ; GA-E3 ne tient pas le point 1 (1 080 / 1 081, code 4 avec la version
corrigée de (a)). Seule la clause transitoire, si elle était adoptée, rendrait recevables les pièces
gelées de GC-E3 et GA-E3 (exit 4, `real_block_diff` 0, étalonnages 0, charges fausses 0, 1 161 / 1 161
et 1 081 / 1 081 au registre, 14 et 1 blocs « produit seulement », aucun « coset seulement » ; point
4 : sous max(3 ; 1 % de 8 320 et de 5 128, blocs décodés au registre)) ; elle redonnerait la « lecture hors règle » déjà publiée
au § 5 de `G_seance.md` (`c4:3` et `c8:0` admis en GC-E3, `c2:0` en GA-E3 ; G-C P = 7,2, G-A P = 4,4).
Cette lecture reste hors règle ; ce n'est pas le verdict.

## 11. Points ouverts

1. **Décision du propriétaire** sur la règle du § 10 (y compris la clause transitoire), et sur les
   correctifs (a) et (b) (REC-G-03, REC-G-04) ; si (b) est retenu, réécrire en conséquence le § 2.1 de
   `research/lab/docs/CODES.md` (exactitude « aux égalités près ») et le commentaire d'en-tête de `ff1run.rs`.
   Rejeu par l'outil (a) sous Windows, plateforme du verdict, des prises GC-E3 et GA-E3 : NOT RUN
   (poste local exclu des calculs lourds dans ce lot).
2. **Biais du mot nul sur les codes non affichés** (NET*(E1), lecture « pertes du rejeu en coset » de
   G-A : code 3 refusé par (c), 366 / 15 399 blocs perdus, borne 0,0259 > 0,02) : NOT RUN. Pour que la
   borne passe sous 0,02, il faudrait de l'ordre d'une centaine de blocs perdus de moins (CALCUL
   approché) ; le taux mesuré ici (≤ 0,35 % des blocs décodés) rend cette explication peu vraisemblable
   (HYPOTHÈSE). Expérience qui trancherait : rejouer GA-E1 `--codes tous` avec une trace qui vise un mot
   de code pseudo-aléatoire pour chaque code non affiché. La version corrigée de (b) garde la mesure du
   biais sur le code affiché de chaque prise (colonnes au mot nul, § 9.2), ce qui permettra de suivre
   ce taux d'une prise à l'autre ; elle ne mesure pas directement les codes non affichés.
3. **Plateforme** (§ 8) : localiser la première valeur du front qui diffère entre Linux et Windows sur
   GA-E3 (images 568 et 662) ; NOT RUN (binaire modifié, vidage par image). Tant que ce n'est pas fait,
   le point 3 de la règle proposée impose de rejouer sur la plateforme du verdict.
4. **Équivalence Linux / Windows non vérifiée** sur GC-E1 sans égaliseur, GC-E3 sans égaliseur, GC-E4,
   GC-E5, GC-E5p et GA-E1 (NOT RUN dans ce lot ; la préparation n'a vérifié que GC-E1 et GC-E3 avec
   égaliseur).
5. Le plafond de 50 itérations du produit n'est pas en cause : il est le même des deux côtés. Relever ce
   plafond dans le produit changerait ses performances et n'est pas proposé.
6. Le seuil de 10⁶ cellules codées et la tolérance max(3 ; 1 %) du § 10 sont calibrés sur G : à
   revalider sur d'autres prises avant tout nouveau registre. Le facteur 0,16 du § 7.1 est estimé sur
   les mêmes données (cohérence, pas prédiction indépendante).
7. Que les bits en égalité soient des bits de parité de degré 2 reste une HYPOTHÈSE (indice des bits
   non relevé).

## 12. Fichiers

Pièces archivées dans `research/reports/data/g_enquete_20261207/` ; chemins ci-dessous relatifs à ce
dossier, dont le `LISEZMOI.md` dit d'où vient chaque sous-dossier et ce qui n'est pas archivé.

- `research/reports/G_enquete_coset.md` : ce rapport.
- `patch_non_appliques/a_code_retour_coset.patch`, `patch_non_appliques/ab_coset_mot_emis.patch` :
  propositions corrigées (NON appliquées) ; `patch_non_appliques/coset_egalites.rs` : le test de `vq-softfec` seul. Les deux `.patch`
  s'appliquent sans décalage au commit gelé (construits et testés, § 9.3) et, à blanc, au `ff1run.rs`
  de HEAD (`e33e15e`, copie hors dépôt, le 2026-12-07). Ils se régénèrent par
  `coset/scripts/faire_patchs.py patch` à partir de `git show ec2a81c:crates/fast/labreplay/src/ff1run.rs`
  placé dans `patch/orig/`, puis `diff -u` (copies intermédiaires non conservées : le fichier gelé
  contient des tirets cadratins retirés depuis du dépôt).
- `patch_non_appliques/avant_correction/` : versions d'origine des deux `.patch`, du test et de `faire_patchs.py`.
- `coset/scripts/` : `patch_diag.py` (ajouts de diagnostic, hors gel), `build_diag.sh`, `rejouer_diag.sh`,
  `file_attente.sh`, `analyser_trace.py`, `faire_patchs.py`, `verif_patchs.sh` (première version),
  `verif_correction.sh` (version corrigée), `patch_a_E3.sh` ; `r.sh` (lanceur d'accès à la machine
  de calcul, qui lit la commande d'accès dans le fichier de séance) n'est pas archivé.
- `coset/distant/` (copies assainies des sorties de la machine de calcul : chemins remplacés par `<séance>`,
  `<travail>`) : `sorties/<prise>_trace.json` (analyse de chaque trace), `sorties/cmp_*.json`
  (comparaisons fichier par fichier) ; `rejeu/<prise>/<variante>/` (`verdict.json`, `types_rejeu.csv`,
  `produit_rejeu.csv`, `summary.txt` ; variantes `eq_trace`, `eq_cible`, `brut_trace`, `brut_cible`,
  `eq_patch_a`, `brut_patch_a`, `brut_patch_ab` de la première version ; `eq_correction_a`,
  `eq_correction_ab`, `brut_correction_a`, `brut_correction_ab` de la version corrigée) ;
  `rejeu/<prise>/*.trace/blocs_trace.csv.gz` (une ligne par bloc) et `trajectoires.csv.gz` (itération
  par itération, blocs dont l'arrêt en coset diffère de l'arrêt réel), non archivés (fichiers
  compressés, restés hors dépôt et sur la machine de calcul) ; `journaux/` (dont
  `verif_correction.log` et `test_coset_tests.log`).
- Pièces de la relecture, citées au § 6.2 : `relecture_coset/` (`scripts/patch_egalite0.py`,
  `sorties/GC-E2_brut_egalite0/`, `sorties/GC-E3_eq_egalite0/`, `journaux/verif_ab.log`).
- Machine de calcul, sous `enquete_G/coset/` : `src/` (copie gelée + ajouts de diagnostic),
  `target-diag/`, `src-a/`, `src-ab/`, `target-a/`, `target-ab/`, `target-ab-ws/` (première version),
  `src2-a/`, `src2-ab/`, `target2-a/`, `target2-ab/`, `target2-ab-ws/` (version corrigée), `rejeu/`,
  `sorties/`, `journaux/`, `patch/` (avec `patch/avant_correction/`), `cargo-home/` (copie de celui de
  la préparation). Rien n'a été écrit ailleurs.

## 13. Corrections après relecture adverse (2026-12-07)

| Constat de la relecture | Vérification | Correction |
|---|---|---|
| L'expérience « mot émis » était dite séparatrice alors que l'accord y est acquis par construction | FONDÉ : avec cette cible, le coset reçoit l'entrée de `BlockCodec` et passe par le même décodeur ; pièces de l'expérience d'intervention relues (`produit_rejeu.csv`, `verdict.json`, `types_rejeu.csv` : seuls `coset_ok`, `coset_block_diff`, `states_disagree` changent) | § 1 et § 6 réécrits : cause établie par le miroir (§ 5.1) et l'intervention de la relecture (§ 6.2) ; le § 6.1 devient un contrôle de cohérence |
| Le code 7 du patch (a) ignorait l'écart au rapport `--fast-decode` (GA-E3 : 7 avec 1 080 / 1 081) | FONDÉ : au commit gelé, `identical` n'entre pas dans le code de retour ; `coset/distant/rejeu/GA-E3/eq_patch_a/verdict.json` portait 7 et 1 080 / 1 081 | patch (a) corrigé (`fast_decode_differ`, code 4 dans ce cas) ; rejoué : GA-E3 → 4, GC-E3 et GC-E2 → 7 (§ 9.1, § 9.4) |
| L'application « en information » de la règle au § 10 était fausse à la lettre | FONDÉ : pièces gelées à `exit_code` 4, sans `states_disagree_chain` ; rejeux (a) seulement sous Linux ; GA-E3 1 080 / 1 081 sous Linux | § 10 réécrit ; clause transitoire proposée, explicitement à décider |
| (b) supprimait la seule mesure du biais du mot nul sur capture réelle | FONDÉ | (b) garde le décodage au mot nul du code affiché comme colonnes publiées sans effet sur le code de retour ; rejoué : 14 (GC-E3) et 9 (GC-E2) blocs « produit seulement » au mot nul, code 0 (§ 9.2, § 9.3, § 9.4) |
| Trou dans la déduction du § 3.3 ; ligne du § 5.3 nulle par construction | FONDÉ : un arrêt réel antérieur sur un autre mot de code laisse le coset continuer | § 3.3 et § 1 nuancés (0 cas : aucun CRC faux, aucune charge fausse, aucun mot faux) ; § 5.3 annoté ; commentaire du test corrigé |
| Journal du test archivé d'une version antérieure ; test fragile ; le test ne touche pas les fonctions du rejeu ; « aucun ne touche au produit » | FONDÉ (journal `verif_patchs.log` : « réel 1747 ; mot nul 1745 ») | test : assertion du défaut à 8 itérations seulement ; test unitaire `coset_tests` ajouté dans `ff1run.rs` sur les fonctions réelles ; journaux archivés ; § 9 reformulé |
| § 8 minimisait l'écart Linux / Windows de GA-E3 | FONDÉ (`cmp_GA-E3_eq_trace_vs_windows.json`) | § 8 et § 1 complétés |
| Étiquette « TEST » hors liste ; seuil dit « écrit d'avance » ; `main.rs` diffère aussi de HEAD | FONDÉ (`git diff ec2a81c HEAD` : ligne 1 de `main.rs`) | étiquettes remplacées (DIAGNOSTIC, SIMULATION) ; § 10 point 4 et § 11 point 6 ; § 3 complété |

Aucune conclusion de l'enquête n'est réfutée par la relecture : la cause reste établie, sur des
preuves plus fortes ; le verdict de la séance reste inchangé.
