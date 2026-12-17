# FF1, lot L8b : front temps réel du récepteur, dispersion, épinglage, coût du recalage (PC seulement)

Date : 2026-12-04 (soir), corrigé après relecture le 2026-12-05 (§ 6 bis, § 12). Base :
commit 11b7884 (lot L8a). Rien n'a tourné sur le téléphone :
**tout coût sur l'appareil est NOT RUN.** Machine : ce PC (i9-13980HX, 8 cœurs P à 2 fils SMT =
fils logiques 0 à 15, classe d'efficacité 1 ; 16 cœurs E = fils logiques 16 à 31, classe 0 ;
topologie lue par `GetLogicalProcessorInformationEx`), Windows 11, binaires release portables
(x86-64 de base, sans `target-cpu`). Toutes les mesures de durée : session Windows
DÉVERROUILLÉE (`LogonUI` absent, relevé avant chaque essai), drapeau `MESURE_EN_COURS_A` posé,
protocole de politesse respecté (une attente de 380 s sur `CALCUL_LOURD_B` de l'autre agent).

Étiquettes : TEST (code exécuté sur ce PC), REJEU (images réelles de la rafale F-r3 rejouées hors
ligne ou cadencées), SIMULATION (caméra synthétique), CALCUL, NOT RUN.

Jeu réel unique : F-r3 de la séance B (code 3, rendement 2/3, tenue 6 = 20 états/s, 932 images
3840 × 2160, cadrage 0,964 ; hors ligne : 621 états, 36 639 / 36 639 blocs, SHA-256
8c12a893…955a). Pièces : `research/reports/data/ff1_L8b/`.

## 0. Résumé

- **Cause de la dispersion d'un essai à l'autre : ÉTABLIE pour les séries instrumentées de ce
  lot** (cause PROBABLE de la dispersion « ×1 tenu 2 fois sur 5 » du lot L8a, dont les essais
  n'étaient pas instrumentés et tournaient sur une machine chargée). Non épinglés, les fils du
  pipeline sont placés par Windows tantôt sur les cœurs P, tantôt sur les cœurs E de ce
  processeur hybride ; sur un cœur E chaque image coûte ≈ 2,1 fois plus (front p50 54 ms contre
  28 ms). Conséquence sur ×1 : à 2 fronts, perdu quand la plupart des images (≈ 730 sur 932 ou
  plus) sont démodulées sur cœur E, tenu quand ≈ 400 à 530 y passent ; à 3 fronts, tenu même
  tout sur cœur E (3 essais sur 3, épinglés E). Relevé image par image du cœur de démodulation
  (TEST, REJEU F-r3). Ce qui décide Windows : non établi.
- **Cause de p95 ≈ 2,3 × p50 dans un essai : ÉTABLIE.** Les images ANCRES du recalage amorti
  (35 % des images) portent seules le recalage (34 ms sur cœur P) : p95 = coût d'une ancre.
  Ni la copie de l'image (≤ 1,4 ms p50), ni les migrations entre cœurs de même classe, ni un
  bridage de fréquence n'expliquent la dispersion.
- **Épinglage** (`fast-decode --realtime --pin p-cores`, `--pin-front/--pin-calib/--pin-ldpc`,
  `--thread-priority`, `--high-qos` ; Windows et Linux/Android, sans dépendance) : supprime le
  tirage au sort (0 image sur cœur E dans les 72 essais épinglés de la campagne d'origine et
  dans les 104 de la campagne de correction).
- **Recalage − 32 % sans changer un bit** (34,4 → 23,2 ms par ancre, front moyen 37,8 → 33,7 ms
  par image, p95 65 → 53 ms) : hors ligne, sorties identiques au bit près à l'ancien binaire sur
  F-r3 ; en temps réel, 112 essais tenus sans dégradation donnent des états identiques. Deux
  tentatives sur l'échantillonnage (partie entière sans appel au CRT) ont été PLUS LENTES :
  rejetées ; l'échantillonnage (≈ 12 ms par image) n'est pas réduit.
- **Marge : la cible ≥ 3 N'EST PAS ATTEINTE.** Chiffres à retenir : campagne de correction
  (§ 6 bis, 168 essais dos à dos, 8 par réglage et par vitesse, binaire FINAL, banc muni d'une
  lecture anticipée) : **3 fronts épinglés sur les cœurs P : marge 2** (×1, ×1,25, ×1,5 et ×2
  tenus 8 fois sur 8 chacun ; ×2,5 jamais, 0 sur 8, fronts occupés à 92 à 94 %) ; 3 fronts non
  épinglés : 1,5 (×2 : 0 sur 8), comme le binaire d'avant à 3 fronts (1,5) ; 2 fronts épinglés :
  ×1 à ×1,5 tenus 8 sur 8 ici, mais ×1 tenu 24 fois sur 26 toutes séries cumulées (dont un
  échec de la relecture sans arrêt du lecteur) : pas de marge ≥ 1 établie au sens strict (×2 non
  rejoué : 0 sur 5 dans la campagne d'origine, fronts à 97 %).
  Les marges de la campagne d'origine (§ 6 : « 1,5 à 3 fronts », « ×1,5 tenu 5 sur 5 à 2 fronts
  épinglés ») ne s'étaient PAS reproduites à la relecture (arrêts du lecteur du banc) : elles ne
  sont plus les chiffres à retenir. Rien n'a tourné sur le téléphone.

## 1. Protocole de rejeu répétable

Scripts (copiés dans `data/ff1_L8b/protocole/`, exécutés depuis le dossier de travail du lot) :

- `essai.sh ÉTIQUETTE BINAIRE VITESSE FILS_FRONT RÉSULTATS [options]` : relève l'état de la
  session (`tasklist | grep -i logonui`) et la charge du processeur pendant 3 s (`typeperf
  "\Processeur(_Total)\% temps processeur"`), lance `vorqalux fast-decode --capture F-r3
  --realtime --speed X --front-threads F --expect-sha256 …` (réglages par défaut sinon : 1 fil
  d'étalonnage, 2 LDPC, suivi des marqueurs, recalage amorti N = 2, files 3 / 4 / 4), relève
  PENDANT l'essai, chaque seconde, le « pourcentage de performances » de chaque fil logique
  (fréquence effective rapportée à la nominale), le « % de la limite de performances » et la
  charge totale ; garde `rapport/` (CSV, `summary.json`), supprime le magasin, ajoute une ligne
  au CSV de résultats (`extrait.py`).
- `serie.sh` / `serie2.sh PLAN RÉSULTATS` : attend l'absence de `CALCUL_LOURD_B` (20 min au plus),
  pose `MESURE_EN_COURS_A`, exécute le plan, retire le drapeau (aussi en cas d'erreur) ;
  `serie2.sh` suspend la série si la session se verrouille (aucune mesure verrouillée) ou si
  `CALCUL_LOURD_B` apparaît.
- `plan_marge.py` : plans DOS À DOS (à chaque tour, chaque vitesse, chaque réglage une fois).
- `analyse_images.py` : coût du front par image, par type (ancre du recalage amorti, image qui
  réutilise un champ), par image pleine ou à cheval (fraction de rangées propres du décodage hors
  ligne ≥ 0,9), par classe de cœur et par migration ; `synthese.py` : synthèse et marge.

Un essai à ×1 dure ≈ 36 s (31 s de capture + démarrage et vidage).

## 2. Mesure de départ (REJEU + TEST, binaire d'avant le lot, 10 essais)

`bin_avant` (compilé sur 11b7884), ×1, 2 fils de front, 16 h 46 à 16 h 52, session déverrouillée,
charge relevée avant l'essai 5,0 à 40,8 % (médiane 17,3 %). Pièce `rejeu_base_avant.csv`.

| | Valeur sur 10 essais |
|---|---|
| Temps réel tenu (0 état perdu ET 36 639 blocs) | **6 / 10** |
| États perdus (sur 621), triés | 0, 0, 0, 0, 0, 0, 3, 4, 5, 34 |
| Front p50 par image (ms) | médiane 43,2 [34,4 ; 59,0] |
| Front p95 (ms) | médiane 108,0 [94,1 ; 143,9] |
| Front max (ms) | médiane 147,6 [116,4 ; 191,8] |
| Étalonnage p50 / LDPC p50 (ms par état) | 15,4 [12,5 ; 22,2] / 21,2 [17,6 ; 29,3] |
| Copie du plan Y (8,3 Mo) p50 / max (ms) | 0,74 à 1,38 / 3,7 à 6,4 |

Les essais lents (front p50 ≥ 49 ms) sont aussi ceux où l'étalonnage et le LDPC sont lents
(19 à 22 ms et 25 à 29 ms) : tout le pipeline ralentit d'un bloc, pas seulement le front.

## 3. Pourquoi le coût varie : cause établie par la mesure

Binaire instrumenté (`bin_instr` : code d'avant le lot + relevés ; mêmes calculs) : pour chaque
image, fil de front, temps d'analyse et de démodulation, nombre d'observations démodulées, fil
logique au début et à la fin de la démodulation (`GetCurrentProcessorNumber`) et sa classe
(colonnes ajoutées à `images.csv`). Série dos à dos `avant` / `instr` / `instr --pin p-cores`,
4 tours, 19 h 22 à 19 h 30 (pièces `rejeu_instrumente.csv`, `couts_par_image_instrumente.csv`,
`images/*.images.csv`).

### 3.1 D'un essai à l'autre : les fils non épinglés tournent tantôt sur les cœurs E (PROUVÉ)

| Essai (×1, 2 fronts) | Images démodulées sur cœur E / P | Migrées pendant la démodulation | États perdus | Front p50 / p95 (ms) | Étalonnage / LDPC p50 (ms) |
|---|---|---|---|---|---|
| `instr` tour 1, non épinglé | **750 / 137** | 367 | 5 | 54,2 / 120,6 | 20,6 / 25,9 |
| `instr` tour 2, non épinglé | **762 / 136** | 287 | 5 | 54,0 / 119,8 | 20,4 / 25,8 |
| `instr` tour 3, non épinglé | 1 / 931 | 242 | 0 | 27,6 / 62,6 | 11,6 / 15,0 |
| `instr` tour 4, non épinglé | 0 / 932 | 275 | 0 | 27,5 / 62,3 | 11,7 / 14,9 |
| `instr --pin p-cores`, tours 1 à 4 | 0 / 932 (chaque fois) | 0 | 0, 0, 0, 0 | 28,3 à 29,7 / 63,6 à 71,4 | 12,1 à 14,2 / 15,5 à 17,2 |
| `avant`, tours 1 à 4 (non relevé) | - | - | 2, 4, 0, 0 | 54,4 ; 54,1 ; 32,5 ; 27,5 | 20,6 ; 20,4 ; 12,4 ; 11,6 |

Même image, même type, cœur E contre cœur P (essai `instr` tour 1, coût médian par image) :
image ancre 118,2 contre 58,0 ms (recalage 64,6 contre 32,2) ; image qui réutilise un champ
51,8 contre 25,3 ms (échantillonnage 31,6 contre 14,1) : **un facteur ≈ 2,1 entre un cœur E et
un cœur P**, sur tous les postes. Pendant ces essais, le pourcentage de performances moyen des
fils 16 à 31 (cœurs E) monte à 121 à 129 % (chargés) contre 77 à 80 % quand le pipeline est sur
les cœurs P ; le « % de la limite de performances » reste constant (86 %) dans tous les essais :
aucun indice de bridage thermique ou électrique qui distinguerait les essais lents.

Conclusion : dans ces séries instrumentées, la dispersion d'un essai à l'autre vient du
**placement des fils par l'ordonnanceur de Windows** (établi par intervention : épinglés sur les
cœurs P, 4 essais tenus sur 4 ; épinglés sur les cœurs E, front p50 ≈ 56 ms et ×1 tenu 1 fois
sur 3 à 2 fronts, §6). Quand il met la plupart des images sur les cœurs E, tout le pipeline est
≈ 2 fois plus lent et, à 2 fronts, ×1 est perdu ; à 3 fronts la capacité suffit encore (§6).
Pour la dispersion du lot L8a (2 essais tenus sur 5 au contrôle de l'orchestrateur, 6 sur 10
ci-dessus), c'est la cause **probable** seulement : ces essais n'avaient pas de relevé de cœur et
la machine était chargée par l'autre agent. Ce qui décide Windows à choisir les cœurs E ou P pour ce processus
de console (fenêtre au premier plan ou non, qualité de service, activité de l'utilisateur) n'est
**pas établi** : le basculement s'est produit au milieu d'une série, sans changement de notre
côté. Les migrations entre cœurs de MÊME classe (≈ 25 à 40 % des images non épinglées) ne coûtent
presque rien (cœurs P : 29,0 ms médian pour une image migrée contre 27,0 ms pour une image
stable, essai `instr` tour 4).

### 3.2 Dans un essai : p95 ≈ 2,3 × p50 à cause des images ancres (PROUVÉ)

Toutes les images de F-r3 n'ont qu'UNE observation démodulée (en tenue 6 au réglage temps réel).
Une image sur 2,85 environ (327 sur 932) est une ANCRE du recalage amorti (N = 2) : elle calcule le
champ de décalages, les autres le réutilisent. Sur cœur P (binaire instrumenté au code d'avant,
épinglé, 3 essais `v23_instrP_*`, médiane des 3 essais) :

| Type d'image | Images | Front, médiane par image (ms) | Recalage, moyenne | Échantillonnage, moyenne | Égalisation, moyenne |
|---|---|---|---|---|---|
| ancre | 327 | 63,6 | 34,4 | 15,8 | 6,2 |
| réutilise le champ d'une ancre | 604 | 27,8 | 0 | 12,0 | 4,8 |
| toutes | 932 | 29,0 (p50), 65,5 (p95) | 12,1 | 13,3 | 5,3 |

Le p95 du front est donc le coût d'une ancre ; le recalage d'une ancre coûte à lui seul plus
qu'une image ordinaire. Les images à cheval sur une transition (rangées propres < 90 %) coûtent
déjà moins (image qui réutilise : 18,0 ms médian contre 29,8 ms pour une image pleine, essai
`v23_instrP_1`) : le travail ne porte que sur leurs rangées propres ; la règle des ancres
(observation couvrant ≥ 50 % des rangées) place 311 des 327 ancres sur des images pleines.

### 3.3 Causes écartées par la mesure

- **Copie de l'image (8,3 Mo)** : p50 0,7 à 1,4 ms, max 2,9 à 6,4 ms par image : négligeable.
- **Retard de soumission** (lecture du disque, réveil) : p95 0,56 à 0,72 ms dans les séries des
  §2 et §3 (des arrêts du lecteur sont apparus pendant la campagne du §6 : voir §8).
- **Attentes d'ordre entre fils de front** : p50 et p95 nuls.
- **Fréquence du processeur** : voir 3.1 (pas de variation du compteur de limite).

## 4. Épinglage et priorité des fils (TEST)

`apps/cli/src/affinity.rs` (nouveau, seul module de `vorqalux` où `unsafe` est permis ; aucune
dépendance nouvelle, appels système déclarés à la main comme `crates/fast/devbench/src/sys.rs`) :

- Windows : `GetLogicalProcessorInformationEx` (classe d'efficacité de chaque cœur, rangs SMT ;
  fils logiques numérotés `64 × groupe + bit`), `SetThreadGroupAffinity` (cœurs d'un fil dans un
  seul groupe de processeurs, sinon refus signalé), `GetCurrentProcessorNumberEx` (même
  numérotation), `SetThreadPriority`, `SetThreadInformation` / `SetProcessInformation`
  (`PowerThrottling` : qualité de service haute). Au-delà de 64 fils logiques (plusieurs
  groupes) : code prévu, jamais exécuté (ce PC a un seul groupe de 32) ;
- Linux et Android : `sched_setaffinity`, `sched_getaffinity`, `sched_getcpu`, topologie lue dans
  `/sys/devices/system/cpu` : classe par `cpu_capacity` (sinon `cpuinfo_max_freq`), frères SMT
  par `topology/core_cpus_list` (sinon `thread_siblings_list`), restreinte aux cœurs EN LIGNE
  (`online`) et de l'affinité du processus ; priorité et qualité de service non réglées (refus
  signalé, jamais simulé). Corrigé après relecture (§12) ; jamais exécuté ;
- crochet `affinity::hook` branché sur `RealtimeConfig::on_thread_start` (plan posé par
  `affinity::install_scoped`, retiré par une garde à sa destruction, aussi sur les chemins
  d'erreur) ; sonde `affinity::current_cpu` branchée sur le nouveau `RealtimeConfig::cpu_probe`.

Options de `vorqalux fast-decode --realtime` : `--pin none|p-cores|p-cores-set|fastest|e-cores`
(`p-cores` : un cœur physique de la classe la plus rapide par fil, premiers fils logiques
d'abord, front puis étalonnage puis LDPC ; sur ce PC 2 + 1 + 2 fils → fils logiques 0, 2 | 4 |
6, 8), `--pin-front 0,2`, `--pin-calib 4`, `--pin-ldpc 6,8` (listes ou plages, prioritaires sur
la politique étage par étage), `--thread-priority normal|above|highest`, `--high-qos` (toutes
refusées sans `--realtime`, erreur d'usage, au lieu d'être ignorées). Le rapport
(`summary.json`) publie le plan, la topologie par classe, pour chaque fil les cœurs demandés,
les erreurs et le cœur observé, et les comptes `frames_on_fastest_class`,
`frames_on_slowest_class`, `frames_core_changed`. Défaut : aucun épinglage (comportement
inchangé).

Effet dos à dos (×1, 2 fronts, 4 tours, §3.1) : épinglé sur les cœurs P, **4 essais tenus sur
4**, front p50 28,3 à 29,7 ms quel que soit le placement que Windows aurait choisi ; non épinglé,
2 sur 4, front p50 27,5 à 54,2 ms. Épingler ne rend pas un cœur P plus rapide (essais
non épinglés tombés sur les cœurs P : 27,5 à 32,5 ms) : il supprime le tirage au sort. Écart
mesuré par la relecture, faible et inexpliqué (8 essais par réglage à ×1, dos à dos) : 2 fronts
épinglés P, front p50 27,0 ms [26,7 ; 33,3], contre 25,3 à 25,9 ms pour les essais non épinglés
tombés sur les cœurs P (échantillonnage médian 14,9 contre 14,2 ms) ; cause non établie (fils
SMT frères laissés libres ?), aucune conclusion n'en est tirée. Voir aussi §12.
`--high-qos` seul (3 essais, 19 h 34 à 19 h 43, binaire `v1` du §5.2) : toujours sur cœurs P,
mais les essais non épinglés de la même série l'étaient aussi : **effet non établi**.
`fastest` (ajoutée après la campagne, §8) : non mesurée.

## 5. Réduction du coût du front (TEST, REJEU ; identité vérifiée)

### 5.1 Recalage : projection vectorisable et constantes par tuile (RETENU)

`front::register` évalue pour chaque tuile 49 puis 81 décalages ; chaque évaluation projette
jusqu'à 256 cellules de pilotes par l'homographie, les lit (bilinéaire) et calcule une
corrélation. Changements, tous à opérations identiques dans le même ordre :

- centres des cellules de référence calculés une fois par tuile (au lieu d'une fois par
  évaluation) ;
- moyenne et somme des carrés des valeurs attendues calculées une fois par tuile
  (`PearsonRef`) ;
- projection de toutes les cellules par une boucle simple sans branche (`project_points`,
  écrite pour être vectorisable en SSE2 ; la vectorisation effective n'a PAS été vérifiée dans
  l'assembleur), puis lecture ; arrêt dès le premier point invalide (le score était NaN de toute
  façon). La part de chaque changement dans le gain n'a pas été mesurée séparément.

Gain dos à dos (×1, 2 fronts épinglés P, 3 tours alternés `instr` / `v2` / `v3`, 19 h 53 à 19 h 58,
pièces `rejeu_v2_v3.csv`, `couts_par_image_v2_v3.csv`, médiane [étendue] des 3 essais) :

| | Avant (`instr`) | Après (`v2`) |
|---|---|---|
| Recalage d'une ancre (ms, moyenne) | 34,4 [34,4 ; 35,3] | **23,2** [23,1 ; 23,4] (− 32 %) |
| Front d'une ancre (ms, médiane) | 63,6 [63,1 ; 65,0] | **51,6** [51,4 ; 52,7] |
| Front d'une image qui réutilise (ms, médiane) | 27,8 [27,3 ; 28,7] | 27,7 [27,6 ; 27,8] |
| Front moyen par image (ms) | 37,8 [37,6 ; 38,8] | **33,7** [33,7 ; 34,1] (− 11 %) |
| Front p50 / p95 par essai (ms) | 29,0 / 65,5 | 28,8 / **53,2** |

### 5.2 Partie entière sans appel de bibliothèque : DEUX ÉCHECS (rejetés)

Sur x86-64 de base, `f64::floor` est un appel à la fonction `floor` du CRT (vérifié dans
l'assembleur : `jmp floor`), deux fois par échantillon bilinéaire. Deux remplacements exacts au
bit près (tests) ont été mesurés dos à dos et **rejetés** :

- troncature par conversion entière (`v as i64 as f64` corrigée ; binaire `v1`, qui contenait
  aussi les constantes de `PearsonRef`) : échantillonnage 14,6 → 18,7 ms (médiane par image
  réutilisant un champ), recalage 34,6 → 38,3 ms par ancre (`rejeu_v1_floor.csv`, tours 2 et 3) :
  **plus lent** ;
- arrondi par ajout de 1,5 × 2⁵² : recalage 23,2 → 24,5 ms, échantillonnage + 0,3 à 0,5 ms
  (`rejeu_v2_v3.csv`) : **plus lent**.

La fonction `floor` du CRT n'est donc pas le poste limitant ; le coût de l'échantillonnage
(≈ 12 ms pour ≈ 1,1 million de cellules, ≈ 11 ns par cellule sur cœur P) reste **non expliqué**
faute de profileur sur ce PC, et n'a pas été réduit.

### 5.3 Pistes écartées sans code retenu

- **Un seul recalage par ancre** (les autres observations d'une ancre reprennent son champ) :
  codé comme option expérimentale puis RETIRÉ : sur F-r3 chaque image n'a qu'une observation
  démodulée, l'option n'aurait rien changé.
- **Recalage hors du chemin critique** (fil dédié, application différée) : non fait. Sur F-r3,
  il déplacerait 23 ms par ancre vers un autre fil sans réduire le calcul total, et changerait
  les bits des ancres (champ d'une ancre antérieure) ; un fil de front de plus (§6) obtient le
  même lissage sans changer un bit.
- Images à cheval : déjà réduites à leurs rangées propres (§3.2) ; rien de plus à gagner.

### 5.4 Non-régression (TEST, REJEU)

- **Hors ligne** (`fast-decode` sans `--realtime`, 32 fils, F-r3 complète) : `bin_avant` contre
  `bin_final` : `codes.csv` identique octet pour octet ; `etats.csv` (621 lignes) et `images.csv`
  (932 lignes) identiques sur toutes les colonnes hors durées (blocs, décodés, itérations
  moyennes et max, références d'accord, rangées propres, cellules observées…) ; SHA-256 du
  fichier identique ; 36 639 / 36 639 blocs. Pièce `identite_hors_ligne.txt`.
  `bin_final` (SHA-256 8d64423f…) précède le code final ; identité refaite sur le binaire FINAL
  (37a3b53f…, et sa variante de compilation b9bc7eeb…) : `identite_hors_ligne_final.txt`, même
  résultat (§ 7).
- **Temps réel sans surcharge** : 36 639 / 36 639 blocs dans chaque essai tenu (§6).
- **Tests unitaires d'équivalence** (`crates/fast/src/front.rs`, module `tests`, versions
  d'origine recopiées) : lecture bilinéaire, projection sans branche contre
  `Homography::apply` (dont dénominateur nul et NaN), corrélation à référence fixe contre
  `pearson`, recalage complet contre l'original sur un petit format synthétique bruité (scores de
  toutes les tuiles et décalages des tuiles estimées identiques au bit près).

## 6. Marges avant / après, campagne d'origine (REJEU + TEST) : HISTORIQUE, voir § 6 bis

**Avertissement (relecture)** : les marges de cette campagne ne se sont pas reproduites. Le
relecteur (72 essais dos à dos, 22 h 01 à 22 h 37, 4 essais par réglage à ×1,5) n'a tenu ×1,5 sur
tous ses essais avec AUCUN réglage (1 à 3 sur 4), chaque échec coïncidant avec un arrêt du
lecteur du brut (retard de soumission de 108 à 609 ms) alors que les fronts n'étaient occupés
qu'à 48 à 80 % ; il a aussi vu 2 fronts épinglés perdre des blocs à ×1 SANS arrêt du lecteur
(7 essais tenus sur 8). « Marge 1,5 », « ×1,25 et ×1,5 sûrs à 2 fronts » et « 1,5 hors
incident » sont donc RETIRÉS ; les chiffres à retenir sont ceux du § 6 bis. Le binaire mesuré
ici (`bin_final`, SHA-256 8d64423f…, compilé à 20 h 02) n'est pas non plus le code final.

Campagne dos à dos, 20 h 03 à 21 h 35, 198 essais, tous session déverrouillée, charge relevée
avant l'essai 1,9 à 16,8 % (médiane 5,3 %). Binaire d'avant (`bin_avant`, sans épinglage
possible) et binaire du lot (`bin_final`), 2 et 3 fils de front, avec et sans épinglage sur les
cœurs P (`--pin p-cores`) ; à chaque tour, chaque vitesse, chaque réglage une fois. Pièces
`rejeu_marge.csv` (un essai par ligne), `synthese_marge.csv`, `identite_temps_reel.txt`.

**Marge** (définition du lot L8a) : plus grand X tel que TOUS les essais à X et aux vitesses
inférieures n'ont perdu aucun état ET ont décodé 36 639 blocs (autant que hors ligne).

| Réglage | ×1 | ×1,25 | ×1,5 | ×2 | ×2,5 | ×3 | **Marge** |
|---|---|---|---|---|---|---|---|
| avant, 2 fronts, non épinglé | 9 / 10 (12 perdus) | 3 / 5 (13, 33) | 2 / 5 | 0 / 5 | - | - | **< 1** |
| lot, 2 fronts, non épinglé | 9 / 10 (3 perdus) | 3 / 5 (1, 2) | 2 / 5 | 0 / 5 | - | - | **< 1** |
| lot, 2 fronts, épinglé P | 9 / 10 (8 perdus, lecteur arrêté 0,7 s) | 5 / 5 | 5 / 5 | 0 / 5 | - | - | **< 1** |
| avant, 3 fronts, non épinglé | 10 / 10 | 5 / 5 | 3 / 5 | 1 / 5 | 0 / 5 | 0 / 5 | **1,25** |
| lot, 3 fronts, non épinglé | 10 / 10 | 5 / 5 | 5 / 5 | 1 / 5 | 0 / 5 | 0 / 5 | **1,5** |
| lot, 3 fronts, épinglé P | 10 / 10 | 5 / 5 | 4 / 5 (lecteur arrêté 140 ms) | 3 / 5 | 0 / 5 | 0 / 5 | **1,25** |
| lot, 4 fronts, épinglé P (exploratoire) | 3 / 3 | - | - | 1 / 3 (1 et 2 perdus) | 2 / 3 (3 perdus) | 1 / 3 (1 et 7 perdus) | 1 (3 essais seulement) |
| lot, 2 fronts, épinglé E (comparaison) | 1 / 3 (5, 10 perdus) | - | - | - | - | - | < 1 |
| lot, 3 fronts, épinglé E (comparaison) | 3 / 3 | - | - | - | - | - | - |

Coût du front, médiane [étendue] sur les essais à ×1 des p50 et p95 par essai (ms) :

| Réglage | Front p50 | Front p95 | Images démodulées sur cœurs E (médiane [étendue]) |
|---|---|---|---|
| avant, 2 fronts, non épinglé | 48,1 [27,9 ; 55,8] | 108 [63 ; 123] | non relevé |
| lot, 2 fronts, non épinglé | 45,9 [27,8 ; 54,9] | 96 [53 ; 111] | 422 [0 ; 768] sur 932 |
| lot, 2 fronts, épinglé P | 31,9 [28,9 ; 33,5] | 60,3 [54,6 ; 69,8] | 0 |
| lot, 3 fronts, non épinglé | 42,8 [27,6 ; 61,4] | 95 [52 ; 120] | 408 [0 ; 781] |
| lot, 3 fronts, épinglé P | 31,4 [29,2 ; 37,6] | 58,8 [54,4 ; 69,0] | 0 |
| lot, 2 fronts, épinglé E | 55,8 [47,1 ; 56,1] | 122 [99 ; 123] | 876 à 932 |

Lecture :

- **La cible de D6 (marge ≥ 3 sur PC) N'EST PAS ATTEINTE.** Dans cette campagne, ×3 n'a été
  tenu qu'une fois sur 3, avec 4 fronts épinglés sur les cœurs P, qui n'ont tenu ×2 qu'une fois
  sur 3 (1 et 2 états perdus) : à 3 essais par vitesse, ces proportions sont très incertaines.
  Les marges du tableau ne se sont pas reproduites (avertissement ci-dessus).
- **Épinglage** : il supprime la dispersion du coût (front p50 31 à 34 ms épinglé contre 28 à
  61 ms non épinglé à ×1) ; non épinglés, les fils du binaire du lot ont démodulé
  plus de 100 images sur cœur E dans 41 essais sur 60, et la MAJORITÉ des images (plus de 466
  sur 932, jusqu'à 781) dans 11 essais sur 60 seulement (chiffre « en majorité dans 41 sur 60 »
  de la première version : faux, corrigé) ;
  épinglés, 0 image sur cœur E dans les 72 essais. À 3 fronts, la capacité suffit même sur
  cœurs E jusqu'à ×1,5, d'où une marge égale ou meilleure sans épinglage sur cet échantillon :
  la différence entre 1,25 et 1,5 tient à un essai sur 5 (arrêt du lecteur), elle n'est pas
  significative.
- **Ce qui limite encore.** À 2 fronts épinglés et ×2, les deux fronts sont occupés à 96 à 98 %
  (CALCUL : 2 fils ÷ 33,7 ms par image = 59 images/s pour 60 demandées) : la capacité du front.
  À 3 fronts épinglés et ×2 : fronts occupés à 77 à 89 %, pertes lors de perturbations (arrêt du
  lecteur, autre charge sur la machine). À 4 fronts et ×3 : fronts à 86 à 90 % ET **fil
  d'étalonnage unique à 86 à 90 %**, les pertes viennent d'états abandonnés avant l'étalonnage
  (7 et 3 états, règle (4)) : l'étalonnage devient le goulot suivant. Plafond CALCULÉ à 3 fronts :
  3 ÷ 33,7 ms = 89 images/s, soit ×2,97 à 100 % d'occupation, inatteignable en pratique.
- **Identité en temps réel** : les 112 essais tenus SANS aucune dégradation (aucune image retirée
  ou refusée, aucune observation sautée, aucun LDPC plafonné) ont produit des `etats.csv`
  identiques (toutes colonnes hors durées : blocs, décodés, itérations moyennes et max,
  références) à ceux du binaire d'avant au même nombre de fronts, quel que soit l'épinglage ;
  621 états décodés comme hors ligne. Fichier reconstruit (SHA-256 identique) dans 164 essais
  sur 198, dont tous ceux jusqu'à ×1,5 (le carrousel rattrape les états perdus) ; les 34 autres
  (×2 à 2 fronts non épinglés, ×2,5 et ×3 : trop d'états perdus) finissent INCOMPLETE, jamais
  avec un fichier faux.
- Les essais ×2,5 et ×3 à 3 fronts (21 h 18 à 21 h 27) ont eu lieu sous une charge extérieure
  plus forte (charge avant jusqu'à 12,6 % ; fronts épinglés p50 jusqu'à 74 ms) : ils sont publiés tels
  quels.

## 6 bis. Marges de la campagne de correction (REJEU + TEST) : CHIFFRES À RETENIR

Campagne dos à dos du 2026-12-04, 23 h 21, au 2026-12-05, 0 h 39 : 168 essais, **8 par réglage et
par vitesse**, ordre des réglages tourné d'un cran à chaque tour (`protocole/plan_rot.py`,
`plan_c.txt`). Session déverrouillée avant chacun des 168 essais (`LogonUI` absent, colonne
`logonui`), drapeau `MESURE_EN_COURS_A` posé pendant toute la série, `CALCUL_LOURD_B` jamais
apparu, charge relevée avant l'essai 1,2 à 10,2 % (médiane 4,4 %). Binaires : `bin_avant`
(11b7884, SHA-256 c082687e…) et `bin_corr` = **code final du lot** (SHA-256 37a3b53f…, colonne
`sha_binaire` de chaque essai). Banc : lecture anticipée de 32 images (`--read-ahead 32`) pour
les réglages du lot, sauf `c3P0` (même réglage que `c3P` sans lecture anticipée, pour en mesurer
l'effet dos à dos) ; `bin_avant` n'a pas l'option. Un essai est « banc invalide » si son retard
de soumission maximal dépasse 100 ms. Pièces : `rejeu_correction.csv` (un essai par ligne, dont
`retard_soumission_max`), `synthese_correction.csv` (`protocole/synthese_c.py`),
`identite_temps_reel_final.txt`, `identite_hors_ligne_final.txt`.

| Réglage | ×1 | ×1,25 | ×1,5 | ×2 | ×2,5 | Marge stricte | Marge banc valide |
|---|---|---|---|---|---|---|---|
| `avant3` : avant, 3 fronts, non épinglé | 8 / 8 | 8 / 8 | 8 / 8 | 0 / 8 (60 à 100 perdus ; 1 banc invalide) | - | **1,5** | 1,5 |
| `c3` : lot, 3 fronts, non épinglé, lecture anticipée | 8 / 8 | 8 / 8 | 8 / 8 | 0 / 8 (12 à 39 perdus) | 0 / 8 (145 à 177 perdus) | **1,5** | 1,5 |
| `c3P` : lot, 3 fronts, épinglé P, lecture anticipée | 8 / 8 | 8 / 8 | 8 / 8 | **8 / 8** | 0 / 8 (0 à 9 perdus ; tous sous 36 639 blocs) | **2** | 2 |
| `c3P0` : lot, 3 fronts, épinglé P, SANS lecture anticipée | 8 / 8 | 8 / 8 | 8 / 8 | 7 / 8 (l'échec : lecteur arrêté 143 ms, banc invalide) | - | 1,5 | 2 |
| `c2P` : lot, 2 fronts, épinglé P, lecture anticipée | 8 / 8 | 8 / 8 | 8 / 8 | non rejoué | - | ≥ 1,5 | ≥ 1,5 |

Coût et occupation (médiane [min ; max] sur les 8 essais) :

| Réglage | Front p50 à ×1 (ms) | Front p95 à ×1 (ms) | Images sur cœurs E à ×1 | Fronts occupés à ×2 | Retard de soumission max, tous essais (ms) |
|---|---|---|---|---|---|
| `avant3` | 36,9 [34,5 ; 41,5] | 96,4 [94,5 ; 103,0] | non relevé | 0,93 [0,91 ; 0,94] | 3,1 à 320 (5 essais sur 32 au-dessus de 40) |
| `c3` | 36,6 [31,0 ; 45,5] | 88,4 [79,6 ; 94,0] | 335 [261 ; 559] sur 932 | 0,90 [0,89 ; 0,92] | 0,8 à 28 |
| `c3P` | 27,9 [27,5 ; 29,1] | 52,2 [50,8 ; 56,6] | 0 | 0,72 [0,69 ; 0,74] | 0,7 à 1,3 |
| `c3P0` | 27,8 [27,6 ; 28,5] | 52,9 [52,1 ; 54,0] | 0 | 0,72 [0,70 ; 0,74] | 2,6 à 143 (6 essais sur 32 au-dessus de 30) |
| `c2P` | 28,2 [27,4 ; 29,3] | 53,4 [51,9 ; 56,6] | 0 | (×1,5 : 0,77 [0,75 ; 0,79]) | 0,8 à 2,2 |

Lecture :

- **Marge retenue : 2 sur ce PC, avec 3 fronts épinglés sur les cœurs P** (8 essais sur 8 à
  chaque vitesse jusqu'à ×2). ×2,5 n'est jamais tenu : fronts occupés à 92 à 94 % (CALCUL :
  3 fronts ÷ ≈ 32 ms par image ≈ 94 images/s pour 75 demandées), 1 à 28 images retirées par
  essai. **La cible ≥ 3 n'est pas atteinte.**
- **Ce que l'épinglage apporte** (dos à dos, même binaire) : `c3P` 2 contre `c3` 1,5. Non
  épinglés, les fils du binaire du lot ont démodulé 213 à 608 images sur 932 sur cœur E selon
  l'essai et la vitesse (front p50 31 à 51 ms). Ce que le recalage accéléré apporte à la MARGE
  n'est pas isolé : `bin_avant` ne sait pas épingler, et à 3 fronts non épinglés les deux
  binaires ont la même marge (1,5) dans cette campagne (et non 1,25 contre 1,5 comme dans la
  campagne d'origine : la différence d'alors tenait à un essai).
- **Lecture anticipée du banc** (dos à dos `c3P` / `c3P0`, coûts du front identiques) : retard
  de soumission maximal 0,7 à 1,3 ms avec, 2,6 à 143 ms sans ; le seul échec de `c3P0` jusqu'à
  ×2 (3 états perdus) coïncide avec un arrêt du lecteur de 143 ms. Ce soir les arrêts du
  lecteur étaient bien plus rares et plus courts que pendant la campagne d'origine et la
  relecture (jusqu'à 0,7 s) ; leur cause n'est pas établie (concurrence d'un autre processus
  sur le disque ou sur le même brut : non vérifié).
- **Identité en temps réel (code final)** : les 135 essais tenus SANS aucune dégradation ont
  produit des `etats.csv` identiques (toutes colonnes hors durées) à ceux du binaire d'avant au
  même nombre de fronts (`identite_temps_reel_final.txt` : avant3 24, c2P 24, c3 24, c3P 32,
  c3P0 31 ; 0 différent).
- **Toutes séries cumulées** (sans lecture anticipée avant cette campagne) : 3 fronts épinglés P,
  ×2 tenu 3 fois sur 5 (origine, binaire `bin_final`) puis 8 sur 8 ici ; ×1,5 tenu 4 sur 5
  (origine) et 2 sur 4 (relecture), chaque échec sur un arrêt du lecteur. 2 fronts épinglés P,
  ×1 tenu 9 sur 10 (origine), 7 sur 8 (relecture, dont un échec SANS arrêt du lecteur), 8 sur 8
  ici : au sens strict, 2 fronts épinglés n'ont PAS de marge ≥ 1 établie. La marge 2 à 3 fronts
  épinglés n'est établie que sur le banc corrigé de ce soir.
- **Limites** : 8 essais par case ne bornent pas une probabilité d'échec rare (0 échec sur 8
  reste compatible avec un taux de quelques pour cent) ; ×2 à 2 fronts épinglés et 4 fronts
  n'ont pas été rejoués ; un seul jeu réel (F-r3) ; banc PC, lecture d'un brut sur disque.

## 7. Validation

**Validation finale après corrections** (2026-12-05, 0 h 52 à 1 h 08, drapeau `CALCUL_LOURD_A`
posé, `MESURE_EN_COURS_B` absent, code final) :

- `cargo fmt -p vq-fast -p vq-softfec -p vq-sched -p vq-rx -p vorqalux -p vorqalux-tx -- --check` :
  propre.
- `cargo clippy --workspace --all-targets --offline -- -D warnings` : propre ;
  `cargo clippy -p vorqalux --lib --offline --target aarch64-linux-android -- -D warnings` :
  propre (TEST de compilation seulement).
- `cargo test --workspace --offline --no-fail-fast` : **705 réussis, 0 échec, 17 ignorés**
  (référence d'avant le lot 692 / 0 / 17 ; + 13 tests : les 11 de la première version et 2
  ajoutés à la correction, `affinity::tests::arm64_clusters_with_repeated_core_ids_are_not_smt_siblings`
  et `affinity::tests::windows_group_masks_stay_in_one_group` ; le test CLI
  `code3_roundtrip_then_wrong_sha_subrange_and_truncation` vérifie en plus le refus des options
  d'épinglage et de `--read-ahead` sans `--realtime`, et `realtime_replay_matches_the_offline_decoder`
  exerce le chemin non épinglé à ×4 avec lecture anticipée puis l'épinglage sur le cœur courant).
- `crates/fast/labreplay` : `cargo test --release --offline` (cible `.target/ff1-labreplay`) :
  8 réussis, 0 échec ; `crates/fast/devbench` : `cargo build --release --offline` et
  `cargo test --release --offline` (cible `.target/ff1-devbench`) : compile, 8 réussis ; les
  `Cargo.lock` non suivis supprimés.
- `research/tools/ff1_croise.sh --work <dossier de travail>/croise --no-build` (petit format,
  SIMULATION) : **PASS** (SHA-256 identique, 70 / 70 états décodés retrouvés dans le journal).
- Identité au bit du mode hors ligne sur F-r3 contre `bin_avant` (REJEU) : binaire final
  37a3b53f… (`cargo build --release -p vorqalux`, reconstruit à l'identique depuis l'arbre livré)
  et variante b9bc7eeb… (`-p vorqalux -p vorqalux-tx`, fonctionnalités unifiées) : `codes.csv`
  identique octet pour octet, `etats.csv` (22 colonnes) et `images.csv` (19 colonnes) identiques
  hors durées, SHA-256 du fichier identique, 36 639 / 36 639 blocs
  (`identite_hors_ligne_final.txt`).
- Fins de ligne : fichiers nouveaux en LF ; `git diff --stat` = `git diff --ignore-cr-at-eol
  --stat` (9 fichiers suivis modifiés).

Commandes de la première version (21 h 36 à 21 h 58, sur le code d'alors, historique) :

- `cargo fmt -p vq-fast -p vq-softfec -p vq-sched -p vq-rx -p vorqalux -p vorqalux-tx -- --check` :
  propre (code de retour 0).
- `cargo clippy --workspace --all-targets --offline -- -D warnings` : propre (code de retour 0).
- `cargo test --workspace --offline --no-fail-fast` : **703 réussis, 0 échec, 17 ignorés**
  (référence 692 / 0 / 17 ; + 11 tests de ce lot : 4 d'équivalence dans `front::tests`,
  1 dans `fastrealtime::tests`, 5 dans `affinity::tests`, 1 dans `tests/ff1_realtime.rs`
  (`frame_events_carry_the_front_thread_and_the_core_probe`) ; le test CLI
  `realtime_replay_matches_the_offline_decoder` exerce en plus `--pin-front 0 --pin-calib 0
  --pin-ldpc 0`) ; 15 min.
- `research/tools/ff1_croise.sh --work <dossier du lot>/croise --no-build` (petit format, SIMULATION) :
  **PASS** (SHA-256 identique, 70 / 70 états décodés retrouvés dans le journal de l'émetteur).
- `crates/fast/devbench` : `cargo build --release --offline` (cible `.target/ff1-devbench`)
  compile ; `Cargo.lock` non suivi supprimé.
- Fins de ligne : fichiers nouveaux en LF ; `git diff --stat` = `git diff --ignore-cr-at-eol
  --stat` (9 fichiers, dont `crates/fast/labreplay/src/main.rs` modifié par l'AUTRE agent, pas
  par ce lot).
- Tests unitaires indépendants de la machine : l'épinglage est testé sur des topologies
  fictives et, en vrai, sur le cœur où tourne déjà le fil (ou le fil logique 0) ; aucun test ne
  dépend de la vitesse.

## 8. Limites et NOT RUN

- **Un seul jeu réel** (F-r3 : code 3, tenue 6, cadrage 0,964). Tenue 8, autres codes, autres
  cadrages : marges **non établies** sur images réelles (F-r1, F-r2, F-r4 inaccessibles d'ici).
- **Ce qui fait choisir à Windows les cœurs E ou P** pour les fils non épinglés : **non établi**.
  Le basculement est observé (instrumentation), pas expliqué ; il dépend de l'état de la machine
  au moment de l'essai. Les essais « non épinglés » mesurent donc un tirage, pas une propriété du
  binaire ; leurs proportions d'essais tenus ne sont pas transposables à une autre heure.
- **Épingler a un revers, observé une fois** : un fil épinglé ne peut pas fuir un cœur pris par un
  autre processus. Un essai épinglé à ×1 (`m_fin2P_x1_03`) a perdu 8 états ; la cause relevée est
  toutefois un arrêt de 0,7 s du fil de SOUMISSION du rejeu (retard de soumission max 700,7 ms,
  fronts occupés à 50 %), puis une rafale d'images qui a débordé la file d'entrée de 3 : défaut
  du banc de rejeu (lecture du brut de 7,7 Go, machine de 16 Go de mémoire), pas du pipeline.
  Ces arrêts du lecteur (retard de soumission p95 de 20 à 46 ms au tour 2 à ×2, tous réglages
  touchés à la même minute) faussaient la marge de la campagne d'origine. Correction (§ 6 bis) :
  lecture anticipée du banc (`--read-ahead`) et classement « banc invalide » au-delà de 100 ms
  de retard de soumission ; leur cause reste non établie.
- **Échantillonnage non réduit** (≈ 12 ms par image sur cœur P, ≈ 11 ns par cellule) : cause non
  établie faute de profileur ; deux tentatives sur la partie entière ont échoué (§5.2).
- **Pas de vectorisation AVX2** : interdit par la portabilité (pas de `target-cpu`) et sans
  `unsafe` dans `vq-fast` (sélection à l'exécution impossible sans `unsafe`) ; le gain du
  recalage vient de SSE2 et de la suppression de calculs répétés.
- La marge publiée est celle du PC, image par image sur un brut lu depuis le disque ; le
  téléphone reçoit ses images de la caméra (pas de lecture disque) mais a des cœurs plus lents.
- Les fréquences sont relevées par compteurs Windows moyennés sur l'essai (pas par fil, pas par
  image) : elles écartent un bridage global, pas une baisse de fréquence ponctuelle.
- `--high-qos` et `--thread-priority` : codés et testés (appels acceptés), effet **non établi**.
- Politique `fastest` (un cœur physique distinct par fil, plus rapides d'abord toutes classes
  confondues) : ajoutée APRÈS la campagne pour le téléphone (un seul cœur « prime » sur
  l'Exynos 2400) ; identique à `p-cores` sur ce PC jusqu'à 8 fils (test unitaire) ; **non
  mesurée**.
- **NOT RUN** : tout sur le téléphone (aucun `adb`) ; banc `vq_fast_bench` sur l'appareil ;
  rejeu de F-r1, F-r2, F-r4 ; rafales en tenue 8 ; effet de l'épinglage sous Linux et Android :
  la branche Linux/Android est COMPILÉE pour `aarch64-linux-android` (`cargo clippy -p vorqalux
  --lib --target aarch64-linux-android -- -D warnings` sans avertissement, TEST de compilation
  seulement) mais n'a JAMAIS été exécutée ; sa lecture de la topologie a été corrigée après
  relecture (§12) et n'est testée que sur des topologies fictives.

## 9. Paramètres à remesurer sur le téléphone

- **Classe de cœur des fils** : sur l'Exynos 2400 (1 cœur X4, 5 cœurs A720 à deux fréquences,
  4 cœurs A520), comparer non épinglé, `fastest` (X4 puis A720), listes explicites ; relever pour
  chaque image le cœur (`cpu_probe` : `sched_getcpu`) comme ici. Hypothèse à vérifier : le
  rapport ≈ 2,1 entre cœur E et cœur P mesuré ici a son équivalent entre A520 et A720.
- **Coût d'une ancre et coût d'une image ordinaire** sur l'appareil (recalage, échantillonnage,
  égalisation), et donc le nombre de fils de front (2, 3 ou 4) ; N du recalage amorti (2 par
  défaut ; N = 4 perd des blocs sur F-r3, lot L8a).
- Plafond d'itérations, tailles des files (3 / 4 / 4) : inchangés, à remesurer.
- Sur Android, `sched_setaffinity` d'un fil d'application est soumis au cpuset du processus
  (`top-app` au premier plan) : vérifier dans le rapport que chaque fil a bien été épinglé
  (`errors` vide, `observed_cpu` dans la liste).

## 10. Texte proposé pour l'ADR 0012, section « Précisions du lot L8b » (non inséré)

> ## Précisions du lot L8b (2026-12-04, corrigées le 2026-12-05 après relecture)
>
> Ajout du lot L8b (front temps réel du récepteur, mesuré sur PC) ; les décisions ci-dessus ne
> sont pas réécrites. Preuves : `research/reports/FF1_L8b_front.md`, pièces
> `research/reports/data/ff1_L8b/`. **Rien n'a tourné sur le téléphone.**
>
> | Point de l'ADR | Précision ou contradiction | Preuve |
> |---|---|---|
> | D6 : « affinité par classe de cœur » (paramètre) | Sur un processeur hybride (PC, 8 P + 16 E), les fils NON épinglés sont placés par le système tantôt sur les cœurs P, tantôt sur les cœurs E (plus de 100 images sur 932 sur cœur E dans 41 essais sur 60, la majorité dans 11 sur 60), et chaque image coûte ≈ 2,1 fois plus sur un cœur E : cause ÉTABLIE de la dispersion dans les séries instrumentées du lot L8b, cause PROBABLE de la dispersion « ×1 tenu 2 fois sur 5 » du lot L8a (non instrumenté). Épinglage par étage réalisé (`--pin p-cores`, listes par étage ; Windows, et Linux/Android compilé mais jamais exécuté) : 0 image sur cœur E sur 176 essais épinglés. L'affinité n'est plus un réglage facultatif : à fixer et à MESURER sur l'appareil (politique `fastest` prévue pour un seul cœur « prime », non mesurée) | rapport §3, §4, §6 bis (REJEU + TEST) |
> | D6 : recalage amorti | Sur F-r3, une image ancre sur 2,85 porte tout le recalage : p95 du front = coût d'une ancre. Recalage accéléré de 32 % sans changer un bit (sorties hors ligne identiques au bit près sur le code final, états identiques en temps réel dans 135 essais propres sur 135) | rapport §3.2, §5, §6 bis (TEST, REJEU) |
> | Temps réel, PC (marge ≥ 3 visée) | **Non atteinte** : marge 2 avec 3 fronts épinglés sur les cœurs P (×1 à ×2 tenus 8 fois sur 8 chacun, ×2,5 0 sur 8, fronts occupés à 92 à 94 %) ; 1,5 avec 3 fronts non épinglés (binaire du lot comme binaire d'avant) ; 2 fronts épinglés : ×1 à ×1,5 tenus 8 sur 8 dans cette campagne, mais ×1 tenu 24 fois sur 26 toutes séries cumulées (pas de marge ≥ 1 établie au sens strict), ×2 jamais tenu dans la campagne d'origine (fronts à 97 %). Banc de rejeu muni d'une lecture anticipée (les arrêts du lecteur du brut avaient faussé la première campagne). Téléphone : NOT RUN | rapport §6 bis (REJEU + TEST, 168 essais, 8 par case) |
> | PARAMÈTRES de D6 | Sur PC : 3 fronts épinglés sur les cœurs rapides ; sur l'appareil : classe de cœur de chaque fil, nombre de fronts, coût d'une ancre, à mesurer avec le relevé de cœur par image | rapport §9 |

## 11. Interface ajoutée (ajouts seulement)

- `vq_fast::ff1::realtime::RealtimeConfig::cpu_probe` (sonde du cœur courant) ;
  `FrameEvent::{front_thread, analysis_ms, demod_ms, demod_observations, cpu_start, cpu_end}`.
- `vorqalux` (bibliothèque) : module `affinity` ; `fastrealtime::{ThreadOptions, PinningInfo,
  run_with}` ; `RealtimeReport::{pinning, frames_on_fastest_class, frames_on_slowest_class,
  frames_core_changed}` ; `images.csv` du rejeu cadencé gagne les colonnes `fil_front`,
  `analyse_ms`, `demodulation_ms`, `observations_demodulees`, `coeur_debut`, `coeur_fin`,
  `classe_coeur_debut`, `classe_coeur_fin` (en fin de ligne ; les colonnes existantes sont
  inchangées).
- `fast-decode --realtime` : `--pin`, `--pin-front`, `--pin-calib`, `--pin-ldpc`,
  `--thread-priority`, `--high-qos`, `--read-ahead N` (lecture anticipée du BANC, §12 ;
  défaut 0 = comportement du lot L8a) ; toutes refusées sans `--realtime`.
- `fastrealtime::RealtimeOptions::read_ahead`, `fastrealtime::MAX_READ_AHEAD`,
  `RealtimeReport::read_ahead` ; `affinity::{install_scoped, PlanGuard, restrict_sysfs}` ;
  `affinity::SysfsCpu` remplace `core_id` et `package` par `siblings` (module ajouté par ce lot,
  rien de publié avant).
- Rien de public n'est renommé ni supprimé. `#![forbid(unsafe_code)]` de la bibliothèque
  `vorqalux` devient `#![deny(unsafe_code)]` (seul `affinity` le permet) ; le binaire garde
  `forbid`.

## 12. Corrections après relecture (lot L8b)

Constats du relecteur et suite donnée (le relecteur a lui-même rejoué 72 essais dos à dos,
22 h 01 à 22 h 37 ; ses pièces restent hors dépôt) :

| Constat | Suite |
|---|---|
| « Marge 1,5 » et « ×1,5 tenu 5 / 5 à 2 fronts épinglés » non reproduits (1 à 3 essais tenus sur 4 selon le réglage, chaque échec sur un arrêt du lecteur du banc de 108 à 609 ms) | **Corrigé.** Banc muni d'une lecture anticipée (`--read-ahead N`, fil lecteur dédié, file bornée ; ne change ni les images, ni leur ordre, ni leurs échéances), essais invalidés si le retard de soumission maximal dépasse 100 ms, campagne refaite dos à dos (§ 6 bis). Les marges du § 6 sont conservées comme pièce historique mais NE SONT PLUS les chiffres à retenir. |
| « 41 essais sur 60 en majorité sur cœurs E » faux | **Corrigé** (§ 6) : plus de 100 images sur cœur E dans 41 essais sur 60, majoritairement (> 466 images) dans 11 sur 60 (CALCUL sur `rejeu_marge.csv`, refait). |
| « Sur un cœur E, ×1 n'est plus tenu » trop général | **Corrigé** (§ 0, § 3.1) : à 2 fronts, perdu quand ≈ 730 images sur 932 ou plus passent sur cœur E (768 : 3 perdus ; 750 et 762 : 5 perdus), tenu de 398 à 529 ; à 3 fronts, tenu même tout sur cœur E (3 / 3). |
| Binaire mesuré différent du code livré ; pièces d'identité sur `bin_final` | **Corrigé** : SHA-256 du binaire de chaque série publié (§ 6 bis, colonne `sha_binaire`) ; identité hors ligne refaite sur le binaire final (`identite_hors_ligne_final.txt`) ; identité en temps réel refaite sur les essais de la campagne de correction (`identite_temps_reel_final.txt`). Les pièces `identite_hors_ligne.txt` et `identite_temps_reel.txt` portent sur `bin_final` (SHA-256 8d64423f…), binaire antérieur : gardées comme historique. |
| « 1,5 hors incident » pour 2 fronts épinglés | **Retiré** : un essai épinglé du relecteur a perdu des blocs à ×1 sans arrêt du lecteur (retard max 2,8 ms, 1 image retirée, 36 580 blocs). |
| Topologie Linux/Android : frères SMT par (paquet, `core_id`), faux sur arm64 ; cœurs hors ligne ou hors cpuset inclus ; en-tête du module inexact | **Corrigé** (`apps/cli/src/affinity.rs`) : frères SMT par `topology/core_cpus_list` (sinon `thread_siblings_list`) ; topologie restreinte à `online` et à `sched_getaffinity(0)` ; test sur une topologie fictive en grappes de type Exynos 2400 où `core_id` se répète (`arm64_clusters_with_repeated_core_ids_are_not_smt_siblings`) ; en-tête aligné. Toujours jamais exécuté sur un appareil. |
| Cause de la dispersion du lot L8a dite « établie » | **Corrigé** : « probable » pour le lot L8a, « établie » pour les séries instrumentées du lot L8b. |
| Test CLI épinglé sur le fil logique 0 | **Corrigé** : épinglage sur le cœur où tourne le fil du test (donc dans l'affinité du processus) ; le chemin rapide NON épinglé à ×4 est de nouveau exercé (avec la lecture anticipée). |
| Plan global non retiré sur un chemin d'erreur | **Corrigé** : `affinity::install_scoped` rend une garde (`PlanGuard`) qui retire le plan à sa destruction. |
| 18 espaces dans le message d'erreur de `Policy::parse` | **Corrigé.** |
| Options d'épinglage ignorées sans `--realtime` | **Corrigé** : `requires = "realtime"` (erreur d'usage, code 64) ; test CLI ajouté. |
| Plus de 64 fils logiques (groupes de processeurs Windows) | **Corrigé** : `GetCurrentProcessorNumberEx` (numéro `64 × groupe + numéro`, cohérent avec la topologie) et `SetThreadGroupAffinity` ; une liste de cœurs sur plusieurs groupes est refusée (signalé). Jamais exécuté au-delà d'un groupe (ce PC : 32 fils). |
| « Ni exécuté ni compilé » sous Linux/Android : inexact | **Corrigé** (§ 8) : compilé et passé à clippy pour `aarch64-linux-android` (refait sur le code corrigé), jamais exécuté. |
| Un essai au banc arrêté compté « tenu » ; critère sans contrôle du banc | **Corrigé** : retard de soumission maximal publié par essai ; essais au-delà de 100 ms classés « banc invalide », exclus de la « marge banc valide » et comptés à part (§ 6 bis). |
| Épinglés légèrement plus lents que non épinglés tombés sur cœurs P | **Mentionné** (§ 4) comme écart faible, mesuré par la relecture, inexpliqué. |

## 13. Contrôle de l'orchestrateur (2026-12-05, 9 h 10 à 9 h 44)

Refait par l'orchestrateur sur l'arbre livré, après un arrêt de la première tentative par le
système faute de mémoire (1 h 09). Pièces : `research/reports/data/ff1_L8b/orchestrateur/`
(`resultats.csv`, un essai par ligne ; `identite_hors_ligne.txt` ; scripts `controle.sh`,
`serie.sh`, `essai.sh`, `extrait.py`).

- **Validation (TEST)** : fmt et clippy propres ; `cargo test --workspace --offline --no-fail-fast
  -j 8 -- --test-threads=8` : **705 réussis, 0 échec, 17 ignorés** ; labreplay 8 réussis ; devbench
  8 réussis. Binaire release `-p vorqalux -p vorqalux-tx` : SHA-256 b9bc7eeb… (celui de la
  variante du § 7).
- **Identité hors ligne (REJEU, F-r3 entière)** contre le binaire de 11b7884 : `codes.csv`
  identique octet pour octet, `etats.csv` (22 colonnes) et `images.csv` (19 colonnes) identiques
  hors durées, SHA-256 du fichier identique, 36 639 / 36 639 blocs. **Confirmé.**
- **Marges temps réel (REJEU + TEST, 60 essais dos à dos, session déverrouillée à chaque
  essai)** : **machine NON au calme** ; deux autres traitements et des commandes ont été lancés
  pendant la série (9 h 24 et 9 h 37), et les essais de 9 h 32 à 9 h 34 ont un coût de front
  doublé sur TOUS les réglages (p50 43 à 70 ms contre 28 à 32). Ce contrôle ne vaut donc pas la
  campagne du § 6 bis ; il ne la contredit pas non plus.

| Réglage | ×1 | ×1,5 | ×2 | ×2,5 |
|---|---|---|---|---|
| `A2` : avant le lot, 2 fronts, non épinglé | 4 / 5 (1 état perdu une fois) | - | - | - |
| `N2P` : lot, 2 fronts épinglés P, lecture anticipée | 5 / 5 | 4 / 4 | 0 / 5 (20 à 236 perdus) | - |
| `N3` : lot, 3 fronts non épinglés, lecture anticipée | 5 / 5 | 4 / 4 | 3 / 5 (les 2 échecs à 9 h 32 et 9 h 33 : 338 et 319 images sur cœur E, p50 65 à 70 ms) | - |
| `N3P` : lot, 3 fronts épinglés P, lecture anticipée | 5 / 5 | 3 / 4 (l'échec : lecteur arrêté 12,1 s, banc invalide) | 3 / 5 (les 2 échecs à 9 h 32 et 9 h 34 : p50 55 à 63 ms, 0 image sur cœur E) | 0 / 3 (8 à 29 perdus) |
| `N3P0` : comme `N3P` sans lecture anticipée | 4 / 5 (l'échec : lecteur arrêté 5,9 s, banc invalide) | - | 2 / 5 (deux des échecs avec retard de soumission 114 et 259 ms) | - |

Lecture :

- ×1 et ×1,5 sont tenus par tous les réglages du lot quand le banc est valide (retard de
  soumission sous 100 ms) ; ×2,5 n'est jamais tenu : **la cible de marge 3 n'est pas atteinte**,
  confirmé.
- **Marge 2 à 3 fronts épinglés : confirmée seulement sur les tours faits machine au calme**
  (3 essais sur 3 après 9 h 35, p50 31 à 32 ms) ; 3 sur 5 sur toute la série. Les deux échecs
  montrent que l'épinglage ne protège pas d'une charge concurrente sur les cœurs P (coût
  doublé sans aucune image sur cœur E).
- **Effet propre de l'épinglage : non isolé par ce contrôle.** Dans les tours au calme, les
  3 fronts NON épinglés ont eux aussi tenu ×2 trois fois sur trois (1 à 3 images sur cœur E
  seulement) ; dans les tours chargés, les deux réglages ont échoué. Cela reste compatible avec
  la lecture du § 6 bis (non épinglé = tirage selon le placement des fils), sans la démontrer à
  nouveau.
- La lecture anticipée du banc est confirmée utile : sans elle, retards de soumission de 50 ms
  à 5,9 s dans 6 essais sur 10 ; avec elle, 0,8 à 1,6 ms hors un arrêt de 12,1 s.
- Deux essais ont subi un arrêt du lecteur du brut de plusieurs secondes (5,9 s et 12,1 s),
  plus long que tout ce que la campagne des agents avait relevé (0,7 s) ; cause non établie
  (disque partagé avec d'autres lectures du même brut, mémoire courte : 3 Go libres sur 15,6).
