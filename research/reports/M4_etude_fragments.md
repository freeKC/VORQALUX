# M4, étude « fragments » : un symbole perdu dès qu'un fragment sur huit manque ?

Date : 2026-12-02. Nature : **étude chiffrée, sans modification du cœur** (aucun fichier de
`crates/*/src`, du kit, des fixtures ni de `releases/` n'a été touché). Chaque chiffre porte
sa nature :

- **[MESURE]** : sort d'une commande exécutée sur des données réelles ou sur cette machine
  (PC Intel Core i9-13980HX, Windows 11) ;
- **[SIMULATION]** : sort du simulateur au niveau paquet `research/tools/study/fragments_sim.py` ;
- **[RAISONNEMENT]** : calcul ou déduction, non exécuté ;
- **NOT RUN** : non exécuté.

Pièces : `research/tools/study/trace_losses.py`, `research/tools/study/fragments_sim.py`,
`research/tools/study/yield_table.py`, tests `research/tools/study/test_study.py`,
`crates/sim/examples/fragments_study/` (paquet Rust autonome, crate `raptorq` =2.0.2 comme
`crates/fountain`), sorties brutes dans `research/tools/study/out/`.

Révision après relecture (même date) : décalage de la trace 2 corrigé (101,4 s au lieu de 99 s,
§2.4) et tous les rejeux recalculés ; queue de l'essai rejoué donnée en plage sur une grille de
calage au lieu d'une p95 sur les graines (§4) ; contre-factuel « pertes indépendantes » calculé
sur le temps verrouillé (§2.5) ; mémoire du décodeur mesurée dans un processus qui ne fait que
décoder (§5.1) ; variante du kit « T = 32 à petits blocs » simulée (option es) ; paquet Rust
conforme à `cargo fmt --check` et `cargo clippy -D warnings`.

## 0. Réponse courte

1. **Les traces de l'essai 2 ne confirment pas l'explication « 0,96⁸ ».** Les taux 1,2 % (B) et
   3,5 à 6,8 % (H, V, D) du rapport sont des taux d'échec **par capture de tuile**, pas par
   paquet émis : chaque état B est vu environ 3 fois, chaque état H/V/D 1,5 fois. Un modèle où
   ces échecs sont indépendants est **rejeté** par les données (écart de plus de 1 700 symboles
   sur la courbe des symboles uniques, chunks finaux jamais décodés) ; un modèle où l'échec
   vient de la pose qui chevauche une transition d'état (pertes groupées par état et par rangée
   de tuiles) reproduit l'essai à 204 symboles et 8,2 s près sur les 16 instants de
   vérification (§2.4). Dans ce modèle, sur le temps verrouillé, 92,2 % des paquets émis sont
   reçus et 90,7 % des symboles sont complets **[SIMULATION calibrée]** ; si les 8 fragments
   étaient perdus indépendamment à ce taux, on n'aurait que 0,922⁸ ≈ 52 % de symboles complets
   **[RAISONNEMENT]**. Ce faible coût de la fragmentation (≈ 1,5 point) est une **propriété du
   modèle S** (les échecs tombent par état et par rangée de tuiles tant que le taux d'échec reste
   sous la fraction de poses à cheval sur une transition), **pas une mesure de l'essai** : la
   trace ne contient pas la perte par paquet émis (§2.3, instrumentation recommandée §7.3).
2. **La queue à partir de 93,8 % (15/16 → 16/16 : 261 s → 364 s réels, horloge de la trace 1)
   ne vient pas des fragments.** Elle vient du carrousel : le bloc 7 a eu sa visite (voie H,
   94–124 s) pendant l'arrêt forcé (caméra aveugle jusqu'à ≈ 103 s) puis le téléphone en
   mouvement, et aucune voie ne le revisitait avant la voie D à 339 s (§4). La **longueur** de la
   queue rejouée dépend fortement du calage (t0 ± 4 s, décalage de la trace 2 de 99 ou 101,4 s) :
   de 16 à 107 s pour l'option actuelle selon le point de la grille. Seules tiennent les
   conclusions grossières : T = 32 ≈ V1 actuel ; les parités par symbole allongent le temps
   total (453 à 468 s pour XOR 9/8, 401 à 438 s pour RS(10,8) et le produit, contre 341 à 354 s
   hors un point à 434 s) ; un ordre entrelacé (autre lot) supprime la queue (0 à 1 s) et ramène
   le total à 159–165 s **[SIMULATION, une seule réalisation de l'essai rejouée]**.
3. **Quand les pertes par paquet émis sont indépendantes**, la fragmentation coûte cher dès
   2,75 % (seuil au-delà duquel une visite P0 ne suffit plus, §3.1) et la seule option qui
   gagne partout est **T = 32** (un symbole RaptorQ par paquet, K = 8 196) : −28 % de temps
   total à 5 %, −33 % à 10 %, −35 % à 20 % (4 Mio), et −32 %/−44 %/−57 % combiné à l'ordre
   entrelacé **[SIMULATION]**. Coût mesuré : décodage 15–16 ms par bloc de 256 Kio au lieu de
   2,1–2,2 ms (×7,2) ; dans un processus qui ne fait que décoder, pic 16,6 Mo au lieu de 7,0 Mo,
   soit ≈ +9,6 Mo par décodeur simultané **[MESURE, PC]**. La variante du kit « T = 32 avec blocs
   plus petits » (chunks de 32 Kio, K = 1 031, 8 fois plus de blocs) a le même rendement à pertes
   indépendantes jusqu'à 10 % (244 s) mais allonge la queue du carrousel : sur l'essai rejoué,
   queue de 124 à 227 s et total de 463 à 499 s **[SIMULATION]** (§3.2, §4).
4. Les parités par symbole (XOR 9/8, RS(10,8), produit 8×8 du kit R6) sont **toujours dominées**
   par T = 32 et **perdantes** dans les conditions réelles rejouées : à ne pas implémenter en P0.
5. Bulk V2 (384 octets) **ne tient pas dans une tuile P0** (96 octets) : il exige P1-Turbo ou un
   nouveau mapping PHY. Un mapping hypothétique sur 4 tuiles doublerait la charge utile par
   tuile (×2 sur le débit, §3) : c'est un gain de **capacité** (en-tête amorti), pas de
   protection, et sa robustesse octet par octet n'est pas mesurée (NOT RUN).

Recommandation (§7) : **aucun changement de format maintenant** ; ordre entrelacé en priorité
(autre lot) ; instrumenter la trace pour mesurer la perte par paquet émis ; préparer T = 32 comme
profil expérimental distinct de P0, à activer seulement si la mesure instrumentée montre des
pertes indépendantes ≥ 2–3 % par paquet émis sur une voie.

## 1. Faits établis : code et kit

### 1.1 Format et récepteur (lecture du code)

| Élément | Fait | Source |
|---|---|---|
| Paquet V1 | 60 octets de message (en-tête 24, charge 32, CRC32C 4) + 36 de parité RS(96,60) = 96 octets par tuile et par voie ; charge utile 32/96 = 33 % | `crates/wire/src/v1.rs`, DOSSIER §5 |
| Fragments | symbole T = 256 en 8 fragments `frag` 0..7 ; le parseur refuse `frag > 7` | `PacketV1::validate` |
| Manifeste | `T` (offset 24) doit valoir 256, `FEC` (offset 9) doit valoir 1, réservés nuls ; sinon refus | `crates/wire/src/manifest.rs::parse` |
| Assemblage | symbole livré quand les 8 fragments sont présents et non contestés ; LRU de 4 096 symboles en RAM | `crates/rx/src/assembly.rs`, `limits.rs` |
| Persistance | fragments des **sources** (ESI < K) incomplets évincés ou à la fermeture : écrits (enregistrement 268 o, masque) et recomplétés à une visite suivante, quelle que soit la voie ; fragments de **réparation** jamais persistés (ESI différent à chaque visite) | ADR 0007, `persist_fragments = true` |
| Carrousel P0 | visite de bloc = K sources puis R = ⌈K/4⌉ réparations ; voies décalées de ⌊lane·C/4⌋ ; 8 fragments consécutifs dans la voie, ordre des tuiles | DOSSIER §7.1, `crates/sched/src/policy.rs` |
| RaptorQ | T = 256 figé (`SYMBOL_SIZE`), K ≤ 56 403 | `crates/fountain/src/lib.rs` |

Conséquence directe **[RAISONNEMENT]** : le récepteur actuel fait déjà l'option (b) « reprendre
au tour suivant » pour les sources ; une visite P0 apporte K + R = 1,25·K symboles, donc un bloc
n'est décodé en une seule visite que si le rendement symbole dépasse K/(K+R) = 0,8.

### 1.2 Ce que le kit prévoit contre ce problème

| Piste du kit | Ce qu'elle traite | Pertinence pour « 1 fragment sur 8 » |
|---|---|---|
| DOSSIER §5, dernier paragraphe | « la fragmentation coûte beaucoup de débit et huit fragments doivent être disponibles » ; réponses citées : P1-Turbo/bulk V2, et « Alternative expérimentale : T=32 avec blocs plus petits ; mesurer l'overhead RaptorQ » | **directe** : bulk V2 (P1) et T = 32 ; les deux lectures de T = 32 sont simulées : blocs de 256 Kio (option e, K = 8 196) et blocs plus petits de 32 Kio (option es, K = 1 031) |
| DOSSIER §4.5, bulk V2 | 288 octets en 2×RS(192,144) = 384 octets, un symbole entier par paquet, sur les voies fines H2/V2/D2 de P1-Turbo (384 octets par tuile) | directe, mais **PHY P1** uniquement |
| RECHERCHE_V2 §4 (R2-Stripe, E3), backlog VQ-018, VQ-023 | code extérieur XOR **entre blocs** sur des symboles entiers, pour la queue 95→100 % | indirecte (queue), pas les fragments |
| RECHERCHE_V3 §4 (R6 produit), VQ-033, Q24 | code produit XOR puis RS sur des **symboles** de même taille, contre les effacements structurés (tuiles, époques) ; « commencer 8×8×4 XOR » ; « éviter triple FEC » | indirecte ; testée ici au niveau fragment (option d2) |
| RECHERCHE_V3 §6 (R8 LRC), VQ-034, Q26 | réparation locale/globale à coût borné, objectif −30 % p95 de queue sans +10 % de temps total | indirecte (queue) |
| RECHERCHE_V2 §1, P1 | « P1 porte des symboles entiers » | directe, PHY P1 |

Le kit **ne prévoit aucune protection propre aux fragments P0** : il renvoie à P1/bulk V2 et à
l'expérience T = 32. R2/R6/R8 opèrent sur des symboles entiers et ciblent la queue ou les
effacements structurés ; leurs critères (Q24, Q26 : « budget égal », « −30 % p95 de queue sans
+10 % de temps total ») servent ici de critères de jugement.

## 2. Ce que disent les traces réelles

Commande : `python research/tools/study/trace_losses.py` (sortie `research/tools/study/out/trace_losses.txt`,
profil par seconde `research/tools/study/out/trace_profile.json`).

### 2.1 Ce que la trace contient et ne contient pas

Par seconde et par voie, des **cumuls** : `packets_valid` (captures tuile×voie RS+CRC valides),
`rs_failures` = tentatives − réussites, une tentative étant une tuile d'une image **verrouillée**
(`crates/ffi/src/session/telemetry.rs`) ; `frame_id` ; `recovered_tile_count` (tuiles ayant
livré au moins un paquet dans la dernière image de la seconde) ; compteurs du récepteur.

Elle ne contient **pas** : l'identité (bloc, ESI, fragment) des captures, l'issue par tuile et
par image, ni le nombre de paquets **émis** distincts reçus. On ne peut donc pas y lire
directement la perte par paquet émis ni la corrélation entre les 8 fragments d'un symbole.

### 2.2 Taux par capture **[MESURE]**

| Phase | B | H | V | D |
|---|---:|---:|---:|---:|
| Trace 1, t > 9 s (téléphone stable, 81 s) | 1,05 % | 6,47 % | 4,62 % | 2,99 % |
| idem, images non verrouillées comptées perdues | 2,29 % | 10,36 % | 7,02 % | 7,09 % |
| Trace 2, 2–74 s (en mouvement, 71 s) | 22,06 % | 33,89 % | 33,30 % | 32,71 % |
| Trace 2, 74–262 s (185 s) | 3,70 % | 10,47 % | 9,05 % | 9,33 % |

Structure temporelle **[MESURE]** (même commande) :

- **Dispersion** des échecs par seconde rapportée à une loi binomiale au taux local (moyenne
  glissante 5 s) : 24 à 47 en phase stable (B 46,7 ; H 25,1 ; V 23,8 ; D 29,3), 1,1 à 5,2 en
  phase de mouvement. En phase stable les échecs arrivent **en rafales** (bien plus groupés
  qu'indépendants à l'échelle ≤ 1 s) ; en mouvement le taux est fort mais **régulier**.
- Autocorrélation des taux d'une seconde à la suivante : 0,46 à 0,85.
- Corrélation entre voies, par seconde : H/V/D entre elles 0,91 à 0,98 ; B avec les autres
  0,44 à 0,82 : une cause commune (image, flou, pose) frappe les trois voies de détail.
- Tuiles livrant au moins un paquet (sur au moins une voie) dans la dernière image de chaque
  seconde, histogramme complet {nombre de tuiles : secondes} : trace 2 caméra active (256 s)
  {0 : 2, 1 : 2, 2 : 2, 5 : 4, 6 : 12, 7 : 9, 8 : 1, 9 : 1, 10 : 1, 11 : 1, 12 : 2, 13 : 2,
  14 : 5, 15 : 5, 16 : 5, 17 : 7, 18 : 195} ; trace 1, t > 9 s (81 s) {12 : 1, 13 : 3, 16 : 1,
  17 : 1, 18 : 75}. Les valeurs hors multiples de 6 sont nombreuses (22 secondes à 14–17 tuiles
  contre 4 à 12–13 en trace 2). Seul le pic à 5–7 tuiles (25 secondes, dont 16 dans la phase en
  mouvement) est compatible avec la perte de **deux rangées de 6 tuiles** sur 3 (grille 6×3,
  obturateur roulant). La perte par rangée entière reste une **hypothèse** : cet échantillon
  (une image par seconde, une tuile comptée dès qu'une seule voie a livré) ne la démontre pas ;
  le masque de tuiles par image et par voie (§7.3) la vérifierait.
- En mouvement, les taux B ≈ 22 % et H/V/D ≈ 33 % sont proches des fractions de poses de 20 ms
  qui chevauchent une transition : 20/100 = 20 % pour B (état de 100 ms), 20/50 = 40 % pour
  H/V/D (état de 50 ms) **[RAISONNEMENT sur MESURE]**.

### 2.3 Ce qu'on peut et ne peut pas conclure des traces seules

- Peut : les pertes ne sont pas un bruit stationnaire indépendant ; elles sont groupées dans le
  temps (secondes) et communes aux voies de détail ; des groupes de tuiles d'une même image
  tombent ensemble (par rangées : hypothèse compatible, non démontrée).
- Ne peut pas : la probabilité qu'un **paquet émis** soit perdu, ni si les 8 fragments d'un même
  symbole (18 tuiles par état, donc presque toujours dans le même état) tombent ensemble. Seule
  une comparaison avec le résultat (symboles uniques, instants des chunks) départage les
  modèles : §2.4.

### 2.4 Départage par rejeu calibré **[SIMULATION calibrée sur MESURE]**

Le simulateur rejoue la chronologie de l'essai (deux traces sur une horloge commune, trace 2
décalée de 101,4 s, arrêt forcé à 91,9 s), le carrousel P0 exact à 119,10 Hz (fréquence mesurée par
l'émetteur), une caméra à 30,1 i/s (mesuré), pose 20 ms (mesurée), et le taux d'échec par capture
**de chaque seconde et de chaque voie**. Deux modèles reproduisent ces taux par construction :

- **I** : chaque capture de tuile échoue indépendamment ;
- **S** : une capture échoue si sa pose chevauche une transition d'état avec une part minoritaire
  au-delà d'un seuil réglé pour donner le taux mesuré (au-delà de la fraction de poses à cheval,
  échecs indépendants en plus) ; même instant de pose pour les 6 tuiles d'une rangée, 1,6 ms
  entre rangées (hypothèse ; lecture mesurée 6,54 ms par image).

**Décalage de la trace 2** (`research/tools/study/trace_losses.py`, fonction `trace2_offset_s`) : la
trace 2 ne démarre pas à l'heure de relance de l'application (17:23:15) mais ≈ 2,4 s plus tard.
Son décalage se déduit de l'événement `complete` (261,61 s dans la trace 2, 17:27:39 selon
`M3_physique_essai2.md`) : 17:27:39 − 17:21:36 − 261,61 s = **101,39 s**, retenu 101,4 s, à
±1 s (les deux heures sont données à la seconde). Une première version de cette étude prenait
99 s (heure de relance) ; ses sorties sont conservées dans `research/tools/study/out/decalage99/` et la
sensibilité des résultats à ce choix est chiffrée au §4.

Commande : `python research/tools/study/fragments_sim.py calibrate --seeds 8 --jobs 6`
(`research/tools/study/out/calibration.txt`), grille t0 (début de l'émission dans l'horloge du
récepteur) de −14 à +5 s.

| | Réel | Modèle S (t0 = +2 s) | Modèle I (5 meilleurs t0) |
|---|---:|---:|---:|
| Écart quadratique sur la courbe cumulée des symboles uniques | - | **204** | 1 723 à 1 794 |
| Écart quadratique sur les instants des 16 chunks | - | **8,2 s** | > 100 s |
| Symboles uniques à l'arrêt forcé | 9 973 | 10 350 | 9 413 à 9 744 |
| Chunk 15/16 | 261 s | 252 s | jamais (≤ 400 s) |
| Chunk 16/16 | 364 s | 352 s | jamais (≤ 400 s) |

Modèle S, autres t0 : +1 s (234 ; 8,1 s), 0 s (287 ; 8,1 s), +3 s (210 ; 8,5 s) ; t0 n'est
contraint qu'à quelques secondes près par cet ajustement (courbe des symboles uniques et instants
des chunks). Le meilleur t0 du modèle I (+5 s) est au bord de la grille ; il reste très loin.

Instants des 16 chunks (`python research/tools/study/fragments_sim.py tail`, `out/tail.txt`) :
réel 57 57 57 60 88 89 89 124 147 147 176 221 221 236 261 364 ; modèle S 56 57 57 58 89 89 89
127 129 169 176 222 222 237 252 352. **Contrôle de cohérence du modèle de carrousel** (ordre P0,
119,10 Hz) avec le bilan émetteur `data/m3_essai2_tx.json` : après 374,6 s d'émission, le modèle
place les voies B, H, V, D sur les blocs 6, 0, 4, 8, exactement les `current_block` du bilan. Ce
contrôle est **indépendant de t0** (le bloc en cours ne dépend que de la durée d'émission et de
la fréquence) : il valide l'ordre et la cadence du carrousel simulé, pas le calage. La fin
d'émission n'est pas observable dans les traces (`frame_id` figé après l'événement `complete`).

**Le modèle « échecs indépendants » est rejeté ; le modèle « pertes structurées par état » est
retenu pour les rejeux.** Il reste un modèle (hypothèses : décodage de l'état majoritaire d'une
pose mixte, décalage entre rangées), calé sur une seule réalisation de l'essai, pas une mesure
par paquet.

### 2.5 Entonnoir de l'essai jusqu'à l'arrêt forcé

Commande : `python research/tools/study/fragments_sim.py funnel --seeds 8` (`out/funnel.txt`).

| Étape (0 → 91,9 s) | Réel | Modèle S (t0 = +2 s) | Modèle I (t0 = +5 s) |
|---|---:|---:|---:|
| Captures valides | 168 053 | 165 072 | 165 088 |
| Paquets émis (toutes voies, dont avant verrouillage) | - | 112 464 (≈ 13 179 symboles de données) | 108 684 (≈ 12 736) |
| Paquets émis distincts reçus | - | 99 949 (88,9 %) | 98 110 (90,3 %) |
| Symboles complets (8/8) | - | 11 512 (87,3 % des émis) | 10 004 (78,6 %) |
| dont reçus avant le décodage de leur bloc (« uniques ») | 9 973 | 10 350 | 9 413 |
| Chunks vérifiés | 7 | 7,0 | 4,0 |
| **Temps verrouillé seul (≥ 5,39 s)** : paquets émis / reçus | - | 108 180 / 99 753 (92,2 %) | 108 180 / 97 920 (90,5 %) |
| idem : symboles émis / complets 8/8 | - | 12 674 / 11 494 (**90,7 %**) | 12 674 / 9 997 (**78,9 %**) |
| Contre-factuel « 8 fragments perdus indépendamment » (taux reçu)⁸ **[RAISONNEMENT]** | - | 0,922⁸ = **52,3 %** | 0,905⁸ = 45,1 % |

Lecture : 168 053 captures pour ≈ 99 950 paquets distincts reçus : le compteur « symboles
bruts » du rapport d'essai (captures ÷ 8) compte chaque paquet ≈ 1,7 fois. L'écart entre
13 179 symboles émis et 9 973 utiles se répartit en paquets émis non reçus (11,1 % des paquets
émis, dont 3,6 points avant le premier verrouillage à 5,4 s, pertes totales, parfaitement
corrélées, et 7,5 points pendant le temps verrouillé, groupés par état) et ≈ 1 160 symboles
complets (≈ 10 %) arrivés alors que leur bloc était déjà décodé (fin de visite inutile,
R = K/4) **[SIMULATION]**.

Le coût de la fragmentation se juge sur le temps verrouillé seulement (les pertes avant
verrouillage ne peuvent pas être élevées à la puissance 8) : dans le modèle S il n'est que de
≈ 1,5 point (92,2 % des paquets → 90,7 % des symboles), contre 52 % de symboles complets si les
mêmes pertes étaient indépendantes **[RAISONNEMENT]**. Même le modèle I, où chaque capture échoue
indépendamment mais où les images perdues ou non verrouillées frappent toutes les tuiles
ensemble, donne 78,9 % **[SIMULATION]**. Ce « coût de 1,5 point » est une propriété du modèle S,
où les échecs ont lieu par état et par rangée de tuiles tant que le taux d'échec reste sous la
fraction de poses qui chevauchent une transition ; ce n'est **pas une mesure de l'essai**.

## 3. Comparaison des options par simulation

Toutes les options émettent le **même nombre de paquets par seconde** (1 260 à 120 Hz, slots
manifeste 1/16 compris) et le même ordre P0 ; seule la manière de remplir les paquets change.
Le récepteur arrive à une phase aléatoire du carrousel (sauf rejeu). Décodage d'un bloc au
(K+h)-ième symbole distinct, h tiré selon les échecs **mesurés** (§5.2).

| Clé | Option | Paquets par symbole de 256 o | Report entre visites |
|---|---|---:|---|
| a | V1 sans report (8/8 dans la même émission) | 8 | non |
| b | **V1 actuel** (sources cumulées, ADR 0007) | 8 | sources |
| h | V1 actuel, R = K/2 par visite (ordonnancement seul) | 8 | sources |
| c | XOR 9/8 (8 sur 9 fragments) | 9 | sources |
| d1 | RS(10,8) par symbole (8 sur 10) | 10 | sources |
| d2 | produit 8×8 XOR (R6 : 8 symboles + 1, 8 fragments + 1), décodage itératif | 10,125 | groupes de sources |
| e | **T = 32**, un symbole par paquet, K = 8 196 | 8 (de 32 o) | sources |
| es | T = 32 avec **blocs plus petits** (variante du kit, DOSSIER §5) : chunks de 32 Kio, K = 1 031, 8 fois plus de blocs dans le carrousel | 8 (de 32 o) | sources |
| f4 | bulk V2 sur 4 tuiles, 3 sur 4 suffisent (**hypothèse PHY**, pas P0) | 4 | sources |
| bi, ei | b et e avec un ordre entrelacé naïf (comparaison, hors périmètre) | 8 | sources |

### 3.1 Rendements analytiques, pertes indépendantes par paquet émis **[RAISONNEMENT/calcul]**

`python research/tools/study/yield_table.py` (`out/yield_table.txt`). Efficacité = octets de symboles
utilisables par octet de charge V1 émis.

| p | V1 8 frag. | XOR 9/8 | RS(10,8) | produit 8×8 | T = 32 | bulk 4 tuiles (hyp.) |
|---:|---:|---:|---:|---:|---:|---:|
| 0 % | 1,000 | 0,889 | 0,800 | 0,790 | 1,000 | 2,000 |
| 1 % | 0,923 | 0,886 | 0,800 | 0,790 | 0,990 | 1,999 |
| 2 % | 0,851 | 0,877 | 0,799 | 0,790 | 0,980 | 1,995 |
| 5 % | 0,663 | 0,826 | 0,791 | 0,789 | 0,950 | 1,972 |
| 10 % | 0,430 | 0,689 | 0,744 | 0,763 | 0,900 | 1,895 |
| 20 % | 0,168 | 0,388 | 0,542 | 0,491 | 0,800 | 1,638 |
| 30 % | 0,058 | 0,174 | 0,306 | 0,189 | 0,700 | 1,303 |

Seuil p* au-delà duquel une visite P0 ne suffit plus en moyenne (rendement symbole < 0,8) :
V1 **2,75 %** ; XOR 9/8 9,26 % ; RS(10,8) 15,76 % ; produit 16,07 % ; T = 32 **20,00 %** ; bulk
4 tuiles 21,23 %. Pour que V1 tienne en une visite il faudrait R/K ≥ 0,51 à 5 %, 1,32 à 10 %.
T = 32 atteint la borne 1 − p de tout canal à effacements : aucune parité par symbole ne peut
faire mieux à pertes indépendantes.

### 3.2 Fichier de 4 Mio (C = 16, K = 1 025), 20 graines **[SIMULATION]**

`python research/tools/study/fragments_sim.py campaign --seeds 20 --jobs 6 --opts a,b,h,c,d1,d2,e,es,f4,bi,ei --losses iid:0,iid:0.01,iid:0.02,iid:0.05,iid:0.1,iid:0.2,state:0.05,state:0.1,state:0.2,trace:S,trace:I --tag c16`
(2 420 exécutions en 154 s ; `out/campaign_c16.txt`, `out/campaign_c16.json`).
Temps jusqu'au fichier complet, médiane (p95), en secondes ; « state:p » = perte d'états entiers
(18 paquets) ; « iid:p » = pertes indépendantes par paquet émis ; « essai 2 rejoué » = modèle
retenu S sur l'horloge de l'essai (arrêt forcé inclus) : les 20 graines n'y font varier que la
phase de la caméra et les tirages par image, pas le calage ; on donne donc la médiane au point
calibré (décalage 101,4 s, t0 = +2 s) **et la plage** des médianes sur la grille du §4 (t0 de −4
à +6 s × décalage 99 ou 101,4 s), pas de p95.

| Profil | a | **b actuel** | h R=K/2 | c XOR | d1 RS(10,8) | d2 produit | **e T=32** | es T=32 petits blocs | f4 (hyp.) | bi entrel. | ei entrel. |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| iid 0 % | 236 | 236 (237) | 275 | 265 | 295 | 301 | 235 | 244 | 118 | 134 | 134 |
| iid 1 % | 239 | 239 (239) | 279 | 265 | 295 | 301 | 236 | 244 | 118 | 155 | 136 |
| iid 2 % | 241 | 241 (242) | 281 | 265 | 295 | 301 | 237 | 244 | 118 | 169 | 137 |
| iid 5 % | 337 | 332 (343) | 372 | 268 | 296 | 301 | **238** | 244 | 118 | 212 | 145 |
| iid 10 % | 462 | 357 (359) | 416 | 359 | 298 | 302 | **239** | 244 | 119 | 281 | 157 |
| iid 20 % | 1 059 | 478 (480) | 556 | 400 | 414 | 437 | **312** | 360 | 121 | 415 | 178 |
| état 5 % | 238 | 238 (239) | 276 | 269 | 298 | 303 | 238 | 244 | 119 | 153 | 144 |
| état 10 % | 240 | 240 (242) | 281 | 271 | 300 | 306 | 239 | 244 | 120 | 168 | 157 |
| état 20 % | 332 | 330 (341) | 288 | 369 | 404 | 415 | 309 | 359 | 160 | 197 | 176 |
| **essai 2 rejoué (S)**, point calibré | 352 | **352** | 387 | 466 | 404 | 409 | 344 | 463 | 127 | **164** | 159 |
| idem, plage sur la grille (t0, décalage) | 341–434 | **341–434** | 272–387 | 453–468 | 401–430 | 408–438 | 326–345 | 463–499 | 121–129 | **159–165** | 152–160 |
| essai 2, modèle I (rejeté, t0 = +5 s) | 603 | 485 | 550 | 509 | 447 | 491 | 435 | 492 | 145 | 245 | 175 |

Pour b, la valeur 434 s de la plage vient d'un seul point de la grille (décalage 99 s,
t0 = +5 s) ; les 21 autres points donnent 341 à 354 s (`out/tailgrid.txt`).

Débit utile médian de b : 17,4 Kio/s sans perte, 12,3 à 5 %, 8,6 à 20 % **[SIMULATION]**. Essai
rejoué au point calibré : 4 096 Kio en 352 s = 11,6 Kio/s **[SIMULATION]** ; réel, sur la même
base de temps (depuis l'ouverture de la caméra, horloge de la trace 1) : événement `complete` à
101,4 + 261,6 = 363,0 s, soit 4 096 Kio / 363,0 s = 11,3 Kio/s **[MESURE]**. (Le « 11,7 Kio/s »
du rapport d'essai correspond à 4 194 304 octets en 358 s depuis le premier verrouillage, en ko/s
décimaux ; en Kio/s sur cette base : 11,4.)

Lecture **[RAISONNEMENT sur SIMULATION]** :
- Pertes groupées (état, essai rejoué) : V1 actuel ≈ T = 32 ; les parités par symbole
  **ralentissent** (+12,5 à +26,6 % de paquets par symbole, sans perte à réparer à l'intérieur
  d'un symbole).
- Pertes indépendantes ≥ 5 % : T = 32 gagne 28 % (5 %), 33 % (10 %), 35 % (20 %) sur b ; les
  parités par symbole ne battent b qu'à partir de 5–10 % et restent toujours derrière T = 32.
- T = 32 à petits blocs (es) : même robustesse que e jusqu'à 10 % de pertes indépendantes (244 s,
  +3,8 % sans perte : +0,65 % de symboles émis (en-têtes Merkle des petits chunks, K = 1 031),
  le reste lié au carrousel de 128 blocs, non analysé en détail), moins
  bon à 20 % (360 s contre 312) et nettement moins bon sur l'essai rejoué (463–499 s) : avec
  8 fois plus de blocs, une visite ratée attend 8 fois plus longtemps sa revisite (queue 124 à
  227 s, §4).
- Le report des fragments entre visites (a → b) vaut déjà 23 % à 10 % et 55 % à 20 %.
- R = K/2 (h) : sur l'essai rejoué, 272 à 387 s selon le calage (b : 341 à 354 s) ; aucune
  conclusion n'en tient. Sans perte, il coûte +17 %.
- f4 double la charge par tuile : c'est l'en-tête V1 (28 octets sur 60) qui est amorti.

### 3.3 Fichier de 32 Mio (C = 128), 8 graines **[SIMULATION]**

`python research/tools/study/fragments_sim.py campaign --C 128 --seeds 8 --jobs 4 --opts b,h,c,d1,e,es,f4,bi,ei --losses iid:0.02,iid:0.05,iid:0.1,trace:S --tag c128`
(288 exécutions en 231 s, `out/campaign_c128.txt`). Médiane du temps total / de la queue
93,75→100 %, s. Ligne « essai 2 en boucle » : point calibré (101,4 s, t0 = +2 s) puis plage sur
une grille réduite (`python research/tools/study/fragments_sim.py tailgrid --C 128 --seeds 2 --jobs 4 --opts b,h,c,d1,e,es,bi,ei --t0s=-2,0,2,4,6`,
160 exécutions, `out/tailgrid_c128.txt` ; décalage 99 ou 101,4 s × 5 valeurs de t0).

| Profil | b actuel | h | c | d1 | e T=32 | es petits blocs | f4 (hyp.) | bi | ei |
|---|---|---|---|---|---|---|---|---|---|
| iid 2 % | 1 943 / 226 | 2 325 / 281 | 2 181 / 264 | 2 423 / 293 | 1 938 / 234 | 1 961 / 243 | 969 / 117 | 1 325 / 21 | 1 089 / 4 |
| iid 5 % | 2 894 / 233 | 3 439 / 381 | 2 183 / 264 | 2 424 / 293 | **1 939** / 234 | 1 961 / 243 | 970 / 117 | 1 704 / 37 | 1 137 / 5 |
| iid 10 % | 2 910 / 216 | 3 478 / 280 | 3 237 / 257 | 2 426 / 293 | **1 940** / 234 | 1 961 / 243 | 970 / 117 | 2 251 / 40 | 1 222 / 7 |
| essai 2 en boucle (S), point calibré | 3 841 / **1 134** | 3 428 / 1 073 | 3 290 / 423 | 3 671 / 576 | 3 837 / 1 515 | 4 887 / 2 165 | 1 779 / 625 | **1 437 / 19** | 1 345 / 3 |
| idem, plage sur la grille | 3 823–3 841 / 1 082–1 258 | 3 283–3 425 / 1 024–1 164 | 3 287–3 290 / 309–432 | 3 665–3 671 / 559–637 | 3 825–3 840 / 1 361–1 640 | 4 739–4 890 / 2 031–2 245 | - | **1 433–1 445 / 14–25** | 1 340–1 345 / 2–9 |

La queue du carrousel P0 croît avec C (DOSSIER §7.2) : 16 à 107 s pour 16 chunks, 1 082 à
1 258 s pour 128 dans les conditions de l'essai rejouées en boucle (extrapolation) ; aucune
option de fragment ne la résorbe, les petits blocs (es) l'aggravent, l'ordre entrelacé la
supprime **[SIMULATION]**.

## 4. La queue à partir de 93,8 % (15/16 → 16/16)

**[MESURE]** Chunk 15 vérifié à 260,9 s, chunk 16 à 363,8 s (horloge de la trace 1 ; trace 2 :
159,48 s et 262,39 s, décalage 101,4 s) : ≈ 103 s, soit 28 % du temps total pour les derniers
6,25 % ; 70 s consécutives sans aucun symbole nouveau (rapport d'essai) alors que 540 captures
valides par voie et par seconde arrivaient. (Le rapport d'essai date le 15/16 de 17:25:59, soit
263 s sur cette horloge : les heures affichées et les instantanés d'une seconde de la trace
diffèrent de 1 à 2 s.)

**[SIMULATION calibrée]** Visites P0 au point calibré (t0 = +2 s, `out/tail.txt`) : une visite
dure 30,6 s sur H/V/D et 61,2 s sur B (119,10 Hz, slots manifeste compris). Le dernier bloc est
le **bloc 7** :

| Voie | Visite du bloc 7 | Conditions |
|---|---|---|
| H | 94 → 124 s | arrêt forcé à 91,9 s, caméra aveugle jusqu'au premier verrouillage de la trace 2 (≈ 102,9 s), puis téléphone en mouvement (≈ 34 % d'échecs par capture) : visite incomplète |
| D | 339 → 369 s | bloc décodé à 352 s simulé (réel : 363,8 s ; taux d'échec par capture de H entre 18 et 67 % par seconde de 335 à 347 s, événements `pause`/`resume` à 345,8 et 347,0 s) |
| B | 430 s | - |
| V | 461 s | - |

Entre 124 s et 339 s, aucune voie n'émettait le bloc 7 : la queue est l'attente de la
**revisite**, fixée par l'ordre du carrousel. Ce mécanisme ne dépend pas des fragments.

**Sensibilité au calage.** Commande :
`python research/tools/study/fragments_sim.py tailgrid --seeds 3 --jobs 6 --opts a,b,h,c,d1,d2,e,es,f4,bi,ei --t0s=-4,-3,-2,-1,0,1,2,3,4,5,6`
(726 exécutions, `out/tailgrid.txt`, `out/tailgrid.json`). Grille : décalage de la trace 2 de
99 s (ancienne valeur) ou 101,4 s × t0 de −4 à +6 s (± 4 s autour des deux points calibrés,
0 s et +2 s) ; en chaque point, médiane sur 3 graines ; on donne la **plage** de ces médianes
sur les 22 points. Rappel : c'est une **SIMULATION** calée sur **une seule réalisation** de
l'essai ; les graines ne font varier que la phase caméra et les tirages par image.

| Option | Queue 93,75 % → 100 % (s) | Temps total (s) |
|---|---:|---:|
| b actuel (a identique) | 16 à 107 | 341 à 434 (341 à 354 hors un point) |
| h R = K/2 | 23 à 116 | 272 à 387 |
| c XOR 9/8 | 51 à 187 | 453 à 468 |
| d1 RS(10,8) | 23 à 108 | 401 à 430 |
| d2 produit 8×8 | 23 à 106 | 408 à 438 |
| e T = 32 | 7 à 96 | 326 à 345 |
| es T = 32 petits blocs | 124 à 227 | 463 à 499 |
| f4 (hyp.) | 7 à 17 | 121 à 129 |
| **bi entrelacé** | **0 à 1** | **159 à 165** |
| ei entrelacé | 0 | 152 à 160 |

Au point calibré (101,4 s, t0 = +2 s), la queue médiane sur 20 graines vaut b 100 s, c 62 s,
d1 93 s, e 94 s, bi 0 s (`out/campaign_c16.txt`) ; au point calibré de l'ancienne version
(99 s, t0 = 0) : b 88 s, c 63 s, d1 31 s. Ces écarts entre options ne résistent pas à la grille.

Ce qui tient **[RAISONNEMENT sur SIMULATION]** :
- e ≈ b (queue et total du même ordre sur toute la grille) : T = 32 ne traite pas la queue ;
- c, d1, d2 allongent le temps total (453 à 468 s, 401 à 430 s, 408 à 438 s, contre 341 à 354 s
  pour b hors un point) ; leur effet sur la queue dépend du calage et n'est pas conclusif ;
- es aggrave la queue (8 fois plus de blocs dans le carrousel) ;
- l'ordre entrelacé, qui répartit chaque bloc sur toute la durée d'émission, supprime la queue
  (0 à 1 s) et divise le total par ≈ 2,1 sans toucher au format.

## 5. RaptorQ à T = 32 : coût réel

Paquet autonome `crates/sim/examples/fragments_study` (crate `raptorq` =2.0.2, OTI explicite
Z = N = 1, Al = 4, SBN 0, comme `crates/fountain`). Construction et exécution :
`source tools/env.sh && CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/study cargo build --release --offline --manifest-path crates/sim/examples/fragments_study/Cargo.toml`
puis `vq-fragments-study.exe cli|encode|decode|mem 256|mem 32|overhead 2000`, et
`memgen <T> <fichier>` / `memdec <fichier>` (§5.1). Portes du paquet : `cargo fmt --check`,
`cargo clippy --all-targets -- -D warnings` et `cargo test` (2 tests, dont l'aller-retour du
fichier d'échange `memgen` → `memdec` avec décodage vérifié) passent (§9).

### 5.1 Temps **[MESURE, PC]** (`out/raptorq_bench_2.txt`, machine peu chargée)

| Mesure | T = 256 | T = 32 |
|---|---:|---:|
| K pour C = 16 (F = 262 272) / C = 409 600, 100 Gio (F = 262 752) | 1 025 / 1 027 | 8 196 / 8 211 |
| Décodage d'un bloc, exactement K symboles, 10/25/40 % de sources remplacées (médianes) | 2,16 / 2,14 / 2,18 ms | 15,82 / 15,27 / 15,73 ms |
| idem, 100 Gio | 2,10 / 2,09 / 2,08 ms | 14,98 / 14,82 / 15,30 ms |
| Plan d'encodage (une fois par K) | 1,8 ms | 20,1 ms |
| Encodeur de bloc (plan en cache) | 0,63 ms | 1,98 ms |
| Génération de réparations | 3,1 M symboles/s | 1,4 M symboles/s (45 Mo/s) |
| Pic mémoire du processus **complet** `mem` (plan, bloc source et encodeur vivants pendant le décodage ; à ne pas attribuer au décodeur seul) | 8 294 400 o | 26 144 768 o |

Mémoire d'un processus qui **ne fait que décoder**, comme le récepteur (ni plan ni encodeur)
**[MESURE, PC]** : `vq-fragments-study memgen <T> <fichier>` écrit les symboles reçus (même
tirage que `mem`, 25 % de sources perdues, K + 2 symboles), puis `vq-fragments-study memdec
<fichier>` les charge, lit l'ensemble de travail, décode, vérifie l'empreinte du bloc et lit le
pic (`out/raptorq_mem_decode_seul.txt`, 3 exécutions de `memdec` par T) :

| Mesure | T = 256 (1 027 symboles) | T = 32 (8 198 symboles) |
|---|---:|---:|
| Ensemble de travail après chargement des symboles | 5 279 744 à 5 300 224 o | 5 324 800 à 5 640 192 o |
| Pic après décodage | 6 955 008 à 7 000 064 o | 16 613 376 à 16 650 240 o |
| Surcoût du décodage (pic − après chargement) | ≈ 1,7 Mo | ≈ 11,0 à 11,3 Mo |
| Processus générateur seul (plan + encodeur, `memgen`) | 7 643 136 o | 15 826 944 o |

Écart dû au passage à T = 32 pour un décodeur : 16,63 − 6,97 ≈ **+9,6 Mo** de pic (et non
+17,9 Mo, écart du processus complet `mem` qui compte aussi le plan d'encodage et l'encodeur).
Réexécution de `mem` dans ce lot : 8 245 248 et 8 294 400 o (T = 256), 25 567 232 et
26 083 328 o (T = 32).

Rapport de décodage T = 32 / T = 256 : ×7,2 (première exécution : 15,1–16,1 ms contre
2,04–2,11 ms). Une exécution sur machine chargée par les simulations et les autres agents a donné
41–74 ms contre 6,3–7,9 ms (`out/raptorq_bench_machine_chargee.txt`) : rapport du même ordre.

### 5.2 Surcoût de réception **[MESURE]** (`out/raptorq_overhead.txt`)

Échecs du décodage avec exactement K + h symboles distincts aléatoires (25 % de sources
perdues), 2 000 essais : T = 256 : h = 0 → 16 (0,80 %), h = 1 → 0, h = 2 → 0 ; T = 32 : h = 0 →
9 (0,45 %), h = 1 → 0, h = 2 → 0. Aucun surcoût de réception notable à K = 8 196.

### 5.3 Ordre de grandeur sur ARM **[RAISONNEMENT sur MESURES]**

`research/reports/M3_ffi_arm.md` §5.1 : décodage `raptorq_decode_10pct_repair` (K = 1 026) sur le
Galaxy S24+ : 2,75 ms et 1,94 ms (deux exécutions). La même mesure reproduite sur ce PC
(`vq-fragments-study cli`) : 2,06 ms puis 2,25 ms. Rapport ARM/PC ≈ 0,86 à 1,34, d'où **≈ 13 à
21 ms par bloc T = 32 sur le S24+** (extrapolation : le rapport mesuré à K = 1 026 peut ne pas
se transposer à K = 8 196 ; mesure ARM : NOT RUN). Au débit actuel (≈ 0,07 bloc/s) c'est
négligeable ; à 300 ko/s (≈ 1,1 bloc/s) ≈ 2 % d'un cœur.

### 5.4 Effet sur la mémoire et le disque du récepteur **[RAISONNEMENT sur code + MESURE]**

- Plus d'assemblage ni de fragments persistés (ADR 0007 sans objet pour ce profil).
- Enregistrement de segment : le format actuel (268 o pour 256 o, +4,7 %) ne convient pas ; un
  enregistrement par symbole de 32 o (bloc 4 + ESI 3 + drapeau 1 + 32 + CRC 4 = 44 o) coûte
  +37,5 % ; regrouper 8 symboles d'un même bloc par enregistrement ramène à ≈ +13 %. Le plafond
  temporaire 1,5·S + 64 Mio reste tenable avec le regroupement.
- Déduplication : 12 o par symbole suivi → 96 Kio par bloc suivi au lieu de 12 Kio ;
  `tracked_blocks` = 256 → ≈ 24 Mio au lieu de 3 Mio : à réduire (32 blocs ≈ 3 Mio) ou à
  compacter (bitmap d'ESI sources).
- Décodeur : même volume de données par bloc, ×8 entrées ; dans un processus qui ne fait que
  décoder, ≈ +9,6 Mo de pic par décodeur simultané par rapport à T = 256 (≈ 11 Mo pour le
  décodage T = 32 lui-même, contre ≈ 1,7 Mo à T = 256) **[MESURE, PC]** (§5.1 ; sur ARM :
  NOT RUN). La trace réelle de l'essai 2 montre un `rss_bytes` de 200 179 712 à
  267 468 800 octets, soit **190,9 à 255,1 Mio**, pour une cible de 256 Mio RSS (DOSSIER §8) : le
  maximum est sous la cible, à moins de 1 Mio d'elle **[MESURE]**. Marge quasi nulle : avec la
  concurrence de 2 décodages prévue par le kit (DOSSIER §8), ≈ 2 × 9,6 ≈ 19 Mo seraient à
  trouver ailleurs **[RAISONNEMENT]**.

## 6. Tableau de synthèse par option

| Option | Rendement (iid p) | Surcoût fixe | Format | RAM / disque RX | Complexité | Oracles / P0 |
|---|---|---|---|---|---|---|
| a V1 sans report | (1−p)⁸ par émission | 0 | V1 | - | - (borne basse) | conforme |
| **b V1 actuel** | (1−p)⁸, sources cumulées | 0 | V1 | fragments persistés ≤ 4·K/bloc, ≤ 1/4 du plafond | en place | conforme (profil de référence) |
| h R = K/2 | idem, 1,5·K/visite | +20 % de paquets par visite | V1 inchangé ; ordre ≠ ordre P0 normatif (R = ⌈K/4⌉) → politique expérimentale R1 | aucun | faible (ordonnanceur) | P0 reste disponible |
| c XOR 9/8 | P(≥8/9) | +12,5 % | `frag = 8` refusé par V1 → nouvelle version de paquet + signal manifeste | masque de fragments 9 bits (format d'enregistrement) | moyenne | nouveaux vecteurs, ADR |
| d1 RS(10,8) | P(≥8/10) | +25 % | idem, `frag` 8..9 ; RS raccourci (`RsCodec::new(10,8)` existe) | idem | moyenne | idem |
| d2 produit 8×8 | décodage itératif | +26,6 % | identité de groupe/ligne/colonne dans l'en-tête | état de groupe persistant | élevée | oracle `v3_vectors.py` (XOR produit) réutilisable |
| **e T = 32** | 1 − p (optimal) | 0 (même charge 32 o) | manifeste `T = 32` (refusé proprement par V1) + version de paquet distincte, `frag = 0` ; PHY P0 inchangé | décodage ×7,2 (15–16 ms/bloc PC) ; ≈ +9,6 Mo de pic par décodeur (processus de décodage seul) ; dédup ×8 ; nouvel enregistrement | moyenne à élevée (wire, fountain générique en T, sched, rx, ffi, Android) | nouveau profil ADR, vecteurs propres ; V1/V2/E3 intacts |
| es T = 32, petits blocs (variante du kit) | 1 − p (comme e) | +3,8 % sans perte (simulé ; dont +0,65 % de symboles émis) ; queue du carrousel ×8 en nombre de blocs (essai rejoué 463–499 s contre 341–354 s) | comme e, plus chunks de 32 Kio : nouveau découpage, Merkle plus profond (d + 3), 8 fois plus de chunks dans le manifeste | décodeur par bloc K = 1 031 (temps et mémoire à T = 32, K = 1 031 : NOT RUN) ; 8 fois plus de blocs suivis | élevée (format de chunk, Merkle, sched, rx) | nouveau profil ; non recommandée (queue) |
| f bulk V2 | 1 − p_tuile si une tuile = un paquet | −50 % de paquets (×2 charge/tuile) | 384 o : **impossible dans une tuile P0** (96 o) ; P1-Turbo (H2/V2/D2) ou nouveau mapping sur 4 tuiles (f4, hypothèse) | chemin `ingest_symbol` déjà prévu | élevée (PHY P1 ou nouveau mapping, robustesse RS(192,144) non mesurée) | P1 du kit ; f4 hors kit |

Contrôle des oracles du kit, exécutés pendant ce lot **[MESURE]** :
`python -I reference_vectors.py --check` → PASS ; `python research_vectors.py --check` → PASS ;
`python -I v3_vectors.py --check` → PASS. Ce lot ne modifie aucun format.

## 7. Recommandation et plan de changement minimal

**Ce qui doit rester strictement conforme au kit** : P0 (géométrie, Haar, RS(96,60), paquet V1,
`frag` 0..7, manifeste V1 `T = 256`), ordre P0 de référence disponible et testé, fixtures et
trois oracles, bulk V2/E3 tels que spécifiés, invariants (aucun retour, B autonome, Merkle +
SHA-256 avant publication).

1. **Ne pas ajouter de parité par symbole en P0** (c, d1, d2) : à pertes groupées (essai 2
   rejoué) +15 à +32 % de temps total au point calibré (plages sur la grille : c 453–468 s,
   d1 401–430 s, d2 408–438 s contre 341–354 s pour b) ; à pertes indépendantes toujours
   dominées par T = 32.
   Résultat négatif à conserver (RECHERCHE_V3 §11 : « une variante perdante est conservée comme
   résultat négatif »). R6 (VQ-033) reste pertinent pour des effacements structurés **entre
   symboles**, pas contre la fragmentation.
2. **Priorité à l'ordre entrelacé** (lot ordonnancement, `crates/sched`) : c'est le levier de la
   queue à partir de 93,8 % (rejeu, plages sur la grille de calage : total 341–354 s → 159–165 s,
   queue 16–107 s → 0–1 s ; 32 Mio en boucle : 3 823–3 841 s → 1 433–1 445 s, queue
   1 082–1 258 s → 14–25 s) **[SIMULATION, une seule réalisation de l'essai rejouée]**. Conserver `P0Carousel` comme référence ; `fragments_sim.py`
   peut servir de banc de non-régression (option `bi`) : l'implémentation entrelacée réelle doit
   y être reproduite avant comparaison (ici : variante naïve).
3. **Instrumenter la mesure qui manque** (lot récepteur/trace, fichiers `crates/ffi/src/session/
   trace.rs` et `telemetry.rs`, en cours de modification par un autre lot) : en trace opt-in, par
   image et par voie, le masque 18 bits des tuiles décodées et l'identité (bloc, ESI, fragment)
   des paquets reçus. Critère : calculer sur un essai physique la perte **par paquet émis** de
   chaque voie et la probabilité conjointe de perte des fragments d'un même symbole.
4. **Profil expérimental « P0-T32 »**, à n'engager que si l'essai instrumenté montre des pertes
   indépendantes ≥ 2–3 % par paquet émis sur au moins une voie (seuil p* = 2,75 %), ou dès que
   l'ordre entrelacé est en place et que les pertes iid dépassent 5 % (gain −32 à −57 %). La
   variante du kit à blocs plus petits (es : chunks de 32 Kio, K = 1 031) n'est **pas retenue** :
   même rendement à pertes indépendantes ≤ 10 %, mais 8 fois plus de blocs dans le carrousel
   (queue rejouée 124–227 s, total 463–499 s) et un nouveau découpage en chunks avec Merkle
   plus profond ; son coût de décodage à K = 1 031 est NOT RUN. Plan :
   - ADR « profil P0-T32 » (RECHERCHE_V3 §1 : identifiant distinct, vecteurs, parser borné,
     découverte, interopérabilité) ;
   - `crates/wire` : version de paquet distincte (aucun parseur V1/V2/E3 ne l'accepte), même
     disposition d'octets que V1 avec `frag = 0` ; manifeste identique sauf `T = 32` (un
     récepteur V1 le refuse par `WireError::SymbolSize` et peut afficher « profil non pris en
     charge ») ; `ManifestV1::parse` inchangé, nouveau parseur dédié ;
   - `crates/fountain` : T paramétrable (aujourd'hui `SYMBOL_SIZE = 256` et `[u8; 256]`) ;
   - `crates/sched` : spécification de paquet sans fragment, K et R propres au profil ;
   - `crates/rx` : ingestion directe de symboles de 32 o, enregistrement de segment versionné
     (regroupé), dimensionnement de la déduplication ; `crates/ffi`, Android : affichage du profil ;
   - tests : vecteurs T32 générés par un oracle Python **distinct** du kit (`tools/sim/`), refus
     croisés V1↔T32 (manifeste et paquets, sans corruption d'état), conformité RaptorQ T = 32
     (K exact, pertes aléatoires, K = 8 196 et 8 211), crash/reprise du nouvel enregistrement,
     T08 rejoué sur T32, banc `fragments_sim.py` ; P0 et les trois oracles inchangés et PASS.
5. **Capacité** (au-delà de ce lot) : la charge utile V1 n'est que 32/96 octets par tuile ; le
   doublement simulé de f4 vient de l'en-tête amorti. La voie du kit est P1-Turbo/bulk V2 ; un
   mapping bulk sur 4 tuiles P0 serait un nouveau profil PHY dont la robustesse (RS(192,144),
   25 % de parité contre 37,5 %, effacements par tuile) est NOT RUN.
6. **R = K/2 seul (h)** : non recommandé comme réglage fixe (+17 % sans perte ; sur l'essai
   rejoué, 272 à 387 s selon le calage, donc sans conclusion) ; sans objet si l'ordre est
   entrelacé.

## 8. Limites

- Le simulateur ne modélise ni l'acquisition du manifeste, ni la charge CPU du récepteur, ni le
  LRU d'assemblage (report supposé parfait pour b ; plafonds ADR 0007 non atteints à ces
  tailles), ni les présentations en retard de l'émetteur (fréquence moyenne 119,10 Hz).
- Modèle S : hypothèses (décodage de l'état majoritaire d'une pose mixte, 1,6 ms entre rangées
  de tuiles, phase caméra régulière à 30,1 i/s) ; t0 ajusté (−14…+5 s, retenu +2 s, contraint à
  quelques secondes près) ; décalage de la trace 2 (101,4 s, déduit de l'événement `complete`)
  connu à ±1 s. Il reproduit **une** réalisation de l'essai, il ne le mesure pas. Les temps totaux
  rejoués sont stables sur la grille de calage (§4) ; la longueur de la queue ne l'est pas
  (facteur jusqu'à 6 pour b) : seules les conclusions qualitatives sur la queue sont retenues.
- Au-delà de 380 s, les rejeux répètent la trace 2 en boucle ; les résultats « 32 Mio, essai 2
  en boucle » sont une extrapolation de ces conditions.
- Les options c, d1, d2, e, f4 sont simulées sans perte propre supplémentaire (par exemple
  erreurs résiduelles de RS(192,144) pour f4) ; « bi/ei » est une variante naïve d'entrelacement,
  pas le futur ordonnanceur.
- Option es : simulée avec les échecs RaptorQ mesurés à K = 8 196 (T = 32) ; décodage et mémoire
  à K = 1 031 non mesurés (NOT RUN).
- Coûts ARM : extrapolés (NOT RUN). Aucun essai physique n'a été lancé par ce lot (NOT RUN) ;
  `vorqalux-tx.exe` n'a pas été exécuté.

## 9. Reproduction

```
source tools/env.sh
python -m unittest discover -s research/tools/study -p "test_*.py" -v
python research/tools/study/trace_losses.py
python research/tools/study/fragments_sim.py calibrate --seeds 8 --jobs 6
python research/tools/study/fragments_sim.py funnel --seeds 8
python research/tools/study/fragments_sim.py tail
python research/tools/study/fragments_sim.py tailgrid --seeds 3 --jobs 6 --opts a,b,h,c,d1,d2,e,es,f4,bi,ei \
  --t0s=-4,-3,-2,-1,0,1,2,3,4,5,6
python research/tools/study/fragments_sim.py tailgrid --C 128 --seeds 2 --jobs 4 --opts b,h,c,d1,e,es,bi,ei \
  --t0s=-2,0,2,4,6
python research/tools/study/fragments_sim.py campaign --seeds 20 --jobs 6 --opts a,b,h,c,d1,d2,e,es,f4,bi,ei \
  --losses iid:0,iid:0.01,iid:0.02,iid:0.05,iid:0.1,iid:0.2,state:0.05,state:0.1,state:0.2,trace:S,trace:I --tag c16
python research/tools/study/fragments_sim.py campaign --C 128 --seeds 8 --jobs 4 --opts b,h,c,d1,e,es,f4,bi,ei \
  --losses iid:0.02,iid:0.05,iid:0.1,trace:S --tag c128
python research/tools/study/yield_table.py
M=crates/sim/examples/fragments_study/Cargo.toml
export CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/study
cargo fmt --check --manifest-path $M
cargo clippy --release --offline --all-targets --manifest-path $M -- -D warnings
cargo test --release --offline --manifest-path $M
cargo build --release --offline --manifest-path $M
E=$CARGO_TARGET_DIR/release/vq-fragments-study.exe
$E all 2000
for T in 256 32; do $E mem $T; $E memgen $T sym$T.bin; $E memdec sym$T.bin; done
```

Ancienne version (décalage de la trace 2 de 99 s) : sorties conservées dans
`research/tools/study/out/decalage99/` ; `python research/tools/study/trace_losses.py --trace2-offset 99 --out
<fichier>` et l'option `--trace2-offset 99` de `fragments_sim.py` la reproduisent.

Le simulateur exige NumPy (2.4.2 utilisé) ; sous Windows, limiter `--jobs` selon la mémoire
libre (≈ 2,4 Go disponibles pendant ce lot).
