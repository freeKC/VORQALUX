# M4, ordonnancement de l'émetteur : fin de transfert sans attente du carrousel

Date : 2026-12-02. Nature des preuves : **simulation logique** (aucun canal optique, aucun
matériel) : banc rapide au niveau paquet (`vq_sched::packet_sim`) recoupé par le pipeline
complet RaptorQ + vq-rx de `vorqalux logical` (simulation logique : vrai codage RaptorQ, vrai
récepteur vq-rx et son disque, mais ni optique ni téléphone). Essai physique avec le nouvel
ordonnancement : **NOT RUN**. Décision : ADR 0010 (`docs/adr/0010-ordonnancement-fenetre-conjointe.md`).

## 1. Problème mesuré et existant

Essai 2 (`M3_physique_essai2.md`, 4 Mio, C = 16, K = 1025) : 15/16 chunks (93,75 %) à 17:25:59,
fichier complet à 17:27:39, dont 70 s sans symbole nouveau, l'émetteur rediffusant des blocs
complets. Minimum théorique 16 × 1025 / 157,5 = 104 s.

Existant dans `crates/sched` avant ce lot (commit 303fae6) :

| Élément | Rôle | Utilisé par l'émetteur ? |
|---|---|---|
| `P0Carousel` | ordre exact DOSSIER §7.1 (offsets floor(lane·C/4), K sources puis R réparations par visite) | **oui** : `TxConfig::default()` → `PolicyChoice::P0Carousel`, seul ordre de `vorqalux-tx` (`prepare.rs`, `main.rs`, `selftest.rs`) |
| `R1sAffinePolicy` | permutation affine par tour (RECHERCHE_V2 §3.2), oracle Python | non (expérimental, tests seulement) |
| `InterleavedPolicy { window }` | entrelacement des rangs sur W blocs (W ≤ 32), offsets P0 | non (expérimental) |
| `TxSession` | fichier, manifeste, cache LRU d'encodeurs (≥ 4 × blocs en vol), `next_packet(lane)`, état de reprise | oui |
| `Broadcaster`, `FramePipeline` | tenues B / détails, 18 paquets par mise à jour de voie | oui |

`vorqalux logical --loss` appliquait déjà les pertes **par paquet** (un tirage par
`next_packet`, donc par fragment de 32 octets ; un symbole exige ses 8 fragments ; les
fragments des sources sont persistés par vq-rx et s'additionnent d'une visite à l'autre) :
aucune correction n'était nécessaire. Le lot ajoute `--schedule` et les compteurs de ressources
du récepteur au rapport (`rx_resources` : pic d'octets temporaires, pic de blocs suivis, pic
mémoire estimée, `block_loads`, `fragment_index_loads`, `tracker_evictions`), ainsi que la
durée au rythme P0 et le minimum C·K.

## 2. Banc de simulation

`crates/sched/src/packet_sim.rs` rejoue l'ordre exact des paquets produits par une
`SchedulePolicy` (slots manifeste compris) : à chaque top de 1/180 s, B émet 1 paquet, H, V, D
2 chacune (1260 paquets/s = 157,5 symboles/s toutes voies, slots manifeste compris, cadences de
l'essai 2 à 120 Hz). Récepteur modélisé comme vq-rx : symbole acquis si ses 8 fragments le sont,
fragments des sources cumulés entre émissions, fragments des réparations perdus si l'émission
est incomplète ; bloc vérifié à K + h symboles distincts, h tiré par bloc avec P(h ≥ j) = 0,01^j ;
ressources : blocs ouverts, octets temporaires (enregistrements de 268 octets, segments de 8
blocs supprimés/compactés selon les règles de vq-rx), relectures de segments du LRU
`tracked_blocks` = 256 (compteur `block_loads`), relectures de l'index des fragments (LRU 64,
compteur `fragment_index_loads`), encodeurs reconstruits par l'émetteur.

Scénarios (pertes par paquet émis, toutes voies observées sauf `bonly`) :

| Nom | Modèle |
|---|---|
| i1, i5, i10 | pertes indépendantes 1 %, 5 %, 10 % ; récepteur présent dès le premier paquet |
| trace | taux d'échec RS par seconde et par voie relus dans `research/reports/data/m3_essai2_trace_apres_reprise.jsonl` (256 secondes exploitables avant l'événement `complete` ; ≈ 80 s à 20–33 %, puis 0–5 % avec des rafales ; secondes sans paquet = aveugle), rejoués en boucle avec une phase tirée par graine |
| blind | 1 % indépendant + récepteur aveugle 30 s toutes les 180 s (phase tirée) |
| late | 1 % indépendant, arrivée à un instant uniforme dans le premier cycle de la voie B du P0 |
| bonly | voie B seule, 1 % (C ≤ 128) |

Le scénario `trace` prend le taux d'échec **par capture** comme probabilité de perte **par
paquet émis** : c'est pessimiste (chaque paquet de détail est capturé ≈ 1,5 fois et chaque
paquet de B ≈ 3 fois à 30 i/s). Pendant les 20 premières secondes de la trace (échecs par
capture 28,5 % en moyenne sur les quatre voies), le téléphone a gagné ≈ 143 symboles
uniques/s (2862 à t = 20 s), ce qui suppose bien moins de pertes par paquet émis qu'un
tirage indépendant à 28,5 % (avec 8 fragments par symbole, il ne resterait que
0,715^8 ≈ 7 % des symboles). Sur les 80 premières secondes, la moyenne tombe à 4707 / 80 ≈
59 symboles uniques/s (échecs par tranche de 20 s : 28,5 %, 34,6 %, 29,1 %, 22,7 %) : la
baisse vient aussi de l'émetteur P0, qui rediffusait des blocs déjà complets (reprise : 7
chunks sur 16 étaient déjà vérifiés avant l'arrêt forcé, `M3_physique_essai2.md`), et ne mesure
donc pas seulement les pertes. Valeurs relues dans
`research/reports/data/m3_essai2_trace_apres_reprise.jsonl` (maximum de `unique_symbols` par
seconde des événements `progress` ; échecs = Δ`rs_failures` / (Δ`packets_valid` +
Δ`rs_failures`)).

Politiques comparées : `p0`, `r1s`, `win8`/`win32`/`win128` (entrelacement par fenêtres, offsets
P0), `full` (entrelacement total W = C), `stag1` (départs pondérés 0, C/7, 3C/7, 5C/7 seuls),
`rot32` (`StaggeredPolicy` : fenêtres de 32 par voie, départs pondérés, rangs tournés),
`fullrot` (entrelacement total + rangs tournés : référence non bornée), `joint32`/`joint64`/
`joint128` (`JointPolicy`, ADR 0010).

Graines : 40 pour C = 16, 20 pour C = 128, 10 pour C = 400, **4 seulement pour C = 4096**
(coût : ≈ 10 à 30 s par run). Le p95 est calculé au rang le plus proche : avec 4 graines, p95 =
pire cas.

### Commandes exactes

```text
source tools/env.sh
cargo run --release -p vq-sched --example sched_compare -- \
  --chunks 16,128,400,4096 --seeds 40,20,10,4 \
  --trace research/reports/data/m3_essai2_trace_apres_reprise.jsonl \
  --policies p0,r1s,win8,win32,win128,full,stag1,rot32,fullrot,joint32,joint64,joint128 \
  --out m4.jsonl > m4.md
```

Sortie : `6216 runs en 222.1 s (32 threads)` ; « trace : 256 secondes exploitables ».

Recoupement par le pipeline complet RaptorQ + vq-rx de `vorqalux logical` (simulation
logique ; fichiers aléatoires de 4, 32 et 100 Mio, magasin vq-rx sur disque, un run par ligne) :

```text
vorqalux logical FICHIER --store DIR --lanes bhvd --p0-rates --loss 0.01|0.05 --seed S \
  --schedule p0|joint:64 --progress 0 [--measure-rss] --json
```

## 3. Validation du banc par le pipeline complet (simulation logique)

| Fichier | Pertes | Ordonnancement | Pipeline complet RaptorQ + vq-rx (simulation logique) : durée au rythme P0 / rapport | Banc (médiane) |
|---|---|---|---|---|
| 4 Mio (C = 16), graines 1–5 | 1 % | p0 | 232 s / 2,22–2,23 | 232 s / 2,23 |
| 4 Mio, graines 1–5 | 1 % | joint:64 | 122–123 s / 1,17–1,19 | 122 s / 1,18 |
| 32 Mio (C = 128), graine 1 | 1 % | p0 / joint:64 | 1934 s 2,32 / 1047 s 1,26 | 1934 s 2,32 / 1050 s 1,26 |
| 32 Mio, graine 1 | 5 % | p0 / joint:64 | 2900 s 3,48 / 1894 s 2,27 | 2900 s 3,48 / 1890 s 2,27 |
| 100 Mio (C = 400), graine 1 | 1 % | p0 / joint:64 | 6071 s 2,33 / 3472 s 1,33 | 6071 s 2,33 / 3472 s 1,33 |
| 100 Mio, graine 1 | 5 % | p0 / joint:64 | 9107 s 3,50 / 6890 s 2,64 | 9106 s 3,49 / 6890 s 2,64 |

Ressources relevées sur ces runs `vorqalux logical` (compteurs de vq-rx ; RSS = pic du processus `vorqalux`
qui contient l'émetteur ET le récepteur, `PeakWorkingSet64` via PowerShell) :

| Cas | Pic octets temporaires | Pic blocs suivis | Pic mémoire estimée vq-rx | block_loads | fragment_index_loads | RSS processus |
|---|---|---|---|---|---|---|
| 4 Mio, 1 %, p0 (5 graines) | 1 376 888 – 1 385 844 | 4 | 2,62 Mo | 0 | 2 | non mesuré |
| 4 Mio, 1 %, joint:64 (5 graines) | 4 621 972 – 4 630 640 | 16 | 3,38 Mo | 10–12 | 16 | non mesuré |
| 32 Mio, 1 %, p0 / joint:64 | 1 028 852 / 18 762 932 | 4 / 64 | 2,63 / 4,23 Mo | 0 / 118 | 16 / 128 | 25,8 / 77,1 Mo |
| 32 Mio, 5 %, p0 / joint:64 | 38 160 548 / 44 962 576 | 113 / 128 | 4,95 / 6,29 Mo | 119 / 124 | 127 / 256 | 28,0 / 79,9 Mo |
| 100 Mio, 1 %, p0 / joint:64 | 1 100 492 / 18 827 288 | 4 / 64 | 3,06 / 4,24 Mo | 0 / 367 | 50 / 400 | 26,6 / 79,0 Mo |
| 100 Mio, 5 %, p0 / joint:64 | 114 493 044 / 132 394 500 | 256 / 256 | 7,54 / 7,88 Mo | 408 / 422 | 399 / 800 | 32,1 / 82,5 Mo |

L'écart de RSS (≈ +50 Mo) vient du cache de 68 encodeurs RaptorQ de l'émetteur (W + 4), dans
le même processus ; la mémoire estimée du récepteur (structures bornées de vq-rx) reste sous
8 Mo. RSS du récepteur seul sur Android : NOT RUN.

Écritures de fragments (compteur `fragments_persisted` de vq-rx), relevées après relecture
(2026-12-02, fichier aléatoire de 32 Mio, simulation logique) :

```text
vorqalux logical r32.bin --store DIR --lanes bhvd --p0-rates --loss 0.01 --seed 1 \
  --schedule p0|joint:64 --progress 0 --json
```

| Ordonnancement | durée au rythme P0 | fragments_persisted | pic octets temporaires | block_loads | fragment_index_loads |
|---|---|---|---|---|---|
| p0 | 1933,6 s | 4 026 | 1 028 852 | 0 | 16 |
| joint:64 | 1046,9 s | 58 458 | 18 762 932 | 118 | 128 |

La fenêtre conjointe écrit ≈ 14,5 fois plus de fragments sur le stockage du récepteur à 1 %
de pertes. Effet sur l'usure de la mémoire flash du téléphone : NOT RUN (non mesuré).

## 4. Résultats du banc

Rapport = durée jusqu'au fichier complet / minimum C·K à 157,5 symboles/s (104 s pour C = 16,
833 s pour C = 128, 2606 s pour C = 400, 26 683 s pour C = 4096). « censurés » : runs non
terminés dans la limite (2 cycles de B ; 4 pour `bonly`) : aucun dans cette campagne.

### 4.1 Toutes les politiques (rapport médian / p95 / pire)

#### C = 16 (40 graines par cas) : rapport médian / p95 / pire au minimum C·K

| politique | i1 | i5 | i10 | trace | blind | late | bonly |
|---|---|---|---|---|---|---|---|
| p0 | 2,23 / 2,23 / 2,23 | 3,34 / 3,35 / 3,36 | 3,43 / 3,44 / 3,44 | 4,10 / 4,63 / 5,42 | 3,16 / 3,46 / 3,46 | 2,29 / 2,30 / 2,30 | 9,26 / 9,27 / 9,27 |
| r1s | 3,17 / 3,17 / 3,17 | 3,62 / 3,64 / 3,65 | 3,72 / 3,73 / 3,73 | 4,48 / 5,14 / 5,46 | 3,44 / 4,04 / 4,04 | 2,88 / 5,28 / 5,80 | 9,26 / 9,27 / 9,27 |
| win8 | 1,96 / 1,97 / 1,97 | 2,31 / 2,33 / 2,43 | 3,30 / 3,36 / 3,41 | 3,44 / 5,32 / 5,75 | 2,24 / 2,47 / 2,52 | 1,75 / 2,04 / 2,05 | 8,76 / 8,79 / 8,80 |
| win32 | 3,73 / 3,73 / 3,73 | 3,74 / 3,74 / 3,74 | 3,76 / 3,77 / 3,78 | 4,00 / 4,26 / 4,50 | 3,86 / 4,13 / 4,14 | 2,44 / 3,37 / 3,49 | 8,21 / 8,27 / 8,30 |
| win128 | 3,73 / 3,73 / 3,73 | 3,74 / 3,74 / 3,74 | 3,76 / 3,77 / 3,78 | 4,00 / 4,26 / 4,50 | 3,86 / 4,13 / 4,14 | 2,44 / 3,37 / 3,49 | 8,21 / 8,27 / 8,30 |
| full | 3,73 / 3,73 / 3,73 | 3,74 / 3,74 / 3,74 | 3,76 / 3,77 / 3,78 | 4,00 / 4,26 / 4,50 | 3,86 / 4,13 / 4,14 | 2,44 / 3,37 / 3,49 | 8,21 / 8,27 / 8,30 |
| stag1 | 1,42 / 1,43 / 1,43 | 3,04 / 3,05 / 3,06 | 3,12 / 3,13 / 3,13 | 4,17 / 4,56 / 4,59 | 2,81 / 3,17 / 3,17 | 2,00 / 2,01 / 2,01 | 9,26 / 9,27 / 9,27 |
| rot32 | 1,17 / 1,19 / 1,20 | 1,93 / 1,96 / 1,97 | 2,55 / 2,58 / 2,62 | 2,60 / 2,93 / 2,96 | 1,71 / 1,93 / 1,94 | 1,31 / 1,39 / 1,41 | 8,21 / 8,27 / 8,30 |
| fullrot | 1,17 / 1,19 / 1,20 | 1,93 / 1,96 / 1,97 | 2,55 / 2,58 / 2,62 | 2,60 / 2,93 / 2,96 | 1,71 / 1,93 / 1,94 | 1,31 / 1,39 / 1,41 | 8,21 / 8,27 / 8,30 |
| joint32 | 1,18 / 1,18 / 1,18 | 1,84 / 1,89 / 1,91 | 2,42 / 2,44 / 2,45 | 2,53 / 2,64 / 2,65 | 1,59 / 1,72 / 1,75 | 1,36 / 1,62 / 1,70 | 8,21 / 8,27 / 8,30 |
| joint64 | 1,18 / 1,18 / 1,18 | 1,84 / 1,89 / 1,91 | 2,42 / 2,44 / 2,45 | 2,53 / 2,64 / 2,65 | 1,59 / 1,72 / 1,75 | 1,36 / 1,62 / 1,70 | 8,21 / 8,27 / 8,30 |
| joint128 | 1,18 / 1,18 / 1,18 | 1,84 / 1,89 / 1,91 | 2,42 / 2,44 / 2,45 | 2,53 / 2,64 / 2,65 | 1,59 / 1,72 / 1,75 | 1,36 / 1,62 / 1,70 | 8,21 / 8,27 / 8,30 |

#### C = 128 (20 graines par cas) : rapport médian / p95 / pire au minimum C·K

| politique | i1 | i5 | i10 | trace | blind | late | bonly |
|---|---|---|---|---|---|---|---|
| p0 | 2,32 / 2,32 / 2,32 | 3,48 / 3,48 / 3,48 | 3,49 / 3,49 / 3,49 | 4,66 / 5,48 / 5,58 | 3,46 / 3,50 / 3,50 | 2,33 / 2,33 / 2,33 | 9,33 / 9,33 / 9,33 |
| r1s | 3,53 / 3,53 / 3,53 | 4,43 / 4,43 / 4,43 | 4,44 / 4,44 / 4,44 | 6,08 / 8,66 / 8,67 | 4,64 / 6,81 / 6,82 | 4,27 / 4,88 / 4,95 | 9,33 / 9,33 / 9,33 |
| win8 | 2,23 / 2,23 / 2,23 | 3,35 / 3,36 / 3,37 | 3,44 / 3,44 / 3,44 | 4,10 / 4,44 / 4,45 | 3,25 / 3,30 / 3,32 | 2,30 / 2,30 / 2,30 | 9,27 / 9,27 / 9,27 |
| win32 | 1,92 / 1,92 / 1,93 | 2,89 / 2,92 / 2,92 | 3,19 / 3,20 / 3,20 | 3,34 / 3,61 / 3,64 | 2,53 / 2,62 / 2,62 | 2,19 / 2,20 / 2,20 | 9,06 / 9,08 / 9,09 |
| win128 | 3,73 / 3,73 / 3,74 | 3,74 / 3,74 / 3,75 | 3,77 / 3,78 / 3,78 | 4,00 / 4,03 / 4,03 | 3,89 / 3,94 / 3,95 | 1,64 / 3,28 / 3,30 | 8,28 / 8,34 / 8,34 |
| full | 3,73 / 3,73 / 3,74 | 3,74 / 3,74 / 3,75 | 3,77 / 3,78 / 3,78 | 4,00 / 4,03 / 4,03 | 3,89 / 3,94 / 3,95 | 1,64 / 3,28 / 3,30 | 8,28 / 8,34 / 8,34 |
| stag1 | 1,34 / 1,34 / 1,35 | 3,30 / 3,30 / 3,30 | 3,31 / 3,31 / 3,31 | 5,46 / 5,96 / 5,96 | 4,55 / 4,65 / 4,66 | 2,00 / 2,00 / 2,00 | 9,33 / 9,33 / 9,33 |
| rot32 | 2,20 / 2,20 / 2,21 | 2,88 / 2,91 / 2,93 | 3,29 / 3,31 / 3,32 | 3,55 / 3,66 / 3,66 | 2,70 / 2,75 / 2,78 | 2,46 / 2,50 / 2,50 | 9,06 / 9,08 / 9,09 |
| fullrot | 1,18 / 1,19 / 1,20 | 1,95 / 1,97 / 1,99 | 2,60 / 2,62 / 2,62 | 2,75 / 2,84 / 2,87 | 1,66 / 1,71 / 1,76 | 1,38 / 1,41 / 1,41 | 8,28 / 8,34 / 8,34 |
| joint32 | 1,30 / 1,30 / 1,30 | 2,47 / 2,48 / 2,48 | 2,62 / 2,63 / 2,63 | 2,67 / 3,71 / 3,71 | 2,40 / 2,46 / 2,47 | 1,36 / 1,41 / 1,43 | 9,10 / 9,11 / 9,11 |
| joint64 | 1,26 / 1,26 / 1,27 | 2,27 / 2,28 / 2,28 | 2,56 / 2,58 / 2,58 | 2,63 / 2,65 / 2,66 | 2,11 / 2,14 / 2,14 | 1,39 / 1,52 / 1,52 | 8,82 / 8,84 / 8,85 |
| joint128 | 1,18 / 1,19 / 1,19 | 1,87 / 1,90 / 1,90 | 2,45 / 2,49 / 2,49 | 2,58 / 2,63 / 2,65 | 1,52 / 1,57 / 1,60 | 1,40 / 1,57 / 1,59 | 8,28 / 8,34 / 8,34 |

#### C = 400 (10 graines par cas) : rapport médian / p95 / pire au minimum C·K

| politique | i1 | i5 | i10 | trace | blind | late |
|---|---|---|---|---|---|---|
| p0 | 2,33 / 2,33 / 2,33 | 3,49 / 3,50 / 3,50 | 3,50 / 3,50 / 3,50 | 5,75 / 5,83 / 5,83 | 4,62 / 4,66 / 4,66 | 2,33 / 2,33 / 2,33 |
| r1s | 3,76 / 3,76 / 3,76 | 4,60 / 4,60 / 4,60 | 4,61 / 4,61 / 4,61 | 7,34 / 7,70 / 7,70 | 6,11 / 7,79 / 7,79 | 4,77 / 5,98 / 5,98 |
| win8 | 2,32 / 2,32 / 2,32 | 3,50 / 3,50 / 3,50 | 3,53 / 3,53 / 3,53 | 4,54 / 4,60 / 4,60 | 3,46 / 3,48 / 3,48 | 2,32 / 2,32 / 2,32 |
| win32 | 2,55 / 2,56 / 2,56 | 3,54 / 3,55 / 3,55 | 3,65 / 3,66 / 3,66 | 4,50 / 4,51 / 4,51 | 3,45 / 3,45 / 3,45 | 2,38 / 2,57 / 2,57 |
| win128 | 2,45 / 2,46 / 2,46 | 3,69 / 3,75 / 3,75 | 4,07 / 4,10 / 4,10 | 4,19 / 4,21 / 4,21 | 3,29 / 3,34 / 3,34 | 2,46 / 2,95 / 2,95 |
| full | 3,73 / 3,74 / 3,74 | 3,74 / 3,75 / 3,75 | 3,77 / 3,78 / 3,78 | 3,98 / 4,03 / 4,03 | 3,88 / 3,93 / 3,93 | 2,23 / 3,58 / 3,58 |
| stag1 | 1,34 / 1,34 / 1,34 | 3,33 / 3,33 / 3,33 | 3,33 / 3,33 / 3,33 | 5,79 / 5,98 / 5,98 | 3,97 / 4,63 / 4,63 | 2,01 / 2,01 / 2,01 |
| rot32 | 1,45 / 1,45 / 1,45 | 3,09 / 3,12 / 3,12 | 3,29 / 3,30 / 3,30 | 3,75 / 3,85 / 3,85 | 3,03 / 3,04 / 3,04 | 2,06 / 2,27 / 2,27 |
| fullrot | 1,19 / 1,20 / 1,20 | 1,97 / 1,99 / 1,99 | 2,60 / 2,64 / 2,64 | 2,82 / 2,94 / 2,94 | 1,68 / 1,69 / 1,69 | 1,38 / 1,41 / 1,41 |
| joint32 | 1,33 / 1,33 / 1,33 | 2,64 / 2,65 / 2,65 | 2,67 / 2,67 / 2,67 | 3,87 / 3,98 / 3,98 | 2,64 / 2,65 / 2,65 | 1,34 / 1,36 / 1,36 |
| joint64 | 1,33 / 1,33 / 1,33 | 2,64 / 2,65 / 2,65 | 2,67 / 2,67 / 2,67 | 2,67 / 3,98 / 3,98 | 2,64 / 2,65 / 2,65 | 1,35 / 1,37 / 1,37 |
| joint128 | 1,33 / 1,33 / 1,33 | 2,64 / 2,65 / 2,65 | 2,67 / 2,67 / 2,67 | 2,67 / 3,98 / 3,98 | 2,64 / 2,65 / 2,65 | 1,35 / 1,45 / 1,45 |

#### C = 4096 (4 graines par cas) : rapport médian / p95 / pire au minimum C·K

| politique | i1 | i5 | i10 | trace | blind | late |
|---|---|---|---|---|---|---|
| p0 | 2,33 / 2,33 / 2,33 | 3,50 / 3,50 / 3,50 | 3,50 / 3,50 / 3,50 | 5,81 / 5,83 / 5,83 | 9,33 / 15,45 / 15,45 | 2,33 / 2,33 / 2,33 |
| r1s | 4,29 / 4,29 / 4,29 | 4,65 / 4,65 / 4,65 | 4,65 / 4,65 / 4,65 | 8,44 / 9,16 / 9,16 | 6,73 / 8,56 / 8,56 | 4,81 / 7,77 / 7,77 |
| win8 | 2,33 / 2,33 / 2,33 | 3,50 / 3,50 / 3,50 | 3,50 / 3,50 / 3,50 | 4,63 / 4,65 / 4,65 | 3,49 / 3,50 / 3,50 | 2,33 / 2,33 / 2,33 |
| win32 | 2,32 / 2,32 / 2,32 | 3,48 / 3,48 / 3,48 | 3,49 / 3,49 / 3,49 | 4,63 / 4,63 / 4,63 | 3,48 / 3,49 / 3,49 | 2,33 / 2,33 / 2,33 |
| win128 | 2,28 / 2,28 / 2,28 | 3,43 / 3,43 / 3,43 | 3,47 / 3,47 / 3,47 | 4,53 / 4,53 / 4,53 | 3,44 / 3,44 / 3,44 | 2,32 / 2,32 / 2,32 |
| full | 3,73 / 3,74 / 3,74 | 3,75 / 3,75 / 3,75 | 3,78 / 3,79 / 3,79 | 3,88 / 3,89 / 3,89 | 3,75 / 3,75 / 3,75 | 2,15 / 3,10 / 3,10 |
| stag1 | 1,33 / 1,33 / 1,33 | 3,33 / 3,33 / 3,33 | 3,33 / 3,33 / 3,33 | 6,54 / 6,66 / 6,66 | 3,33 / 3,33 / 3,33 | 2,00 / 2,00 / 2,00 |
| rot32 | 1,38 / 1,38 / 1,38 | 3,33 / 3,33 / 3,33 | 3,35 / 3,35 / 3,35 | 4,60 / 4,63 / 4,63 | 3,32 / 3,32 / 3,32 | 2,00 / 2,01 / 2,01 |
| fullrot | 1,19 / 1,20 / 1,20 | 1,99 / 1,99 / 1,99 | 2,62 / 2,64 / 2,64 | 2,80 / 2,85 / 2,85 | 1,76 / 1,77 / 1,77 | 1,38 / 1,44 / 1,44 |
| joint32 | 1,34 / 1,34 / 1,34 | 2,67 / 2,67 / 2,67 | 2,68 / 2,68 / 2,68 | 4,00 / 4,01 / 4,01 | 2,66 / 2,67 / 2,67 | 1,34 / 1,34 / 1,34 |
| joint64 | 1,34 / 1,34 / 1,34 | 2,67 / 2,67 / 2,67 | 2,67 / 2,67 / 2,67 | 2,67 / 2,68 / 2,68 | 2,66 / 2,66 / 2,66 | 1,34 / 1,34 / 1,34 |
| joint128 | 1,33 / 1,33 / 1,33 | 2,65 / 2,65 / 2,65 | 2,67 / 2,67 / 2,67 | 2,67 / 2,67 / 2,67 | 2,64 / 2,64 / 2,64 | 1,34 / 1,35 / 1,35 |

### 4.2 P0 contre la fenêtre conjointe W = 64 : secondes, queue 15/16 → fin, ressources du récepteur (banc)

« queue 15/16 → fin » : temps entre 93,75 % des chunks vérifiés et le fichier complet (la phase où l'essai 2 a attendu 100 s).

#### C = 16, K = 1025 : minimum C·K = 104 s

| scénario | politique | médiane s | p95 s | pire s | queue 15/16→fin méd. / p95 s | blocs ouverts max | temp. max Mio | relectures segments méd. | relectures index fragments méd. |
|---|---|---|---|---|---|---|---|---|---|
| i1 | p0 | 232 | 232 | 232 | 58 / 58 | 4 | 1,4 | 1 | 16 |
| i1 | joint64 | 122 | 123 | 123 | 0 / 2 | 16 | 4,5 | 0 | 16 |
| i5 | p0 | 347 | 349 | 350 | 30 / 32 | 15 | 5,4 | 4 | 16 |
| i5 | joint64 | 192 | 196 | 199 | 1 / 6 | 16 | 5,7 | 2 | 16 |
| i10 | p0 | 357 | 358 | 358 | 30 / 32 | 15 | 6,4 | 7 | 16 |
| i10 | joint64 | 252 | 254 | 255 | 1 / 4 | 16 | 6,9 | 4 | 16 |
| trace | p0 | 427 | 482 | 564 | 26 / 66 | 15 | 7,8 | 6 | 16 |
| trace | joint64 | 264 | 275 | 276 | 1 / 5 | 16 | 7,5 | 3 | 16 |
| blind | p0 | 329 | 360 | 360 | 34 / 122 | 11 | 4,0 | 3 | 16 |
| blind | joint64 | 166 | 179 | 182 | 1 / 3 | 16 | 4,5 | 0 | 16 |
| late | p0 | 239 | 240 | 240 | 24 / 37 | 8 | 4,5 | 2 | 16 |
| late | joint64 | 141 | 169 | 177 | 0 / 2 | 16 | 4,5 | 1 | 16 |
| bonly | p0 | 964 | 965 | 965 | 61 / 62 | 1 | 0,3 | 1 | 16 |
| bonly | joint64 | 855 | 861 | 864 | 2 / 12 | 16 | 4,5 | 1 | 16 |

#### C = 128, K = 1025 : minimum C·K = 833 s

| scénario | politique | médiane s | p95 s | pire s | queue 15/16→fin méd. / p95 s | blocs ouverts max | temp. max Mio | relectures segments méd. | relectures index fragments méd. |
|---|---|---|---|---|---|---|---|---|---|
| i1 | p0 | 1934 | 1934 | 1934 | 483 / 484 | 4 | 1,1 | 9 | 128 |
| i1 | joint64 | 1050 | 1053 | 1054 | 4 / 7 | 64 | 17,9 | 5 | 128 |
| i5 | p0 | 2900 | 2901 | 2902 | 243 / 245 | 113 | 36,5 | 40 | 183 |
| i5 | joint64 | 1890 | 1898 | 1902 | 20 / 26 | 128 | 42,1 | 20 | 256 |
| i10 | p0 | 2910 | 2910 | 2910 | 243 / 244 | 113 | 37,0 | 69 | 183 |
| i10 | joint64 | 2134 | 2147 | 2149 | 18 / 28 | 128 | 46,0 | 31 | 256 |
| trace | p0 | 3879 | 4561 | 4651 | 366 / 1117 | 105 | 49,4 | 64 | 185 |
| trace | joint64 | 2188 | 2212 | 2219 | 11 / 24 | 128 | 46,2 | 21 | 256 |
| blind | p0 | 2883 | 2912 | 2912 | 720 / 969 | 47 | 25,1 | 23 | 128 |
| blind | joint64 | 1755 | 1781 | 1784 | 7 / 24 | 128 | 35,2 | 5 | 256 |
| late | p0 | 1940 | 1941 | 1941 | 236 / 243 | 8 | 8,5 | 13 | 128 |
| late | joint64 | 1156 | 1269 | 1269 | 5 / 15 | 128 | 35,0 | 6 | 192 |
| bonly | p0 | 7771 | 7772 | 7772 | 486 / 487 | 1 | 0,3 | 10 | 128 |
| bonly | joint64 | 7350 | 7365 | 7373 | 35 / 54 | 128 | 36,0 | 7 | 768 |

#### C = 400, K = 1026 : minimum C·K = 2606 s

| scénario | politique | médiane s | p95 s | pire s | queue 15/16→fin méd. / p95 s | blocs ouverts max | temp. max Mio | relectures segments méd. | relectures index fragments méd. |
|---|---|---|---|---|---|---|---|---|---|
| i1 | p0 | 6071 | 6071 | 6071 | 1517 / 1518 | 4 | 1,1 | 31 | 400 |
| i1 | joint64 | 3472 | 3473 | 3473 | 195 / 197 | 64 | 17,9 | 15 | 400 |
| i5 | p0 | 9106 | 9108 | 9108 | 760 / 761 | 351 | 109,4 | 153 | 711 |
| i5 | joint64 | 6890 | 6898 | 6898 | 412 / 419 | 400 | 125,4 | 88 | 800 |
| i10 | p0 | 9116 | 9117 | 9117 | 760 / 761 | 351 | 106,2 | 243 | 711 |
| i10 | joint64 | 6950 | 6954 | 6954 | 230 / 237 | 400 | 125,2 | 123 | 800 |
| trace | p0 | 14969 | 15198 | 15198 | 3186 / 3272 | 314 | 149,8 | 218 | 789 |
| trace | joint64 | 6960 | 10362 | 10362 | 180 / 3613 | 400 | 123,5 | 84 | 800 |
| blind | p0 | 12044 | 12150 | 12150 | 3578 / 3760 | 118 | 82,1 | 73 | 452 |
| blind | joint64 | 6874 | 6912 | 6912 | 538 / 608 | 400 | 108,6 | 41 | 800 |
| late | p0 | 6078 | 6079 | 6079 | 750 / 1506 | 8 | 8,3 | 34 | 400 |
| late | joint64 | 3509 | 3572 | 3572 | 9 / 189 | 128 | 35,3 | 13 | 464 |

#### C = 4096, K = 1026 : minimum C·K = 26683 s

| scénario | politique | médiane s | p95 s | pire s | queue 15/16→fin méd. / p95 s | blocs ouverts max | temp. max Mio | relectures segments méd. | relectures index fragments méd. |
|---|---|---|---|---|---|---|---|---|---|
| i1 | p0 | 62272 | 62272 | 62272 | 15567 / 15568 | 4 | 1,1 | 321 | 4096 |
| i1 | joint64 | 35664 | 35668 | 35668 | 2236 / 2240 | 64 | 17,9 | 136 | 4096 |
| i5 | p0 | 93407 | 93410 | 93410 | 7784 / 7786 | 3585 | 1098,4 | 1848 | 8070 |
| i5 | joint64 | 71115 | 71125 | 71125 | 2236 / 2249 | 4096 | 1257,4 | 1114 | 8192 |
| i10 | p0 | 93417 | 93418 | 93418 | 7785 / 7786 | 3585 | 1045,8 | 2809 | 8070 |
| i10 | joint64 | 71359 | 71367 | 71367 | 2226 / 2240 | 4096 | 1201,6 | 1424 | 8192 |
| trace | p0 | 154998 | 155559 | 155559 | 39821 / 40690 | 3185 | 1517,6 | 2957 | 9035 |
| trace | joint64 | 71386 | 71413 | 71413 | 2217 / 2254 | 4096 | 1172,0 | 993 | 8192 |
| blind | p0 | 248941 | 412243 | 412243 | 97119 / 172052 | 1111 | 800,1 | 1577 | 6462 |
| blind | joint64 | 70978 | 70988 | 70988 | 2222 / 2250 | 4096 | 1103,6 | 648 | 8192 |
| late | p0 | 62279 | 62280 | 62280 | 7780 / 7785 | 8 | 8,7 | 321 | 4096 |
| late | joint64 | 35647 | 35881 | 35881 | 2216 / 2232 | 128 | 32,0 | 114 | 4096 |

### 4.3 Ressources des alternatives (banc, récepteur aux LRU par défaut de vq-rx)

| C | scénario | politique | blocs ouverts max | temp. max Mio | relectures segments méd. | relectures index fragments méd. | encodeurs TX reconstruits/s méd. |
|---|---|---|---|---|---|---|---|
| 128 | i1 | p0 | 4 | 1,1 | 9 | 128 | 0,12 |
| 128 | i1 | win32 | 128 | 31,7 | 8 | 112846 | 0,08 |
| 128 | i1 | full | 128 | 36,2 | 8 | 395676 | 0,04 |
| 128 | i1 | rot32 | 114 | 27,1 | 8 | 85571 | 0,07 |
| 128 | i1 | fullrot | 128 | 35,8 | 8 | 95827 | 0,13 |
| 128 | i1 | joint32 | 32 | 9,0 | 5 | 128 | 0,12 |
| 128 | i1 | joint64 | 64 | 17,9 | 5 | 128 | 0,12 |
| 128 | i1 | joint128 | 128 | 35,8 | 4 | 46383 | 0,13 |
| 128 | i5 | p0 | 113 | 36,5 | 40 | 183 | 0,11 |
| 128 | i5 | win32 | 128 | 41,7 | 15 | 164607 | 0,05 |
| 128 | i5 | full | 128 | 45,6 | 16 | 401198 | 0,04 |
| 128 | i5 | rot32 | 115 | 37,3 | 18 | 143495 | 0,05 |
| 128 | i5 | fullrot | 128 | 45,1 | 16 | 161996 | 0,08 |
| 128 | i5 | joint32 | 128 | 40,7 | 21 | 224 | 0,12 |
| 128 | i5 | joint64 | 128 | 42,1 | 20 | 256 | 0,14 |
| 128 | i5 | joint128 | 128 | 45,0 | 20 | 71428 | 0,08 |
| 400 | i1 | p0 | 4 | 1,1 | 31 | 400 | 0,12 |
| 400 | i1 | win32 | 128 | 32,6 | 23 | 335280 | 0,12 |
| 400 | i1 | full | 400 | 113,0 | 54984 | 1361530 | 0,04 |
| 400 | i1 | rot32 | 128 | 32,2 | 23 | 277986 | 0,14 |
| 400 | i1 | fullrot | 400 | 111,9 | 49648 | 339116 | 0,13 |
| 400 | i1 | joint32 | 32 | 9,0 | 15 | 400 | 0,12 |
| 400 | i1 | joint64 | 64 | 17,9 | 15 | 400 | 0,12 |
| 400 | i1 | joint128 | 128 | 35,8 | 13 | 139300 | 0,12 |
| 400 | i5 | p0 | 351 | 109,4 | 153 | 711 | 0,12 |
| 400 | i5 | win32 | 364 | 111,4 | 82 | 511808 | 0,13 |
| 400 | i5 | full | 400 | 142,4 | 80631 | 1376142 | 0,04 |
| 400 | i5 | rot32 | 394 | 120,0 | 95 | 463203 | 0,13 |
| 400 | i5 | fullrot | 400 | 140,9 | 76937 | 570860 | 0,08 |
| 400 | i5 | joint32 | 400 | 124,0 | 84 | 768 | 0,12 |
| 400 | i5 | joint64 | 400 | 125,4 | 88 | 800 | 0,12 |
| 400 | i5 | joint128 | 400 | 128,3 | 99 | 214525 | 0,12 |
| 4096 | i1 | p0 | 4 | 1,1 | 321 | 4096 | 0,12 |
| 4096 | i1 | win32 | 128 | 33,0 | 232 | 3554838 | 0,13 |
| 4096 | i1 | full | 4096 | 1156,8 | 774758 | 14464935 | 0,04 |
| 4096 | i1 | rot32 | 128 | 32,5 | 236 | 3120231 | 0,13 |
| 4096 | i1 | fullrot | 4096 | 1143,1 | 567794 | 3632797 | 0,13 |
| 4096 | i1 | joint32 | 32 | 9,0 | 148 | 4096 | 0,12 |
| 4096 | i1 | joint64 | 64 | 17,9 | 136 | 4096 | 0,12 |
| 4096 | i1 | joint128 | 128 | 35,8 | 138 | 1485175 | 0,12 |
| 4096 | i5 | p0 | 3585 | 1098,4 | 1848 | 8070 | 0,12 |
| 4096 | i5 | win32 | 3616 | 1103,1 | 963 | 5519870 | 0,13 |
| 4096 | i5 | full | 4096 | 1457,4 | 1101799 | 14614891 | 0,04 |
| 4096 | i5 | rot32 | 4096 | 1244,9 | 1049 | 4734441 | 0,13 |
| 4096 | i5 | fullrot | 4096 | 1438,5 | 905390 | 6110096 | 0,08 |
| 4096 | i5 | joint32 | 4096 | 1255,9 | 1127 | 8160 | 0,12 |
| 4096 | i5 | joint64 | 4096 | 1257,4 | 1114 | 8192 | 0,12 |
| 4096 | i5 | joint128 | 4096 | 1260,1 | 1129 | 2288849 | 0,12 |

### 4.4 Redondance accrue par passage (banc, variante de laboratoire)

Question du relecteur : une redondance plus forte à chaque passage réduit-elle la probabilité
d'un tour supplémentaire sous les pertes réelles ? Variante `JointPolicy::with_pass_repairs`
(laboratoire, absente de `PolicyChoice`, donc ni de l'émetteur ni des commandes) : chaque tour
émet K + R' rangs par bloc au lieu de K + R, R' = ceil(q·R/4) ; les sept unités grossissent
d'autant, un tour dure (K + R')/(K + R) fois plus longtemps (+10 % pour 1,5 R, +20 % pour
2 R, +40 % pour 3 R). Réparation j d'un tour d'époque e : ESI `K + 4e·R + j` (plage des
quatre voies réunies, aucune collision : les tranches d'un tour sont disjointes ; test
`redundant_pass_variant_partitions_extended_ranks`).

Commande (simulation logique, 2664 runs en 107,1 s) :

```text
cargo run --release -p vq-sched --example sched_compare -- \
  --chunks 16,128,400,4096 --seeds 40,20,10,4 \
  --trace research/reports/data/m3_essai2_trace_apres_reprise.jsonl \
  --policies p0,joint64,joint64q5,joint64q6,joint64q8,joint64q12 \
  --scenarios i1,i5,i10,trace,blind,late --out m4_redund.jsonl
```

Cellules : rapport au minimum C·K médian / p95 (queue 15/16 → fin au p95). Les lignes `p0` et
`joint64` reproduisent exactement celles du § 4.1 et du § 4.2.


#### C = 16

| politique | réparations par tour | i1 | i5 | i10 | trace | blind | late |
|---|---|---|---|---|---|---|---|
| p0 | - | 2,23 / 2,23 (58 s) | 3,34 / 3,35 (32 s) | 3,43 / 3,44 (32 s) | 4,10 / 4,63 (66 s) | 3,16 / 3,46 (122 s) | 2,29 / 2,30 (37 s) |
| joint64 | R (défaut) | 1,18 / 1,18 (2 s) | 1,84 / 1,89 (6 s) | 2,42 / 2,44 (4 s) | 2,53 / 2,64 (5 s) | 1,59 / 1,72 (3 s) | 1,36 / 1,62 (2 s) |
| joint64q5 | 1,25 R | 1,18 / 1,18 (2 s) | 1,80 / 1,84 (5 s) | 2,44 / 2,46 (4 s) | 2,54 / 2,67 (8 s) | 1,56 / 1,60 (4 s) | 1,37 / 1,64 (3 s) |
| joint64q6 | 1,5 R | 1,18 / 1,18 (2 s) | 1,77 / 1,81 (6 s) | 2,45 / 2,48 (5 s) | 2,49 / 2,65 (3 s) | 1,46 / 1,48 (2 s) | 1,33 / 1,71 (2 s) |
| joint64q8 | 2 R | 1,18 / 1,18 (2 s) | 1,70 / 1,73 (6 s) | 2,47 / 2,53 (6 s) | 2,45 / 2,62 (6 s) | 1,46 / 1,47 (2 s) | 1,25 / 1,53 (2 s) |
| joint64q12 | 3 R | 1,18 / 1,18 (2 s) | 1,66 / 1,68 (4 s) | 2,53 / 2,58 (8 s) | 2,37 / 2,50 (6 s) | 1,46 / 1,47 (2 s) | 1,25 / 1,43 (2 s) |

#### C = 128

| politique | réparations par tour | i1 | i5 | i10 | trace | blind | late |
|---|---|---|---|---|---|---|---|
| p0 | - | 2,32 / 2,32 (484 s) | 3,48 / 3,48 (245 s) | 3,49 / 3,49 (244 s) | 4,66 / 5,48 (1117 s) | 3,46 / 3,50 (969 s) | 2,33 / 2,33 (243 s) |
| joint64 | R (défaut) | 1,26 / 1,26 (7 s) | 2,27 / 2,28 (26 s) | 2,56 / 2,58 (28 s) | 2,63 / 2,65 (24 s) | 2,11 / 2,14 (24 s) | 1,39 / 1,52 (15 s) |
| joint64q5 | 1,25 R | 1,29 / 1,30 (6 s) | 2,32 / 2,33 (27 s) | 2,64 / 2,65 (35 s) | 2,66 / 2,71 (27 s) | 1,44 / 2,18 (21 s) | 1,37 / 1,50 (24 s) |
| joint64q6 | 1,5 R | 1,33 / 1,33 (9 s) | 2,37 / 2,38 (28 s) | 2,71 / 2,73 (42 s) | 2,70 / 2,77 (44 s) | 1,44 / 1,48 (40 s) | 1,41 / 1,60 (18 s) |
| joint64q8 | 2 R | 1,39 / 1,40 (7 s) | 2,46 / 2,47 (31 s) | 2,85 / 2,87 (38 s) | 2,86 / 2,92 (33 s) | 1,50 / 1,53 (7 s) | 1,47 / 1,60 (11 s) |
| joint64q12 | 3 R | 1,53 / 1,53 (8 s) | 1,77 / 1,78 (22 s) | 3,15 / 3,17 (44 s) | 3,05 / 3,07 (25 s) | 1,63 / 1,67 (9 s) | 1,56 / 1,66 (20 s) |

#### C = 400

| politique | réparations par tour | i1 | i5 | i10 | trace | blind | late |
|---|---|---|---|---|---|---|---|
| p0 | - | 2,33 / 2,33 (1518 s) | 3,49 / 3,50 (761 s) | 3,50 / 3,50 (761 s) | 5,75 / 5,83 (3272 s) | 4,62 / 4,66 (3760 s) | 2,33 / 2,33 (1506 s) |
| joint64 | R (défaut) | 1,33 / 1,33 (197 s) | 2,64 / 2,65 (419 s) | 2,67 / 2,67 (237 s) | 2,67 / 3,98 (3613 s) | 2,64 / 2,65 (608 s) | 1,35 / 1,37 (189 s) |
| joint64q5 | 1,25 R | 1,40 / 1,40 (223 s) | 2,77 / 2,77 (479 s) | 2,79 / 2,80 (278 s) | 2,79 / 4,17 (3826 s) | 2,76 / 2,77 (2310 s) | 1,39 / 1,46 (220 s) |
| joint64q6 | 1,5 R | 1,46 / 1,46 (251 s) | 2,89 / 2,89 (535 s) | 2,92 / 2,92 (323 s) | 2,93 / 4,37 (4138 s) | 2,18 / 2,65 (3243 s) | 1,46 / 1,49 (249 s) |
| joint64q8 | 2 R | 1,58 / 1,58 (308 s) | 3,14 / 3,14 (672 s) | 3,17 / 3,18 (416 s) | 3,18 / 3,20 (486 s) | 1,59 / 1,60 (242 s) | 1,55 / 1,59 (28 s) |
| joint64q12 | 3 R | 1,84 / 1,84 (418 s) | 1,86 / 1,86 (272 s) | 3,69 / 3,69 (595 s) | 3,68 / 3,71 (705 s) | 1,85 / 1,85 (357 s) | 1,77 / 1,83 (415 s) |

#### C = 4096

| politique | réparations par tour | i1 | i5 | i10 | trace | blind | late |
|---|---|---|---|---|---|---|---|
| p0 | - | 2,33 / 2,33 (15568 s) | 3,50 / 3,50 (7786 s) | 3,50 / 3,50 (7786 s) | 5,81 / 5,83 (40690 s) | 9,33 / 15,45 (172052 s) | 2,33 / 2,33 (7785 s) |
| joint64 | R (défaut) | 1,34 / 1,34 (2240 s) | 2,67 / 2,67 (2249 s) | 2,67 / 2,67 (2240 s) | 2,67 / 2,68 (2254 s) | 2,66 / 2,66 (2250 s) | 1,34 / 1,34 (2232 s) |
| joint64q5 | 1,25 R | 1,40 / 1,40 (2345 s) | 2,79 / 2,79 (2355 s) | 2,80 / 2,80 (2352 s) | 2,81 / 2,81 (2436 s) | 2,77 / 2,79 (7590 s) | 1,41 / 1,41 (2289 s) |
| joint64q6 | 1,5 R | 1,47 / 1,47 (2456 s) | 2,92 / 2,92 (2468 s) | 2,93 / 2,93 (2472 s) | 2,94 / 2,94 (2543 s) | 2,83 / 2,92 (40497 s) | 1,47 / 1,47 (2440 s) |
| joint64q8 | 2 R | 1,59 / 1,59 (2672 s) | 3,18 / 3,18 (4694 s) | 3,19 / 3,19 (2678 s) | 3,19 / 3,19 (2732 s) | 1,60 / 1,60 (2689 s) | 1,60 / 1,60 (2630 s) |
| joint64q12 | 3 R | 1,86 / 1,86 (3122 s) | 1,87 / 1,87 (3124 s) | 3,72 / 3,72 (3125 s) | 3,72 / 3,72 (3120 s) | 1,86 / 1,86 (3150 s) | 1,86 / 1,86 (3116 s) |

Lecture :

- **Aucune valeur de R' ne domine.** Pertes faibles (`i1`, `late`) : toute redondance
  supplémentaire coûte son allongement du tour (C = 4096 : 1,34 → 1,59 pour 2 R, 1,86 pour
  3 R). Pertes moyennes `i5` : 3 R gagne (2,67 → 1,87) car un passage suffit de nouveau, mais
  1,25–2 R perdent (2,79–3,18). Pertes `i10` et trace bouclée : toute redondance perd en
  médiane pour C ≥ 128 (C = 4096, trace : 2,67 → 2,81–3,72) ; pour C = 16 (4 Mio), la trace
  gagne un peu (2,53 → 2,45 pour 2 R, 2,37 pour 3 R).
- **Queue sur la trace à C = 400** : 2 R supprime la bimodalité (3,18 / 3,20, queue p95 486 s
  contre 3613 s), au prix d'une médiane plus lente (3,18 contre 2,67). Le gain sur le p95 ne
  se retrouve pas à C = 4096 (3,19 contre 2,68).
- **Absences périodiques** (`blind`, 30 s toutes les 3 min) : 2 R donne 1,59–1,60 contre 2,64–2,66
  à C ≥ 400 ; mais 1,25 R et 1,5 R font apparaître des queues de 2310 à 40 497 s (p95) : la
  durée du tour entre en résonance avec la période d'absence et les mêmes blocs retombent dans
  l'absence à chaque tour. Une absence réelle n'est pas périodique, mais le risque existe pour
  tout ordonnancement par fenêtres.
- L'émetteur étant aveugle (aucun retour), il ne peut pas choisir R' selon les pertes du
  moment. **Décision : R' = R reste le défaut** ; la variante reste un outil de banc. Une
  redondance adaptée au téléphone tenu à la main demande d'abord une mesure physique des pertes
  PAR PAQUET ÉMIS (la trace ne donne que l'échec par capture) : NOT RUN.

### 4.5 Synchronisation des voies et tenues d'écran (mesure logique de l'émetteur)

La fenêtre conjointe suppose des cadences exactement 1:2:2:2 (les quatre voies quittent une
fenêtre ensemble). `Cadence::for_refresh` arrondit séparément les tenues de B et des détails :
à 165 Hz 17 / 8, à 90 Hz 9 / 5, à 50 Hz 5 / 3 (rapport ≠ 2). Les voies dérivent alors d'une
fenêtre à l'autre. Test `lanes_stay_together_only_with_exact_1_2_holds` (C = 300, W = 8,
200 000 présentations) : écart entre voies < 2W blocs pour 12/6, 16/8, 10/5, 6/3 ; > 4W pour
17/8, 9/5, 5/3. Mesure (`cargo run --release -p vq-sched --example tx_bench -- DIR 32`,
étape 7, 10 min de diffusion simulée par `Broadcaster`, fichier aléatoire de 32 Mio, C = 128) :

| Écran | Tenues B / détails | p0 : encodeurs construits | joint:64 : encodeurs construits |
|---|---|---|---|
| 120 Hz | 12 / 6 | 70 | 128 |
| 165 Hz | 17 / 8 (arrondi séparé) | 73 | **2278** |
| 165 Hz | 16 / 8 (rapport 2) | 74 | 128 |
| 90 Hz | 9 / 5 (arrondi séparé) | 64 | **2523** |
| 90 Hz | 10 / 5 (rapport 2) | 63 | 64 |
| 50 Hz | 5 / 3 (arrondi séparé) | 61 | **2391** |
| 50 Hz | 6 / 3 (rapport 2) | 60 | 64 |

Correction : hors P0, l'émetteur impose la tenue de B = 2 × celle des détails
(`Cadence::for_schedule`, appliqué au démarrage de toute diffusion et dans l'affichage des
cadences ; test `non_p0_schedules_lock_the_1_2_ratio`). Le carrousel P0 garde ses tenues.
Effet côté récepteur des voies désynchronisées : non mesuré. Les écrans à 60, 120, 144 et
240 Hz sont déjà au rapport 2 (inchangés).

Même outil, étapes 4 à 6 (sur cette machine, chargée par d'autres travaux ; étape 4 appelée
désormais au rapport des cadences B, H, V, D, H, V, D) :

| Ordonnancement | cache d'encodeurs | régime 4 voies (2 M appels) | appels avec changement de bloc | `Broadcaster::step` p99 | pipeline 120 Hz, 10 s : présentations sans image prête |
|---|---|---|---|---|---|
| p0 | 8 | 2,63 M paquets/s | 186 (p50 1720 µs) | 304 µs | 0 sur 1200 |
| joint:64 | 68 | 1,99 M paquets/s | 192 (p50 1550 µs) | 388 µs | 0 sur 1200 |

Avant correction, `tx_bench` ouvrait toutes ses sessions avec `TxConfig::default()` (devenu
`joint:64`) et paniquait à l'étape 3 (« mesure à chaud sans changement de bloc », 64 encodeurs
construits au lieu de 1). L'étape 3 est désormais faite en carrousel P0. Présentation réelle à
l'écran : NOT RUN (aucune fenêtre ouverte).


## 5. Lecture

- **Doublons entre voies.** Avec l'ordre des rangs du P0, des voies qui couvrent les mêmes blocs
  en même temps émettent les mêmes sources : entrelacement par fenêtres (`win32`, `full`) à 3,73
  sans perte pour C ≤ W. La rotation des rangs (`rot32`, `fullrot`, `joint*`) supprime ce
  doublon : 1,17–1,18 pour C = 16 à 1 %.
- **Queue 15/16 → fin** (la situation de l'essai 2, attente après 93,75 %) : elle n'est
  **réduite que si un seul passage suffit** à chaque bloc de la dernière fenêtre. Pertes
  faibles : P0 58 s (C = 16, 1 %), 15 567 s (C = 4096) ; fenêtre conjointe 0 s et 2236 s
  (médianes). Sur la trace de l'essai 2, C = 16 (4 Mio, le fichier de l'essai) : P0 26 s
  médiane / 66 s p95, fenêtre conjointe 1 s / 5 s. **Mais** si un bloc rate plus de R symboles
  pendant son passage, la fin attend le tour suivant entier, ≈ C × 8,72 s à cadence normale
  (≈ 58 min pour 100 Mio, ≈ 9,9 h pour 1 Gio). Sur la trace à C = 400 (10 graines), la queue
  vaut 180 s en médiane mais **3613 s au p95, PIRE que P0 (3272 s)** ; la durée totale de la
  fenêtre conjointe est bimodale (2,67 en médiane, 3,98 au p95 = pire cas : un troisième
  tour), tout en restant inférieure à celle de P0 (5,74 / 5,83). Commande (simulation) :
  `sched_compare --chunks 400 --seeds 10 --trace research/reports/data/m3_essai2_trace_apres_reprise.jsonl --policies p0,joint32,joint64,joint128 --scenarios trace`
  → p0 3186 / 3272 s, joint64 180 / 3613 s, joint128 234 / 3663 s (queue médiane / p95).
- **Ressources du récepteur : bornées seulement si un passage suffit.** Environ W = 64 blocs
  ouverts quand chaque bloc aboutit pendant le passage de sa fenêtre (pertes faibles, aucune
  absence). Sinon O(C) blocs ouverts et un disque temporaire de l'ordre de S, PLUS que P0 :
  voie B seule (C = 128 : 1 bloc / 0,3 Mio pour P0 contre 128 / 36,0 Mio), absences
  (C = 4096, aveugle 30 s toutes les 3 min : 1111 blocs / 800,1 Mio pour P0 contre 4096 /
  1103,6 Mio ; relecture à une graine : 1103 / 687,2 Mio contre 4096 / 1103,6 Mio), trace
  (C = 400 : 314 contre 400 blocs). Le budget disque de vq-rx (taille + 1,5·S + 64 Mio) étant
  réservé dès l'acceptation du manifeste, cela ne crée pas de refus nouveau ; l'usure flash
  (≈ 14,5 fois plus d'écritures de fragments à 32 Mio, 1 %, § 3) n'est pas mesurée (NOT RUN).
- **Fenêtre conjointe W = 64 contre P0** : 1,18–1,34 au lieu de 2,23–2,33 à 1 % ; 2,27–2,67 au
  lieu de 3,48–3,50 à 5 % (C ≥ 128) ; aveugle 30 s / 3 min : 2,66 au lieu de 9,33 (médiane,
  15,45 au pire) pour C = 4096 ; arrivée tardive : 1,34 au lieu de 2,33.
- **Plancher sous fortes pertes.** À 5–10 % de pertes par paquet (34–57 % de symboles perdus en
  un passage), un passage de K+R symboles par bloc ne suffit plus : tout ordonnancement borné
  attend le tour suivant de la fenêtre (rapport ≈ 2,65 pour C ≥ 400). Seul l'entrelacement total
  (`fullrot`, non borné) descend à 1,97–2,6, au prix de C blocs ouverts (49 648 relectures de
  segments pour C = 400, 1,1 Gio de temporaires pour C = 4096).
- **Voie B seule** (`bonly`) : 8,21–8,84 avec la fenêtre conjointe contre 9,26–9,33 avec P0
  (minimum théorique de B seule : 7 × 1,067 = 7,47 en rapport au minimum quatre voies). Elle
  garde jusqu'à tous les blocs ouverts (128 pour C = 128, 36 Mio de temporaires, sous le plafond
  1,5·S + 64 Mio) puisque B ne couvre qu'une unité de rangs par tour : chaque bloc reste ouvert
  pendant 7 tours. Garder P0 quand l'émetteur ne diffuse que B a été envisagé : la fenêtre
  conjointe y reste plus rapide (C = 128 : 7350 s contre 7771 s ; queue 35 s contre 486 s)
  mais au prix de C blocs ouverts au lieu de 1. Non tranché dans ce lot (aucune mesure flash) :
  l'interface laisse le choix du carrousel P0 strict.
- **R1-S** est plus lent que P0 dans tous les cas simulés (permutation différente à chaque tour :
  revisites irrégulières).

## 6. Choix et implémentation

Défaut de l'émetteur : `JointPolicy`, W = 64 (ADR 0010). Fichiers modifiés ou ajoutés :

- `crates/sched/src/policy.rs` : `JointPolicy`, `joint_slice`, `StaggeredPolicy` (ablation,
  `with_rank_rotation`), `Geometry::staggered_offset` / `staggered_rank_phase`,
  `SchedulePolicy::encoder_working_set`, `DEFAULT_JOINT_WINDOW` = 64, `DEFAULT_STAGGERED_WINDOW`,
  codes d'état 3, 4, 5 (format `VQSCHED1` inchangé), validation de l'époque à la restauration ;
- `crates/sched/src/session.rs` : `PolicyChoice::{Staggered, Joint}`, `default()` = `joint:64`,
  `name()` / `parse()`, `MAX_JOINT_WINDOW` = 64 (124 avant relecture, voir § 6.1),
  `TxSession::set_policy` / `policy_choice` ;
- `crates/sched/src/packet_sim.rs` (banc), `crates/sched/examples/sched_compare.rs` (campagne) ;
- tests : `crates/sched/tests/joint.rs` (13 tests après relecture : ordre recalculé indépendamment, partition
  des rangs à chaque tour, couverture par voie seule et fraîcheur des réparations,
  synchronisation des voies, bouclage d'ESI, reprise et états corrompus, rotation des rangs,
  noms, `set_policy` et borne W ≤ 64, bornes du récepteur dans le banc, synchronisation selon
  les tenues, variante de laboratoire à redondance accrue) ; `end_to_end.rs` (matrice B / BHVD ×
  0, 10, 30 % exécutée pour P0 ET pour le défaut, voie D seule, politiques expérimentales) ;
  `broadcast.rs` (reprise exacte pour `staggered:2`, `joint:2`, `joint:64`, test des tenues
  explicitement en P0) ; 4 tests unitaires du banc ;
- `apps/cli/src/{cli,common,logical,sim,export}.rs` : `--schedule` (défaut `p0` pour
  reproduire les rapports antérieurs), rapport `schedule`, `reference_p0`, `p0_rate_seconds`,
  `min_seconds_ck`, `rx_resources` ;
- `apps/desktop/src/{main,gui,app,cadence,broadcast}.rs` : `--schedule` (défaut `joint:64`) pour
  `send` et `selftest`, choix « Ordonnancement » dans l'interface (appliqué au démarrage par
  `set_policy`, l'état de reprise de l'ancienne politique est abandonné), affichage du temps
  théorique minimal (C·K symboles au débit des voies choisies) et de la durée d'un tour de
  fenêtre conjointe, ordonnancement dans le bilan et le rapport JSON. Aucune fenêtre de
  diffusion ouverte pendant ce lot.

### 6.1 Corrections après relecture

| Défaut signalé | Vérification | Correction |
|---|---|---|
| L'infobulle promettait que « la fin du fichier n'attend plus le retour d'un bloc manqué » ; § 5 ne citait que C = 16 et des médianes | Confirmé : trace, C = 400, queue p95 3613 s (joint64) contre 3272 s (P0), commande du § 5 | Infobulle `JOINT_HOVER` (« réduit l'attente finale quand un seul passage suffit ; sinon la fin attend le tour suivant, ≈ C × 8,7 s ») et ligne « Un tour de fenêtre conjointe » complétée (test `joint_hover_states_the_next_round_wait`) ; § 5 et ADR citent le p95 ; redondance accrue évaluée au § 4.4 (pas de changement du défaut) |
| « Ressources bornées indépendamment de C » | Confirmé : relecture `--chunks 4096 --seeds 1 --policies p0,joint64 --scenarios i1,blind` → blind : p0 1103 blocs / 687,2 Mio, joint64 4096 / 1103,6 Mio ; `vorqalux logical` 32 Mio 1 % : 4026 contre 58 458 fragments écrits | Doc de `JointPolicy` et `DEFAULT_JOINT_WINDOW`, ADR et § 5 reformulés (≈ W blocs seulement si un passage suffit ; sinon O(C) et ≈ S de temporaires, plus que P0 en voie B seule et avec absences) ; usure flash NOT RUN ; P0 en voie B seule envisagé, non tranché (§ 5) |
| `tx_bench` paniquait avec le nouveau défaut | Confirmé (assertion de l'étape 3) | Étape 3 en P0 ; étapes 4 à 6 répétées pour p0 et joint:64 ; étape 7 ajoutée (§ 4.5) |
| Minimum théorique codé en dur (4 voies à 157,5 symboles/s) dans `send` / `selftest` | Confirmé | `CadenceMode::nominal_min_seconds` (voies et cadence demandées) ; test `minimum_line_follows_lanes_and_cadence` (B seule : 12 min 09 s au lieu de 1 min 44 s pour 4 Mio) |
| Docs périmées (`StaggeredPolicy` « par défaut », « Deux différences », doc de `parse_probability` déplacée) | Confirmé | `lib.rs`, `policy.rs`, `apps/cli/src/common.rs` corrigés |
| « reprend le carrousel » affiché après un changement d'ordonnancement | Confirmé | `resume_label` : « reprend » seulement si l'ordonnancement choisi est celui de la session, sinon « changement d'ordonnancement : la diffusion repart du début » (test `resume_label_reflects_schedule_change`) |
| Débit de la trace « ≈ 145 symboles uniques/s » sur 80 s | Confirmé : 143/s sur 20 s, 59/s sur 80 s | § 2 corrigé avec la cause |
| Colonne « Réel » pour des runs `vorqalux logical` | Confirmé | « pipeline complet RaptorQ + vq-rx (simulation logique) » |
| `MAX_JOINT_WINDOW` = 124 au-delà de l'index des fragments de vq-rx (64) | Confirmé (tableau 4.3 : 139 300 relectures pour W = 128 contre 400) | `MAX_JOINT_WINDOW` = 64, message citant vq-rx 0.1.0 ; le banc garde l'accès direct à `JointPolicy` pour W > 64 (test `session_set_policy_switches_order_without_repreparing`) |
| (trouvé pendant la correction de `tx_bench`) tenues non au rapport 2 à 165, 90, 50 Hz | Mesuré, § 4.5 | `Cadence::for_schedule` : hors P0, tenue B = 2 × tenue des détails |

Vérifications exécutées (`source tools/env.sh`) :

```text
cargo fmt -p vq-sched -p vq-rx -p vorqalux -p vorqalux-tx -- --check            → rc 0
cargo clippy -p vq-sched -p vq-rx -p vorqalux -p vorqalux-tx --all-targets -- -D warnings → aucun avertissement
cargo test -p vq-sched -p vq-rx -p vorqalux -p vorqalux-tx                       → voir § 8
```

## 7. Limites du modèle

- Simulation logique : pas d'optique, pas de corrélation intra-image des pertes (sauf la trace
  par seconde), pas de prolongation d'états par l'émetteur, acquisition du manifeste et décodage
  instantanés ; le décodage RaptorQ est modélisé (K + h), mais le pipeline complet RaptorQ +
  vq-rx (`vorqalux logical`, simulation logique) donne les mêmes
  rapports à 0,01 près pour C = 16, 128 et 400.
- Le scénario `trace` est pessimiste (échec par capture pris comme perte par paquet émis).
- C = 4096 : 4 graines seulement ; le banc ne mesure ni le temps CPU de vq-rx ni l'usure flash
  (la fenêtre conjointe écrit ≈ 14,5 fois plus de fragments à 32 Mio, 1 %, § 3 : effet sur la
  mémoire flash NOT RUN).
- Le scénario `blind` est périodique : certaines durées de tour entrent en résonance avec sa
  période (§ 4.4) ; une absence réelle ne l'est pas.
- Ressources du récepteur : modèle des LRU et des segments de vq-rx dans le banc, compteurs de
  vq-rx sur les runs `vorqalux logical` (simulation logique) ; RSS du récepteur Android seul : NOT RUN.
- Émetteur : 68 encodeurs en cache (+ ≈ 50 Mo de RSS mesurés dans le processus `vorqalux`
  combiné) ; présentation réelle à 120 Hz avec ce cache : NOT RUN (aucune fenêtre ouverte).
- Essai physique (téléphone) avec la fenêtre conjointe : NOT RUN.

## 8. Résultats des vérifications

- `cargo fmt … -- --check` : code de retour 0. `cargo clippy … --all-targets -- -D warnings` :
  aucun avertissement (vq-sched, vq-rx, vorqalux, vorqalux-tx).
- `cargo test -p vq-sched -p vq-rx -p vorqalux -p vorqalux-tx` : tous les binaires de test
  « ok » ; tests ignorés inchangés (matériel « hardware », volume T09, rafales lourdes). Le test
  matériel de `vorqalux-tx` n'a pas été exécuté (fenêtre plein écran) : NOT RUN. Après les
  corrections de relecture : 31 binaires « ok », 191 tests passés, 0 échec, 9 ignorés.
- Oracles du kit : `python reference_vectors.py --check`, `python research_vectors.py --check`,
  `python v3_vectors.py --check` → PASS ×3 ; `sha256sum -c SHA256SUMS.txt` → OK.
- `vq-rx` n'a pas été modifié : la fenêtre conjointe W = 64 reste sous ses LRU par défaut
  tant qu'un passage suffit à chaque bloc (sinon voir § 5, ressources).
