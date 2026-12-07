# T08 - réception asynchrone, transport logique

**Résultats de SIMULATION LOGIQUE** (`vorqalux logical`) : paquets V1 du carrousel P0 → modèle de pertes de paquets → récepteur persistant `vq-rx` complet (assemblage, magasin sur disque, RaptorQ, Merkle, SHA-256 final). Aucun canal optique, aucun matériel.

Commande exacte :

```
cargo test -p vorqalux --release --test t08_async -- --ignored --nocapture
```

Équivalent CLI d'un run : `vorqalux logical t08.bin --store DIR --loss 0.3 --lanes b --start-offset N --seed S --max-slots 3500720 --workers 0 --json` (rafales : `--loss 0.2 --burst 160` ; B+H+V+D : `--lanes bhvd --p0-rates`).

## Paramètres

- fichier pseudo-aléatoire de 2096152 octets (SplitMix64, graine 0x70080008) : C = 8, K = 1025, R = 257
- cycle complet d'une voie : 87518 slots (C·(K+R)·8 fragments + 1 slot manifeste sur 16)
- 20 offsets de départ répartis sur un cycle (`i·cycle/20 + 7i + 3` slots émis avant l'arrivée du récepteur)
- budget : 3500720 slots par voie (40 cycles) ; au-delà, le run est compté en échec (censuré)
- graines de pertes appariées : la même graine pour B seule et B+H+V+D
- un paquet sur 32 traverse le mot de code complet RS(96,60) + CRC
- cadences relatives P0 (option `--p0-rates` pour B+H+V+D) : à chaque tour, B émet 1 paquet et H, V, D en émettent 2 chacune (tenues 6/3 à 60 Hz) ; un tour est donc un slot de B, soit 1/180 s au rythme nominal P0 60 Hz (18 tuiles × 10 états/s) : conversion indicative, sans perte de capture ni latence de décodage

## Résultats

| Voies | Pertes | Réussite (budget 40 cycles) | Médiane (slots de B) | p95 (slots de B) | Médiane (cycles) | p95 (cycles) | Médiane ≈ s | p95 ≈ s | Fragments évincés (médiane) |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| B | indépendantes 10 % | 20/20 | 254176 | 259936 | 2.90 | 2.97 | 1412 | 1444 | 84181 |
| B | indépendantes 30 % | 20/20 | 1877408 | 1914368 | 21.45 | 21.87 | 10430 | 10635 | 1058085 |
| B | rafales 20 % (moy. 160 paquets) | 20/20 | 156208 | 166320 | 1.78 | 1.90 | 868 | 924 | 427 |
| B+H+V+D | indépendantes 10 % | 20/20 | 39472 | 41744 | 0.45 | 0.48 | 219 | 232 | 65646 |
| B+H+V+D | indépendantes 30 % | 20/20 | 193712 | 206144 | 2.21 | 2.36 | 1076 | 1145 | 607591 |
| B+H+V+D | rafales 20 % (moy. 160 paquets) | 20/20 | 25424 | 28720 | 0.29 | 0.33 | 141 | 160 | 1617 |

Quantiles : rang le plus proche sur les 20 runs, échecs comptés à +∞ (p95 non conditionnel aux succès). Petit échantillon (n = 20) : à lire comme une indication.

## Slots par voie de chaque run (offset croissant)

- B, indépendantes 10 % : 257984, 254560, 255136, 255296, 253184, 257488, 253680, 249648, 257024, 251616, 260320, 253376, 253872, 257392, 252496, 259936, 254176, 250800, 254784, 252256
- B, indépendantes 30 % : 1871232, 1910128, 1907216, 1914368, 1908432, 1914736, 1877408, 1839920, 1858384, 1887552, 1892816, 1870752, 1862944, 1892320, 1875024, 1835920, 1840704, 1869040, 1901536, 1897936
- B, rafales 20 % (moy. 160 paquets) : 143536, 160256, 166304, 154208, 95664, 165344, 160544, 166320, 163424, 150448, 156208, 161696, 145536, 170736, 158864, 145568, 160192, 138256, 132688, 126848
- B+H+V+D, indépendantes 10 % : 41888, 39968, 38080, 39744, 41488, 41680, 38272, 38320, 38944, 40736, 41744, 39472, 37872, 37984, 38672, 40432, 36544, 37328, 40048, 41008
- B+H+V+D, indépendantes 30 % : 186656, 193536, 188752, 190320, 206992, 206144, 201264, 204624, 198752, 202896, 202768, 198720, 193712, 194960, 189152, 189040, 186896, 195632, 191840, 183056
- B+H+V+D, rafales 20 % (moy. 160 paquets) : 27888, 25248, 24288, 21744, 27728, 29328, 25424, 25344, 26992, 28576, 28720, 25584, 22304, 22800, 27632, 28160, 19216, 17760, 20480, 26144

## Lecture et limites

- Une voie P0 fragmente chaque symbole de 256 octets en 8 paquets : un symbole n'est utile que si ses 8 fragments arrivent. Avec des pertes indépendantes p, la probabilité de recevoir un symbole complet en une visite vaut (1−p)^8 : 43 % à 10 %, 5,8 % à 30 %. Les rafales concentrent les pertes sur peu de symboles, d'où un coût moindre à taux moyen comparable.
- Les fragments d'un symbole incomplet ne sont gardés que dans un LRU d'assemblage borné (4096 symboles par défaut dans `vq-rx`) ; avec C = 8, un cycle compte 10256 symboles par voie, donc les fragments partiels sont évincés avant la revisite du bloc (colonne « fragments évincés » : compteur `fragments_evicted` du récepteur). Les sources (ESI < K) sont réémises à chaque visite et les réparations changent d'époque : c'est ce qui permet la fin du transfert.
- B+H+V+D : les 4 voies partent à des offsets floor(lane·C/4) et émettent des réparations distinctes ; le gain observé est en slots de B (donc en temps), avec 7 paquets émis par tour au lieu d'un ; ce n'est pas un débit optique mesuré.
- Durée murale de la campagne sur la machine de développement : 48 s.

