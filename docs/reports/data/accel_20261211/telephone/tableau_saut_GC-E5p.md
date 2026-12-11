## Coût par étage, un fil (stages ; MESURE, ms de calcul par seconde de flux)

| Machine | Classe | Cœurs | Réglage | Total ms/s | Front (6 étages) | dont optique | LDPC | Autres | États sautés | Itérations LDPC | Blocs décodés / affichés | Empreinte |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| PC | pc | - | suivi_n2 | 3760.6 | 26.3 % | 25.5 % | 67.3 % | 6.4 % | 0 | 885955 | 540 / 18234 | baba8ae0edcbed0d |
| PC | pc | - | suivi_n2_saut | 605.7 | 35.1 % | 30.6 % | 58.1 % | 6.8 % | 350 | 139113 | 540 / 3297 | 433e37e49970b856 |
| téléphone | c1 | [6, 5, 4] | suivi_n2 | 3359.9 | 25.2 % | 24.5 % | 68.3 % | 6.6 % | 0 | 885955 | 540 / 18234 | baba8ae0edcbed0d |
| téléphone | c1 | [6, 5, 4] | suivi_n2_saut | 650.2 | 34.5 % | 30.8 % | 58.5 % | 7.1 % | 350 | 139113 | 540 / 3297 | 433e37e49970b856 |
| téléphone | c2 | [8, 7] | suivi_n2 | 3002.8 | 25.1 % | 24.4 % | 68.4 % | 6.6 % | 0 | 885955 | 540 / 18234 | baba8ae0edcbed0d |
| téléphone | c2 | [8, 7] | suivi_n2_saut | 571.4 | 33.8 % | 30.3 % | 59.1 % | 7.2 % | 350 | 139113 | 540 / 3297 | 433e37e49970b856 |
| téléphone | c3 | [9] | suivi_n2 | 1788.2 | 28.0 % | 27.2 % | 64.7 % | 7.3 % | 0 | 885955 | 540 / 18234 | baba8ae0edcbed0d |
| téléphone | c3 | [9] | suivi_n2_saut | 342.5 | 36.4 % | 32.6 % | 56.1 % | 7.4 % | 350 | 139113 | 540 / 3297 | 433e37e49970b856 |

## Par type (premier passage ; MESURE)

| Machine | Classe | Réglage | Type | États décodés | Sautés | Blocs décodés / affichés | Itérations LDPC | LDPC ms/s |
|---|---|---|---|---|---|---|---|---|
| PC | pc | suivi_n2 | c2:2 | 112 | 0 | 0 / 6720 | 336000 | 875.3 |
| PC | pc | suivi_n2 | c2:3 | 150 | 0 | 0 / 8850 | 442500 | 1297.0 |
| PC | pc | suivi_n2 | c4:3 | 150 | 0 | 0 / 2100 | 105000 | 328.6 |
| PC | pc | suivi_n2 | c8:0 | 188 | 0 | 540 / 564 | 2455 | 28.7 |
| PC | pc | suivi_n2_saut | c2:2 | 20 | 92 | 0 / 1200 | 60000 | 137.2 |
| PC | pc | suivi_n2_saut | c2:3 | 21 | 129 | 0 / 1239 | 61950 | 149.5 |
| PC | pc | suivi_n2_saut | c4:3 | 21 | 129 | 0 / 294 | 14700 | 39.2 |
| PC | pc | suivi_n2_saut | c8:0 | 188 | 0 | 540 / 564 | 2463 | 26.0 |
| téléphone | c1 | suivi_n2 | c2:2 | 112 | 0 | 0 / 6720 | 336000 | 786.1 |
| téléphone | c1 | suivi_n2 | c2:3 | 150 | 0 | 0 / 8850 | 442500 | 1181.2 |
| téléphone | c1 | suivi_n2 | c4:3 | 150 | 0 | 0 / 2100 | 105000 | 297.2 |
| téléphone | c1 | suivi_n2 | c8:0 | 188 | 0 | 540 / 564 | 2455 | 29.3 |
| téléphone | c1 | suivi_n2_saut | c2:2 | 20 | 92 | 0 / 1200 | 60000 | 140.9 |
| téléphone | c1 | suivi_n2_saut | c2:3 | 21 | 129 | 0 / 1239 | 61950 | 165.3 |
| téléphone | c1 | suivi_n2_saut | c4:3 | 21 | 129 | 0 / 294 | 14700 | 41.7 |
| téléphone | c1 | suivi_n2_saut | c8:0 | 188 | 0 | 540 / 564 | 2463 | 32.2 |
| téléphone | c2 | suivi_n2 | c2:2 | 112 | 0 | 0 / 6720 | 336000 | 705.3 |
| téléphone | c2 | suivi_n2 | c2:3 | 150 | 0 | 0 / 8850 | 442500 | 1056.2 |
| téléphone | c2 | suivi_n2 | c4:3 | 150 | 0 | 0 / 2100 | 105000 | 265.5 |
| téléphone | c2 | suivi_n2 | c8:0 | 188 | 0 | 540 / 564 | 2455 | 25.9 |
| téléphone | c2 | suivi_n2_saut | c2:2 | 20 | 92 | 0 / 1200 | 60000 | 125.6 |
| téléphone | c2 | suivi_n2_saut | c2:3 | 21 | 129 | 0 / 1239 | 61950 | 147.3 |
| téléphone | c2 | suivi_n2_saut | c4:3 | 21 | 129 | 0 / 294 | 14700 | 37.1 |
| téléphone | c2 | suivi_n2_saut | c8:0 | 188 | 0 | 540 / 564 | 2463 | 27.4 |
| téléphone | c3 | suivi_n2 | c2:2 | 112 | 0 | 0 / 6720 | 336000 | 403.8 |
| téléphone | c3 | suivi_n2 | c2:3 | 150 | 0 | 0 / 8850 | 442500 | 589.6 |
| téléphone | c3 | suivi_n2 | c4:3 | 150 | 0 | 0 / 2100 | 105000 | 148.0 |
| téléphone | c3 | suivi_n2 | c8:0 | 188 | 0 | 540 / 564 | 2455 | 15.9 |
| téléphone | c3 | suivi_n2_saut | c2:2 | 20 | 92 | 0 / 1200 | 60000 | 72.5 |
| téléphone | c3 | suivi_n2_saut | c2:3 | 21 | 129 | 0 / 1239 | 61950 | 83.4 |
| téléphone | c3 | suivi_n2_saut | c4:3 | 21 | 129 | 0 / 294 | 14700 | 20.8 |
| téléphone | c3 | suivi_n2_saut | c8:0 | 188 | 0 | 540 / 564 | 2463 | 15.5 |

## Temps réel, une passe (realtime --single-pass ; REJEU cadencé, MESURE)

Avec la politique active, les états sautés ne sont jamais clos : le pipeline les compte parmi les « jamais vus », donc parmi les perdus, et `realtime_held` devient faux. Colonne « hors sautés » : perdus moins états sautés distincts, borné à 0 (CALCUL).

| Machine | Passe | Politique | Durée s | Tenu (indicateur du pipeline) | États clos / décodés | Perdus (jamais vus ; abandonnés) | Perdus hors sautés (CALCUL) | Sautés (états ; images × états) | LDPC plafonné | Fils occupés | Front p50 / p95 ms | État p95 ms | Itérations LDPC |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| PC | pc_une_passe | active | 30.0 | NON | 280 / 280 | 320 (320 ; 0) | 0 | 320 ; 408 | 1 | 0.79 | 2.5 / 58.4 | 247.9 | 210147 |
| PC | pc_une_passe_sans_saut | coupée | 30.0 | NON | 600 / 565 | 35 (0 ; 35) | 35 | 0 ; 0 | 262 | 3.13 | 17.3 / 100.1 | 434.1 | 678307 |
| téléphone | une_passe | active | 30.0 | NON | 281 / 281 | 318 (318 ; 0) | 0 | 319 ; 406 | 2 | 1.15 | 8.2 / 79.8 | 256.5 | 219377 |
| téléphone | une_passe_sans_saut | coupée | 30.0 | oui | 600 / 600 | 0 (0 ; 0) | 0 | 0 ; 0 | 4 | 2.55 | 16.6 / 80.0 | 230.5 | 883315 |
