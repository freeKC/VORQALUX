## Coût par étage, un fil (stages ; MESURE, ms de calcul par seconde de flux)

| Machine | Classe | Cœurs | Réglage | Total ms/s | Front (6 étages) | dont optique | LDPC | Autres | États sautés | Itérations LDPC | Blocs décodés / affichés | Empreinte |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| PC | pc | - | suivi_n2 | 3235.0 | 38.2 % | 36.0 % | 55.0 % | 6.9 % | 0 | 521434 | 1775 / 12175 | 928e7d98c1db33c9 |
| PC | pc | - | suivi_n2_saut | 911.5 | 54.3 % | 46.9 % | 37.5 % | 8.1 % | 143 | 96634 | 1775 / 3679 | cf7c0e3add64fd94 |
| téléphone | c1 | [6, 5, 4] | suivi_n2 | 3458.6 | 35.4 % | 33.1 % | 57.6 % | 7.0 % | 0 | 521434 | 1775 / 12175 | 928e7d98c1db33c9 |
| téléphone | c1 | [6, 5, 4] | suivi_n2_saut | 965.4 | 52.3 % | 45.1 % | 39.3 % | 8.4 % | 143 | 96634 | 1775 / 3679 | cf7c0e3add64fd94 |
| téléphone | c2 | [8, 7] | suivi_n2 | 3138.6 | 35.4 % | 33.1 % | 57.6 % | 7.0 % | 0 | 521434 | 1775 / 12175 | 928e7d98c1db33c9 |
| téléphone | c2 | [8, 7] | suivi_n2_saut | 863.4 | 52.1 % | 44.9 % | 39.3 % | 8.6 % | 143 | 96634 | 1775 / 3679 | cf7c0e3add64fd94 |
| téléphone | c3 | [9] | suivi_n2 | 1872.5 | 38.6 % | 36.1 % | 53.8 % | 7.6 % | 0 | 521434 | 1775 / 12175 | 928e7d98c1db33c9 |
| téléphone | c3 | [9] | suivi_n2_saut | 564.2 | 56.7 % | 48.4 % | 34.6 % | 8.7 % | 143 | 96634 | 1775 / 3679 | cf7c0e3add64fd94 |

## Par type (premier passage ; MESURE)

| Machine | Classe | Réglage | Type | États décodés | Sautés | Blocs décodés / affichés | Itérations LDPC | LDPC ms/s |
|---|---|---|---|---|---|---|---|---|
| PC | pc | suivi_n2 | c2:2 | 75 | 0 | 0 / 4500 | 225000 | 711.5 |
| PC | pc | suivi_n2 | c2:3 | 100 | 0 | 0 / 5900 | 295000 | 1047.7 |
| PC | pc | suivi_n2 | c4:3 | 100 | 0 | 1400 / 1400 | 1407 | 12.9 |
| PC | pc | suivi_n2 | c8:0 | 125 | 0 | 375 / 375 | 27 | 5.7 |
| PC | pc | suivi_n2_saut | c2:2 | 16 | 59 | 0 / 960 | 48000 | 149.1 |
| PC | pc | suivi_n2_saut | c2:3 | 16 | 84 | 0 / 944 | 47200 | 176.4 |
| PC | pc | suivi_n2_saut | c4:3 | 100 | 0 | 1400 / 1400 | 1407 | 11.9 |
| PC | pc | suivi_n2_saut | c8:0 | 125 | 0 | 375 / 375 | 27 | 4.9 |
| téléphone | c1 | suivi_n2 | c2:2 | 75 | 0 | 0 / 4500 | 225000 | 790.9 |
| téléphone | c1 | suivi_n2 | c2:3 | 100 | 0 | 0 / 5900 | 295000 | 1179.7 |
| téléphone | c1 | suivi_n2 | c4:3 | 100 | 0 | 1400 / 1400 | 1407 | 14.6 |
| téléphone | c1 | suivi_n2 | c8:0 | 125 | 0 | 375 / 375 | 27 | 6.9 |
| téléphone | c1 | suivi_n2_saut | c2:2 | 16 | 59 | 0 / 960 | 48000 | 168.8 |
| téléphone | c1 | suivi_n2_saut | c2:3 | 16 | 84 | 0 / 944 | 47200 | 189.0 |
| téléphone | c1 | suivi_n2_saut | c4:3 | 100 | 0 | 1400 / 1400 | 1407 | 14.7 |
| téléphone | c1 | suivi_n2_saut | c8:0 | 125 | 0 | 375 / 375 | 27 | 7.1 |
| téléphone | c2 | suivi_n2 | c2:2 | 75 | 0 | 0 / 4500 | 225000 | 718.2 |
| téléphone | c2 | suivi_n2 | c2:3 | 100 | 0 | 0 / 5900 | 295000 | 1071.2 |
| téléphone | c2 | suivi_n2 | c4:3 | 100 | 0 | 1400 / 1400 | 1407 | 13.3 |
| téléphone | c2 | suivi_n2 | c8:0 | 125 | 0 | 375 / 375 | 27 | 6.3 |
| téléphone | c2 | suivi_n2_saut | c2:2 | 16 | 59 | 0 / 960 | 48000 | 151.3 |
| téléphone | c2 | suivi_n2_saut | c2:3 | 16 | 84 | 0 / 944 | 47200 | 168.8 |
| téléphone | c2 | suivi_n2_saut | c4:3 | 100 | 0 | 1400 / 1400 | 1407 | 13.2 |
| téléphone | c2 | suivi_n2_saut | c8:0 | 125 | 0 | 375 / 375 | 27 | 6.4 |
| téléphone | c3 | suivi_n2 | c2:2 | 75 | 0 | 0 / 4500 | 225000 | 404.9 |
| téléphone | c3 | suivi_n2 | c2:3 | 100 | 0 | 0 / 5900 | 295000 | 590.5 |
| téléphone | c3 | suivi_n2 | c4:3 | 100 | 0 | 1400 / 1400 | 1407 | 7.7 |
| téléphone | c3 | suivi_n2 | c8:0 | 125 | 0 | 375 / 375 | 27 | 4.1 |
| téléphone | c3 | suivi_n2_saut | c2:2 | 16 | 59 | 0 / 960 | 48000 | 87.2 |
| téléphone | c3 | suivi_n2_saut | c2:3 | 16 | 84 | 0 / 944 | 47200 | 95.5 |
| téléphone | c3 | suivi_n2_saut | c4:3 | 100 | 0 | 1400 / 1400 | 1407 | 8.3 |
| téléphone | c3 | suivi_n2_saut | c8:0 | 125 | 0 | 375 / 375 | 27 | 4.3 |

## Temps réel, une passe (realtime --single-pass ; REJEU cadencé, MESURE)

Avec la politique active, les états sautés ne sont jamais clos : le pipeline les compte parmi les « jamais vus », donc parmi les perdus, et `realtime_held` devient faux. Colonne « hors sautés » : perdus moins états sautés distincts, borné à 0 (CALCUL).

| Machine | Passe | Politique | Durée s | Tenu (indicateur du pipeline) | États clos / décodés | Perdus (jamais vus ; abandonnés) | Perdus hors sautés (CALCUL) | Sautés (états ; images × états) | LDPC plafonné | Fils occupés | Front p50 / p95 ms | État p95 ms | Itérations LDPC |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| PC | pc_une_passe | active | 20.0 | NON | 268 / 268 | 132 (132 ; 0) | 0 | 132 ; 224 | 1 | 1.03 | 10.3 / 73.9 | 235.0 | 129284 |
| PC | pc_une_passe_sans_saut | coupée | 20.0 | NON | 400 / 397 | 3 (0 ; 3) | 3 | 0 ; 0 | 101 | 3.25 | 30.4 / 95.8 | 383.6 | 485962 |
| téléphone | une_passe | active | 20.0 | NON | 272 / 272 | 128 (128 ; 0) | 0 | 128 ; 218 | 1 | 1.35 | 15.0 / 78.2 | 262.1 | 141184 |
| téléphone | une_passe_sans_saut | coupée | 20.0 | oui | 400 / 400 | 0 (0 ; 0) | 0 | 0 ; 0 | 3 | 2.62 | 23.5 / 74.0 | 235.9 | 519664 |
