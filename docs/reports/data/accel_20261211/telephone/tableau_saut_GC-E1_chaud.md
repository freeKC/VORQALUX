## Coût par étage, un fil (stages ; MESURE, ms de calcul par seconde de flux)

| Machine | Classe | Cœurs | Réglage | Total ms/s | Front (6 étages) | dont optique | LDPC | Autres | États sautés | Itérations LDPC | Blocs décodés / affichés | Empreinte |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| PC | pc | - | suivi_n2 | 1515.3 | 67.8 % | 62.0 % | 18.3 % | 14.0 % | 0 | 10796 | 2435 / 2435 | 59d22405829e95d7 |
| PC | pc | - | suivi_n2_saut | 1638.0 | 68.6 % | 63.0 % | 17.8 % | 13.5 % | 0 | 10796 | 2435 / 2435 | 59d22405829e95d7 |
| téléphone | c2 | [8, 7] | suivi_n2 | 1679.5 | 65.3 % | 59.4 % | 20.0 % | 14.7 % | 0 | 10796 | 2435 / 2435 | 59d22405829e95d7 |
| téléphone | c2 | [8, 7] | suivi_n2_saut | 1579.2 | 65.3 % | 59.6 % | 20.1 % | 14.6 % | 0 | 10796 | 2435 / 2435 | 59d22405829e95d7 |
| téléphone | c3 | [9] | suivi_n2 | 1385.1 | 67.1 % | 61.0 % | 17.6 % | 15.3 % | 0 | 10796 | 2435 / 2435 | 59d22405829e95d7 |
| téléphone | c3 | [9] | suivi_n2_saut | 1405.3 | 67.1 % | 61.1 % | 17.6 % | 15.3 % | 0 | 10796 | 2435 / 2435 | 59d22405829e95d7 |

## Par type (premier passage ; MESURE)

| Machine | Classe | Réglage | Type | États décodés | Sautés | Blocs décodés / affichés | Itérations LDPC | LDPC ms/s |
|---|---|---|---|---|---|---|---|---|
| PC | pc | suivi_n2 | c2:2 | 15 | 0 | 900 / 900 | 3746 | 85.2 |
| PC | pc | suivi_n2 | c2:3 | 20 | 0 | 1180 / 1180 | 6728 | 172.0 |
| PC | pc | suivi_n2 | c4:3 | 20 | 0 | 280 / 280 | 298 | 13.0 |
| PC | pc | suivi_n2 | c8:0 | 25 | 0 | 75 / 75 | 24 | 6.6 |
| PC | pc | suivi_n2_saut | c2:2 | 15 | 0 | 900 / 900 | 3746 | 93.0 |
| PC | pc | suivi_n2_saut | c2:3 | 20 | 0 | 1180 / 1180 | 6728 | 178.3 |
| PC | pc | suivi_n2_saut | c4:3 | 20 | 0 | 280 / 280 | 298 | 13.8 |
| PC | pc | suivi_n2_saut | c8:0 | 25 | 0 | 75 / 75 | 24 | 6.9 |
| téléphone | c2 | suivi_n2 | c2:2 | 15 | 0 | 900 / 900 | 3746 | 107.8 |
| téléphone | c2 | suivi_n2 | c2:3 | 20 | 0 | 1180 / 1180 | 6728 | 204.9 |
| téléphone | c2 | suivi_n2 | c4:3 | 20 | 0 | 280 / 280 | 298 | 15.1 |
| téléphone | c2 | suivi_n2 | c8:0 | 25 | 0 | 75 / 75 | 24 | 8.2 |
| téléphone | c2 | suivi_n2_saut | c2:2 | 15 | 0 | 900 / 900 | 3746 | 101.6 |
| téléphone | c2 | suivi_n2_saut | c2:3 | 20 | 0 | 1180 / 1180 | 6728 | 194.1 |
| téléphone | c2 | suivi_n2_saut | c4:3 | 20 | 0 | 280 / 280 | 298 | 14.2 |
| téléphone | c2 | suivi_n2_saut | c8:0 | 25 | 0 | 75 / 75 | 24 | 7.6 |
| téléphone | c3 | suivi_n2 | c2:2 | 15 | 0 | 900 / 900 | 3746 | 78.3 |
| téléphone | c3 | suivi_n2 | c2:3 | 20 | 0 | 1180 / 1180 | 6728 | 146.5 |
| téléphone | c3 | suivi_n2 | c4:3 | 20 | 0 | 280 / 280 | 298 | 11.7 |
| téléphone | c3 | suivi_n2 | c8:0 | 25 | 0 | 75 / 75 | 24 | 7.0 |
| téléphone | c3 | suivi_n2_saut | c2:2 | 15 | 0 | 900 / 900 | 3746 | 79.9 |
| téléphone | c3 | suivi_n2_saut | c2:3 | 20 | 0 | 1180 / 1180 | 6728 | 148.8 |
| téléphone | c3 | suivi_n2_saut | c4:3 | 20 | 0 | 280 / 280 | 298 | 11.9 |
| téléphone | c3 | suivi_n2_saut | c8:0 | 25 | 0 | 75 / 75 | 24 | 7.1 |

## Temps réel, une passe (realtime --single-pass ; REJEU cadencé, MESURE)

Avec la politique active, les états sautés ne sont jamais clos : le pipeline les compte parmi les « jamais vus », donc parmi les perdus, et `realtime_held` devient faux. Colonne « hors sautés » : perdus moins états sautés distincts, borné à 0 (CALCUL).

| Machine | Passe | Politique | Durée s | Tenu (indicateur du pipeline) | États clos / décodés | Perdus (jamais vus ; abandonnés) | Perdus hors sautés (CALCUL) | Sautés (états ; images × états) | LDPC plafonné | Fils occupés | Front p50 / p95 ms | État p95 ms | Itérations LDPC |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| PC | pc_une_passe | active | 4.0 | oui | 80 / 80 | 0 (0 ; 0) | 0 | 0 ; 0 | 0 | 1.27 | 19.9 / 75.5 | 101.7 | 10796 |
| PC | pc_une_passe_sans_saut | coupée | 4.0 | oui | 80 / 80 | 0 (0 ; 0) | 0 | 0 ; 0 | 0 | 1.34 | 19.0 / 87.4 | 112.2 | 10796 |
| téléphone | une_passe | active | 4.0 | NON | 79 / 79 | 1 (1 ; 0) | 1 | 0 ; 0 | 0 | 2.31 | 31.7 / 125.9 | 238.0 | 10395 |
| téléphone | une_passe_sans_saut | coupée | 4.0 | oui | 80 / 80 | 0 (0 ; 0) | 0 | 0 ; 0 | 1 | 2.20 | 39.7 / 125.3 | 218.0 | 10796 |
