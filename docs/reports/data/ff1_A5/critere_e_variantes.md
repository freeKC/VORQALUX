# Critère (e) au-delà d'une fenêtre : variantes du carrousel (lot G0, 2026-12-06)

CALCUL (modèle de comptage du carrousel, identique au carrousel du produit état par état ;
0 % de pertes ; un chunk est complet à K + 2 = 1 027 symboles). Aucune mesure. Produit par
`cargo test --release -p vq-sched --test criterion_e -- --ignored --nocapture
criterion_e_variants_table` (`CRITERE_E_TIRAGES=200`). Écran du registre 3200 × 2000, M = 20,
ε = 10 %, ρ = 0.

Rapport = états jusqu'à la complétion / durée idéale `C·(K + 2) / (symboles de données par état
du récepteur)`, pire de trois arrivées (0, 0,37 et 1,71 tour estimé) et de deux compteurs
initiaux (11 et 123 456) ; `**>**` : au-delà de 1,15. « Tour / actuel » : états d'un tour
mesuré, rapportés à la variante actuelle (— : pas de tour commun). « Ouverts au plus » : chunks
reçus en partie et non complets, au plus, du récepteur de tous les types ; des récepteurs
limités à un type. « Q par visite » : symboles par chunk et par visite d'une fenêtre.

## Programmes du registre et P-C

| Variante | Programme | Fenêtres | Q par visite | Tour / actuel | Ouverts au plus (tous ; un type) | Rapport par récepteur (pire) |
|---|---|---|---|---|---|---|
| Actuel | G-A | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1130 | 1.000 | 2 ; 2 | c2:3 1.074 ; c2:0 1.011 ; tous 1.112 |
| Actuel | G-A | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1130 | 1.000 | 48 ; 48 | c2:3 1.011 ; c2:0 1.011 ; tous 1.019 |
| Actuel | G-A | 2 fenêtres (C = 128, W = 64) | 1130 | 1.000 | 128 ; 128 | c2:3 1.354 **>** ; c2:0 1.128 ; tous 1.060 |
| Actuel | G-A | 3 fenêtres (C = 192, W = 64) | 1130 | 1.000 | 128 ; 192 | c2:3 1.472 **>** ; c2:0 1.171 **>** ; tous 1.071 |
| Actuel | G-A | 5 fenêtres (C = 320, W = 64) | 1130 | 1.000 | 128 ; 320 | c2:3 1.566 **>** ; c2:0 1.204 **>** ; tous 1.085 |
| Actuel | G-A | 13 fenêtres (C = 832, W = 64) | 1130 | 1.000 | 128 ; 832 | c2:3 1.650 **>** ; c2:0 1.234 **>** ; tous 1.095 |
| Actuel | G-A | W = 1 (C = 2, 2 fenêtres) | 1130 | 1.000 | 2 ; 2 | c2:3 1.396 **>** ; c2:0 1.453 **>** ; tous 1.112 |
| Actuel | G-C | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1130 | 1.000 | 2 ; 2 | c2:3 1.031 ; c2:2 1.037 ; c4:3 1.020 ; c8:0 1.007 ; tous 1.142 |
| Actuel | G-C | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1130 | 1.000 | 48 ; 48 | c2:3 1.013 ; c2:2 1.012 ; c4:3 1.016 ; c8:0 1.014 ; tous 1.023 |
| Actuel | G-C | 2 fenêtres (C = 128, W = 64) | 1130 | 1.001 | 128 ; 128 | c2:3 1.092 ; c2:2 1.059 ; c4:3 1.054 ; c8:0 1.036 ; tous 1.063 |
| Actuel | G-C | 3 fenêtres (C = 192, W = 64) | 1130 | 1.000 | 128 ; 192 | c2:3 1.110 ; c2:2 1.075 ; c4:3 1.066 ; c8:0 1.030 ; tous 1.074 |
| Actuel | G-C | 5 fenêtres (C = 320, W = 64) | 1130 | 1.000 | 128 ; 320 | c2:3 1.132 ; c2:2 1.088 ; c4:3 1.077 ; c8:0 1.034 ; tous 1.086 |
| Actuel | G-C | 13 fenêtres (C = 832, W = 64) | 1130 | 1.000 | 128 ; 832 | c2:3 1.150 ; c2:2 1.099 ; c4:3 1.087 ; c8:0 1.034 ; tous 1.096 |
| Actuel | G-C | W = 1 (C = 2, 2 fenêtres) | 1130 | 1.000 | 2 ; 2 | c2:3 1.117 ; c2:2 1.174 **>** ; c4:3 1.071 ; c8:0 1.014 ; tous 1.142 |
| Actuel | P-C | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1130 | 1.222 | 2 ; 2 | c2:3 1.182 **>** ; c3:3 1.033 ; c4:3 1.005 ; c8:3 1.009 ; c12:3 1.002 ; tous 1.248 **>** |
| Actuel | P-C | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1130 | 1.009 | 48 ; 48 | c2:3 1.020 ; c3:3 1.018 ; c4:3 1.016 ; c8:3 1.022 ; c12:3 1.025 ; tous 1.029 |
| Actuel | P-C | 2 fenêtres (C = 128, W = 64) | 1130 | 1.004 | 128 ; 128 | c2:3 1.455 **>** ; c3:3 1.073 ; c4:3 1.045 ; c8:3 1.061 ; c12:3 1.097 ; tous 1.068 |
| Actuel | P-C | 3 fenêtres (C = 192, W = 64) | 1130 | 0.999 | 128 ; 192 | c2:3 1.606 **>** ; c3:3 1.091 ; c4:3 1.045 ; c8:3 1.103 ; c12:3 1.148 ; tous 1.075 |
| Actuel | P-C | 5 fenêtres (C = 320, W = 64) | 1130 | 1.001 | 128 ; 320 | c2:3 1.721 **>** ; c3:3 1.104 ; c4:3 1.068 ; c8:3 1.118 ; c12:3 1.113 ; tous 1.087 |
| Actuel | P-C | 13 fenêtres (C = 832, W = 64) | 1130 | 1.000 | 128 ; 832 | c2:3 1.831 **>** ; c3:3 1.118 ; c4:3 1.093 ; c8:3 1.145 ; c12:3 1.141 ; tous 1.097 |
| Actuel | P-C | W = 1 (C = 2, 2 fenêtres) | 1130 | 1.222 | 2 ; 2 | c2:3 1.611 **>** ; c3:3 1.118 ; c4:3 1.005 ; c8:3 1.017 ; c12:3 1.002 ; tous 1.248 **>** |
| PassageRobuste | G-A | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1144 | 1.125 | 2 ; 2 | c2:3 1.074 ; c2:0 1.011 ; tous 1.112 |
| PassageRobuste | G-A | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1144 | 1.016 | 48 ; 48 | c2:3 1.011 ; c2:0 1.005 ; tous 1.019 |
| PassageRobuste | G-A | 2 fenêtres (C = 128, W = 64) | 1144 | 1.014 | 128 ; 128 | c2:3 1.368 **>** ; c2:0 1.012 ; tous 1.066 |
| PassageRobuste | G-A | 3 fenêtres (C = 192, W = 64) | 1144 | 1.013 | 128 ; 192 | c2:3 1.486 **>** ; c2:0 1.012 ; tous 1.083 |
| PassageRobuste | G-A | 5 fenêtres (C = 320, W = 64) | 1144 | 1.013 | 128 ; 320 | c2:3 1.582 **>** ; c2:0 1.013 ; tous 1.095 |
| PassageRobuste | G-A | 13 fenêtres (C = 832, W = 64) | 1144 | 1.012 | 128 ; 832 | c2:3 1.670 **>** ; c2:0 1.014 ; tous 1.108 |
| PassageRobuste | G-A | W = 1 (C = 2, 2 fenêtres) | 1144 | 1.125 | 2 ; 2 | c2:3 1.396 **>** ; c2:0 1.453 **>** ; tous 1.112 |
| PassageRobuste | G-C | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1132 | 1.000 | 2 ; 2 | c2:3 1.031 ; c2:2 1.037 ; c4:3 1.020 ; c8:0 1.003 ; tous 1.142 |
| PassageRobuste | G-C | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1132 | 1.003 | 48 ; 48 | c2:3 1.020 ; c2:2 1.012 ; c4:3 1.011 ; c8:0 1.020 ; tous 1.023 |
| PassageRobuste | G-C | 2 fenêtres (C = 128, W = 64) | 1132 | 1.005 | 128 ; 128 | c2:3 1.092 ; c2:2 1.062 ; c4:3 1.054 ; c8:0 1.033 ; tous 1.069 |
| PassageRobuste | G-C | 3 fenêtres (C = 192, W = 64) | 1132 | 1.002 | 128 ; 192 | c2:3 1.114 ; c2:2 1.077 ; c4:3 1.067 ; c8:0 1.036 ; tous 1.075 |
| PassageRobuste | G-C | 5 fenêtres (C = 320, W = 64) | 1132 | 1.002 | 128 ; 320 | c2:3 1.135 ; c2:2 1.090 ; c4:3 1.081 ; c8:0 1.037 ; tous 1.088 |
| PassageRobuste | G-C | 13 fenêtres (C = 832, W = 64) | 1132 | 1.002 | 128 ; 832 | c2:3 1.152 **>** ; c2:2 1.101 ; c4:3 1.089 ; c8:0 1.038 ; tous 1.098 |
| PassageRobuste | G-C | W = 1 (C = 2, 2 fenêtres) | 1132 | 1.000 | 2 ; 2 | c2:3 1.117 ; c2:2 1.283 **>** ; c4:3 1.071 ; c8:0 1.066 ; tous 1.142 |
| PassageRobuste | P-C | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1130 | 1.222 | 2 ; 2 | c2:3 1.182 **>** ; c3:3 1.033 ; c4:3 1.005 ; c8:3 1.009 ; c12:3 1.002 ; tous 1.248 **>** |
| PassageRobuste | P-C | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1130 | 1.009 | 48 ; 48 | c2:3 1.020 ; c3:3 1.018 ; c4:3 1.016 ; c8:3 1.022 ; c12:3 1.025 ; tous 1.029 |
| PassageRobuste | P-C | 2 fenêtres (C = 128, W = 64) | 1130 | 1.004 | 128 ; 128 | c2:3 1.455 **>** ; c3:3 1.073 ; c4:3 1.045 ; c8:3 1.061 ; c12:3 1.097 ; tous 1.068 |
| PassageRobuste | P-C | 3 fenêtres (C = 192, W = 64) | 1130 | 0.999 | 128 ; 192 | c2:3 1.606 **>** ; c3:3 1.091 ; c4:3 1.045 ; c8:3 1.103 ; c12:3 1.148 ; tous 1.075 |
| PassageRobuste | P-C | 5 fenêtres (C = 320, W = 64) | 1130 | 1.001 | 128 ; 320 | c2:3 1.721 **>** ; c3:3 1.104 ; c4:3 1.068 ; c8:3 1.118 ; c12:3 1.113 ; tous 1.087 |
| PassageRobuste | P-C | 13 fenêtres (C = 832, W = 64) | 1130 | 1.000 | 128 ; 832 | c2:3 1.831 **>** ; c3:3 1.118 ; c4:3 1.093 ; c8:3 1.145 ; c12:3 1.141 ; tous 1.097 |
| PassageRobuste | P-C | W = 1 (C = 2, 2 fenêtres) | 1130 | 1.222 | 2 ; 2 | c2:3 1.611 **>** ; c3:3 1.118 ; c4:3 1.005 ; c8:3 1.017 ; c12:3 1.002 ; tous 1.248 **>** |
| PassageOptimal | G-A | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1130 | 1.000 | 2 ; 2 | c2:3 1.074 ; c2:0 1.011 ; tous 1.112 |
| PassageOptimal | G-A | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1130 | 1.000 | 48 ; 48 | c2:3 1.011 ; c2:0 1.011 ; tous 1.019 |
| PassageOptimal | G-A | 2 fenêtres (C = 128, W = 64) | 1130 | 1.000 | 128 ; 128 | c2:3 1.354 **>** ; c2:0 1.128 ; tous 1.060 |
| PassageOptimal | G-A | 3 fenêtres (C = 192, W = 64) | 1130 | 1.000 | 128 ; 192 | c2:3 1.472 **>** ; c2:0 1.171 **>** ; tous 1.071 |
| PassageOptimal | G-A | 5 fenêtres (C = 320, W = 64) | 1130 | 1.000 | 128 ; 320 | c2:3 1.566 **>** ; c2:0 1.204 **>** ; tous 1.085 |
| PassageOptimal | G-A | 13 fenêtres (C = 832, W = 64) | 1130 | 1.000 | 128 ; 832 | c2:3 1.650 **>** ; c2:0 1.234 **>** ; tous 1.095 |
| PassageOptimal | G-A | W = 1 (C = 2, 2 fenêtres) | 1130 | 1.000 | 2 ; 2 | c2:3 1.396 **>** ; c2:0 1.453 **>** ; tous 1.112 |
| PassageOptimal | G-C | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1145 | 1.000 | 2 ; 2 | c2:3 1.031 ; c2:2 1.037 ; c4:3 1.010 ; c8:0 1.005 ; tous 1.142 |
| PassageOptimal | G-C | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1145 | 1.009 | 48 ; 48 | c2:3 1.015 ; c2:2 1.016 ; c4:3 1.012 ; c8:0 1.016 ; tous 1.023 |
| PassageOptimal | G-C | 2 fenêtres (C = 128, W = 64) | 1145 | 1.014 | 128 ; 128 | c2:3 1.097 ; c2:2 1.068 ; c4:3 1.062 ; c8:0 1.035 ; tous 1.073 |
| PassageOptimal | G-C | 3 fenêtres (C = 192, W = 64) | 1145 | 1.013 | 128 ; 192 | c2:3 1.121 ; c2:2 1.084 ; c4:3 1.077 ; c8:0 1.044 ; tous 1.084 |
| PassageOptimal | G-C | 5 fenêtres (C = 320, W = 64) | 1145 | 1.014 | 128 ; 320 | c2:3 1.145 ; c2:2 1.101 ; c4:3 1.088 ; c8:0 1.032 ; tous 1.098 |
| PassageOptimal | G-C | 13 fenêtres (C = 832, W = 64) | 1145 | 1.013 | 128 ; 832 | c2:3 1.164 **>** ; c2:2 1.113 ; c4:3 1.100 ; c8:0 1.033 ; tous 1.109 |
| PassageOptimal | G-C | W = 1 (C = 2, 2 fenêtres) | 1145 | 1.000 | 2 ; 2 | c2:3 1.203 **>** ; c2:2 1.283 **>** ; c4:3 1.061 ; c8:0 1.011 ; tous 1.142 |
| PassageOptimal | P-C | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1130 | 1.222 | 2 ; 2 | c2:3 1.182 **>** ; c3:3 1.033 ; c4:3 1.005 ; c8:3 1.009 ; c12:3 1.002 ; tous 1.248 **>** |
| PassageOptimal | P-C | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1130 | 1.009 | 48 ; 48 | c2:3 1.020 ; c3:3 1.018 ; c4:3 1.016 ; c8:3 1.022 ; c12:3 1.025 ; tous 1.029 |
| PassageOptimal | P-C | 2 fenêtres (C = 128, W = 64) | 1130 | 1.004 | 128 ; 128 | c2:3 1.455 **>** ; c3:3 1.073 ; c4:3 1.045 ; c8:3 1.061 ; c12:3 1.097 ; tous 1.068 |
| PassageOptimal | P-C | 3 fenêtres (C = 192, W = 64) | 1130 | 0.999 | 128 ; 192 | c2:3 1.606 **>** ; c3:3 1.091 ; c4:3 1.045 ; c8:3 1.103 ; c12:3 1.148 ; tous 1.075 |
| PassageOptimal | P-C | 5 fenêtres (C = 320, W = 64) | 1130 | 1.001 | 128 ; 320 | c2:3 1.721 **>** ; c3:3 1.104 ; c4:3 1.068 ; c8:3 1.118 ; c12:3 1.113 ; tous 1.087 |
| PassageOptimal | P-C | 13 fenêtres (C = 832, W = 64) | 1130 | 1.000 | 128 ; 832 | c2:3 1.831 **>** ; c3:3 1.118 ; c4:3 1.093 ; c8:3 1.145 ; c12:3 1.141 ; tous 1.097 |
| PassageOptimal | P-C | W = 1 (C = 2, 2 fenêtres) | 1130 | 1.222 | 2 ; 2 | c2:3 1.611 **>** ; c3:3 1.118 ; c4:3 1.005 ; c8:3 1.017 ; c12:3 1.002 ; tous 1.248 **>** |
| QuotaProportionnel | G-A | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1130 | 1.000 | 2 ; 2 | c2:3 1.074 ; c2:0 1.011 ; tous 1.112 |
| QuotaProportionnel | G-A | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1130 | 1.000 | 48 ; 48 | c2:3 1.016 ; c2:0 1.007 ; tous 1.019 |
| QuotaProportionnel | G-A | 2 fenêtres (C = 128, W = 64) | 1130 | 1.004 | 128 ; 128 | c2:3 1.363 **>** ; c2:0 1.007 ; tous 1.062 |
| QuotaProportionnel | G-A | 3 fenêtres (C = 192, W = 64) | 1130 | 1.003 | 128 ; 192 | c2:3 1.478 **>** ; c2:0 1.006 ; tous 1.077 |
| QuotaProportionnel | G-A | 5 fenêtres (C = 320, W = 64) | 1130 | 1.003 | 128 ; 320 | c2:3 1.572 **>** ; c2:0 1.005 ; tous 1.089 |
| QuotaProportionnel | G-A | 13 fenêtres (C = 832, W = 64) | 1130 | 1.004 | 128 ; 832 | c2:3 1.656 **>** ; c2:0 1.005 ; tous 1.099 |
| QuotaProportionnel | G-A | W = 1 (C = 2, 2 fenêtres) | 1130 | 1.125 | 2 ; 2 | c2:3 1.611 **>** ; c2:0 1.042 ; tous 1.390 **>** |
| QuotaProportionnel | G-C | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1130 | 1.231 | 2 ; 2 | c2:3 1.031 ; c2:2 1.037 ; c4:3 1.041 ; c8:0 1.003 ; tous 1.142 |
| QuotaProportionnel | G-C | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1130 | 1.105 | 48 ; 48 | c2:3 1.124 ; c2:2 1.121 ; c4:3 1.097 ; c8:0 1.005 ; tous 1.129 |
| QuotaProportionnel | G-C | 2 fenêtres (C = 128, W = 64) | 1130 | 1.109 | 128 ; 128 | c2:3 1.202 **>** ; c2:2 1.172 **>** ; c4:3 1.158 **>** ; c8:0 1.011 ; tous 1.174 **>** |
| QuotaProportionnel | G-C | 3 fenêtres (C = 192, W = 64) | 1130 | 1.106 | 128 ; 192 | c2:3 1.229 **>** ; c2:2 1.190 **>** ; c4:3 1.168 **>** ; c8:0 1.013 ; tous 1.189 **>** |
| QuotaProportionnel | G-C | 5 fenêtres (C = 320, W = 64) | 1130 | 1.106 | 128 ; 320 | c2:3 1.252 **>** ; c2:2 1.202 **>** ; c4:3 1.180 **>** ; c8:0 1.015 ; tous 1.199 **>** |
| QuotaProportionnel | G-C | 13 fenêtres (C = 832, W = 64) | 1130 | 1.105 | 123 ; 832 | c2:3 1.271 **>** ; c2:2 1.212 **>** ; c4:3 1.138 ; c8:0 1.017 ; tous 1.212 **>** |
| QuotaProportionnel | G-C | W = 1 (C = 2, 2 fenêtres) | 1130 | 1.385 | 2 ; 2 | c2:3 1.246 **>** ; c2:2 1.283 **>** ; c4:3 1.111 ; c8:0 1.125 ; tous 1.387 **>** |
| QuotaProportionnel | P-C | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1130 | 2.333 | 2 ; 2 | c2:3 2.363 **>** ; c3:3 2.094 **>** ; c4:3 2.096 **>** ; c8:3 1.555 **>** ; c12:3 1.002 ; tous 2.370 **>** |
| QuotaProportionnel | P-C | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1130 | 3.571 | 48 ; 48 | c2:3 5.277 **>** ; c3:3 3.605 **>** ; c4:3 3.636 **>** ; c8:3 3.410 **>** ; c12:3 1.003 ; tous 3.852 **>** |
| QuotaProportionnel | P-C | 2 fenêtres (C = 128, W = 64) | 1130 | 3.605 | 89 ; 128 | c2:3 5.270 **>** ; c3:3 3.612 **>** ; c4:3 3.635 **>** ; c8:3 3.409 **>** ; c12:3 1.003 ; tous 3.928 **>** |
| QuotaProportionnel | P-C | 3 fenêtres (C = 192, W = 64) | 1130 | 3.605 | 74 ; 192 | c2:3 6.534 **>** ; c3:3 3.610 **>** ; c4:3 3.633 **>** ; c8:3 3.409 **>** ; c12:3 1.003 ; tous 3.909 **>** |
| QuotaProportionnel | P-C | 5 fenêtres (C = 320, W = 64) | 1130 | 3.616 | 73 ; 320 | c2:3 6.635 **>** ; c3:3 3.610 **>** ; c4:3 3.634 **>** ; c8:3 3.409 **>** ; c12:3 1.003 ; tous 3.902 **>** |
| QuotaProportionnel | P-C | 13 fenêtres (C = 832, W = 64) | 1130 | 3.617 | 86 ; 832 | c2:3 6.791 **>** ; c3:3 3.621 **>** ; c4:3 3.637 **>** ; c8:3 3.410 **>** ; c12:3 1.003 ; tous 3.985 **>** |
| QuotaProportionnel | P-C | W = 1 (C = 2, 2 fenêtres) | 1130 | 2.333 | 1 ; 2 | c2:3 1.933 **>** ; c3:3 1.146 ; c4:3 1.046 ; c8:3 1.009 ; c12:3 1.002 ; tous 2.246 **>** |
| QuotaEntier | G-A | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1130 | 1.250 | 2 ; 2 | c2:3 1.182 **>** ; c2:0 1.011 ; tous 1.251 **>** |
| QuotaEntier | G-A | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1130 | 1.183 | 48 ; 48 | c2:3 1.011 ; c2:0 1.015 ; tous 1.014 |
| QuotaEntier | G-A | 2 fenêtres (C = 128, W = 64) | 1130 | 1.185 | 128 ; 128 | c2:3 1.010 ; c2:0 1.100 ; tous 1.160 **>** |
| QuotaEntier | G-A | 3 fenêtres (C = 192, W = 64) | 1130 | 1.182 | 128 ; 192 | c2:3 1.009 ; c2:0 1.128 ; tous 1.208 **>** |
| QuotaEntier | G-A | 5 fenêtres (C = 320, W = 64) | 1130 | 1.184 | 128 ; 320 | c2:3 1.009 ; c2:0 1.150 ; tous 1.247 **>** |
| QuotaEntier | G-A | 13 fenêtres (C = 832, W = 64) | 1130 | 1.183 | 128 ; 832 | c2:3 1.009 ; c2:0 1.172 **>** ; tous 1.282 **>** |
| QuotaEntier | G-A | W = 1 (C = 2, 2 fenêtres) | 1130 | 1.250 | 2 ; 2 | c2:3 1.074 ; c2:0 1.105 ; tous 1.390 **>** |
| QuotaEntier | G-C | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1130 | 1.846 | 2 ; 2 | c2:3 1.031 ; c2:2 1.037 ; c4:3 1.000 ; c8:0 1.003 ; tous 1.142 |
| QuotaEntier | G-C | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1130 | 1.735 | 48 ; 48 | c2:3 1.010 ; c2:2 1.012 ; c4:3 1.015 ; c8:0 1.011 ; tous 1.023 |
| QuotaEntier | G-C | 2 fenêtres (C = 128, W = 64) | 1130 | 1.741 | 128 ; 128 | c2:3 1.010 ; c2:2 1.145 ; c4:3 1.099 ; c8:0 1.019 ; tous 1.465 **>** |
| QuotaEntier | G-C | 3 fenêtres (C = 192, W = 64) | 1130 | 1.736 | 128 ; 192 | c2:3 1.009 ; c2:2 1.192 **>** ; c4:3 1.129 ; c8:0 1.023 ; tous 1.618 **>** |
| QuotaEntier | G-C | 5 fenêtres (C = 320, W = 64) | 1130 | 1.738 | 128 ; 320 | c2:3 1.009 ; c2:2 1.227 **>** ; c4:3 1.151 **>** ; c8:0 1.026 ; tous 1.735 **>** |
| QuotaEntier | G-C | 13 fenêtres (C = 832, W = 64) | 1130 | 1.736 | 128 ; 832 | c2:3 1.008 ; c2:2 1.260 **>** ; c4:3 1.172 **>** ; c8:0 1.027 ; tous 1.846 **>** |
| QuotaEntier | G-C | W = 1 (C = 2, 2 fenêtres) | 1130 | 1.846 | 2 ; 2 | c2:3 1.031 ; c2:2 1.283 **>** ; c4:3 1.111 ; c8:0 1.026 ; tous 1.632 **>** |
| QuotaEntier | P-C | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1130 | 5.889 | 2 ; 2 | c2:3 1.182 **>** ; c3:3 1.472 **>** ; c4:3 1.288 **>** ; c8:3 1.224 **>** ; c12:3 1.002 ; tous 1.248 **>** |
| QuotaEntier | P-C | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1130 | 7.193 | 48 ; 48 | c2:3 1.016 ; c3:3 1.879 **>** ; c4:3 1.774 **>** ; c8:3 1.555 **>** ; c12:3 1.003 ; tous 1.029 |
| QuotaEntier | P-C | 2 fenêtres (C = 128, W = 64) | 1130 | 7.230 | 75 ; 128 | c2:3 5.629 **>** ; c3:3 2.511 **>** ; c4:3 1.774 **>** ; c8:3 1.555 **>** ; c12:3 1.003 ; tous 6.441 **>** |
| QuotaEntier | P-C | 3 fenêtres (C = 192, W = 64) | 1130 | 7.224 | 73 ; 192 | c2:3 5.581 **>** ; c3:3 2.521 **>** ; c4:3 1.776 **>** ; c8:3 1.555 **>** ; c12:3 1.003 ; tous 6.428 **>** |
| QuotaEntier | P-C | 5 fenêtres (C = 320, W = 64) | 1130 | 7.239 | 64 ; 320 | c2:3 5.696 **>** ; c3:3 2.546 **>** ; c4:3 1.777 **>** ; c8:3 1.555 **>** ; c12:3 1.003 ; tous 6.587 **>** |
| QuotaEntier | P-C | 13 fenêtres (C = 832, W = 64) | 1130 | 7.238 | 73 ; 832 | c2:3 6.599 **>** ; c3:3 2.675 **>** ; c4:3 1.778 **>** ; c8:3 1.556 **>** ; c12:3 1.003 ; tous 7.652 **>** |
| QuotaEntier | P-C | W = 1 (C = 2, 2 fenêtres) | 1130 | 5.889 | 1 ; 2 | c2:3 3.330 **>** ; c3:3 1.302 **>** ; c4:3 1.066 ; c8:3 1.017 ; c12:3 1.002 ; tous 3.867 **>** |
| FenetresParType | G-A | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1130 | — | 2 ; 2 | c2:3 1.074 ; c2:0 1.011 ; tous 1.112 |
| FenetresParType | G-A | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1130 | — | 48 ; 48 | c2:3 1.016 ; c2:0 1.004 ; tous 1.014 |
| FenetresParType | G-A | 2 fenêtres (C = 128, W = 64) | 1130 | — | 128 ; 128 | c2:3 1.056 ; c2:0 1.053 ; tous 1.366 **>** |
| FenetresParType | G-A | 3 fenêtres (C = 192, W = 64) | 1130 | — | 128 ; 128 | c2:3 1.071 ; c2:0 1.069 ; tous 1.386 **>** |
| FenetresParType | G-A | 5 fenêtres (C = 320, W = 64) | 1130 | — | 192 ; 128 | c2:3 1.084 ; c2:0 1.082 ; tous 1.401 **>** |
| FenetresParType | G-A | 13 fenêtres (C = 832, W = 64) | 1130 | — | 239 ; 128 | c2:3 1.095 ; c2:0 1.093 ; tous 1.416 **>** |
| FenetresParType | G-A | W = 1 (C = 2, 2 fenêtres) | 1130 | — | 2 ; 2 | c2:3 1.289 **>** ; c2:0 1.105 ; tous 1.668 **>** |
| FenetresParType | G-C | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1130 | — | 2 ; 2 | c2:3 1.031 ; c2:2 1.037 ; c4:3 1.000 ; c8:0 1.003 ; tous 1.142 |
| FenetresParType | G-C | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1130 | — | 48 ; 48 | c2:3 1.010 ; c2:2 1.008 ; c4:3 1.010 ; c8:0 1.001 ; tous 1.023 |
| FenetresParType | G-C | 2 fenêtres (C = 128, W = 64) | 1130 | — | 128 ; 128 | c2:3 1.055 ; c2:2 1.053 ; c4:3 1.056 ; c8:0 1.051 ; tous 1.864 **>** |
| FenetresParType | G-C | 3 fenêtres (C = 192, W = 64) | 1130 | — | 192 ; 128 | c2:3 1.071 ; c2:2 1.070 ; c4:3 1.072 ; c8:0 1.068 ; tous 2.033 **>** |
| FenetresParType | G-C | 5 fenêtres (C = 320, W = 64) | 1130 | — | 320 ; 128 | c2:3 1.083 ; c2:2 1.082 ; c4:3 1.084 ; c8:0 1.082 ; tous 2.056 **>** |
| FenetresParType | G-C | 13 fenêtres (C = 832, W = 64) | 1130 | — | 448 ; 128 | c2:3 1.094 ; c2:2 1.094 ; c4:3 1.096 ; c8:0 1.094 ; tous 2.077 **>** |
| FenetresParType | G-C | W = 1 (C = 2, 2 fenêtres) | 1130 | — | 2 ; 2 | c2:3 1.203 **>** ; c2:2 1.174 **>** ; c4:3 1.081 ; c8:0 1.050 ; tous 1.958 **>** |
| FenetresParType | P-C | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1130 | — | 2 ; 2 | c2:3 1.182 **>** ; c3:3 1.033 ; c4:3 1.005 ; c8:3 1.009 ; c12:3 1.002 ; tous 1.248 **>** |
| FenetresParType | P-C | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1130 | — | 48 ; 48 | c2:3 1.016 ; c3:3 1.008 ; c4:3 1.008 ; c8:3 1.010 ; c12:3 1.003 ; tous 1.029 |
| FenetresParType | P-C | 2 fenêtres (C = 128, W = 64) | 1130 | — | 128 ; 128 | c2:3 1.057 ; c3:3 1.055 ; c4:3 1.055 ; c8:3 1.057 ; c12:3 1.052 ; tous 1.228 **>** |
| FenetresParType | P-C | 3 fenêtres (C = 192, W = 64) | 1130 | — | 192 ; 128 | c2:3 1.072 ; c3:3 1.074 ; c4:3 1.072 ; c8:3 1.072 ; c12:3 1.068 ; tous 1.245 **>** |
| FenetresParType | P-C | 5 fenêtres (C = 320, W = 64) | 1130 | — | 256 ; 128 | c2:3 1.084 ; c3:3 1.085 ; c4:3 1.084 ; c8:3 1.085 ; c12:3 1.081 ; tous 1.258 **>** |
| FenetresParType | P-C | 13 fenêtres (C = 832, W = 64) | 1130 | — | 320 ; 128 | c2:3 1.094 ; c3:3 1.096 ; c4:3 1.095 ; c8:3 1.096 ; c12:3 1.093 ; tous 1.271 **>** |
| FenetresParType | P-C | W = 1 (C = 2, 2 fenêtres) | 1130 | — | 2 ; 2 | c2:3 1.396 **>** ; c3:3 1.033 ; c4:3 1.066 ; c8:3 1.058 ; c12:3 1.051 ; tous 1.622 **>** |
| VisitesCourtes | G-A | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 142 | 1.125 | 2 ; 2 | c2:3 1.074 ; c2:0 1.011 ; tous 1.112 |
| VisitesCourtes | G-A | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 142 | 1.021 | 48 ; 48 | c2:3 1.020 ; c2:0 1.021 ; tous 1.014 |
| VisitesCourtes | G-A | 2 fenêtres (C = 128, W = 64) | 142 | 1.026 | 128 ; 128 | c2:3 1.056 ; c2:0 1.033 ; tous 1.071 |
| VisitesCourtes | G-A | 3 fenêtres (C = 192, W = 64) | 142 | 1.025 | 192 ; 192 | c2:3 1.067 ; c2:0 1.048 ; tous 1.090 |
| VisitesCourtes | G-A | 5 fenêtres (C = 320, W = 64) | 142 | 1.024 | 320 ; 320 | c2:3 1.077 ; c2:0 1.045 ; tous 1.106 |
| VisitesCourtes | G-A | 13 fenêtres (C = 832, W = 64) | 142 | 1.024 | 832 ; 832 | c2:3 1.084 ; c2:0 1.055 ; tous 1.119 |
| VisitesCourtes | G-A | W = 1 (C = 2, 2 fenêtres) | 142 | 1.125 | 2 ; 2 | c2:3 1.396 **>** ; c2:0 1.706 **>** ; tous 1.112 |
| VisitesCourtes | G-C | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 142 | 1.000 | 2 ; 2 | c2:3 1.031 ; c2:2 1.037 ; c4:3 1.041 ; c8:0 1.002 ; tous 1.142 |
| VisitesCourtes | G-C | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 142 | 1.018 | 48 ; 48 | c2:3 1.031 ; c2:2 1.042 ; c4:3 1.031 ; c8:0 1.045 ; tous 1.023 |
| VisitesCourtes | G-C | 2 fenêtres (C = 128, W = 64) | 142 | 1.020 | 128 ; 128 | c2:3 1.045 ; c2:2 1.032 ; c4:3 1.047 ; c8:0 1.053 ; tous 1.075 |
| VisitesCourtes | G-C | 3 fenêtres (C = 192, W = 64) | 142 | 1.020 | 192 ; 192 | c2:3 1.054 ; c2:2 1.064 ; c4:3 1.050 ; c8:0 1.112 ; tous 1.088 |
| VisitesCourtes | G-C | 5 fenêtres (C = 320, W = 64) | 142 | 1.020 | 320 ; 320 | c2:3 1.081 ; c2:2 1.072 ; c4:3 1.058 ; c8:0 1.093 ; tous 1.102 |
| VisitesCourtes | G-C | 13 fenêtres (C = 832, W = 64) | 142 | 1.020 | 832 ; 832 | c2:3 1.082 ; c2:2 1.078 ; c4:3 1.078 ; c8:0 1.084 ; tous 1.116 |
| VisitesCourtes | G-C | W = 1 (C = 2, 2 fenêtres) | 142 | 1.000 | 2 ; 2 | c2:3 1.074 ; c2:2 1.037 ; c4:3 1.051 ; c8:0 1.019 ; tous 1.142 |
| VisitesCourtes | P-C | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 142 | 1.222 | 2 ; 2 | c2:3 1.182 **>** ; c3:3 1.033 ; c4:3 1.046 ; c8:3 1.034 ; c12:3 1.002 ; tous 1.248 **>** |
| VisitesCourtes | P-C | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 142 | 1.024 | 48 ; 48 | c2:3 1.029 ; c3:3 1.029 ; c4:3 1.044 ; c8:3 1.069 ; c12:3 1.069 ; tous 1.019 |
| VisitesCourtes | P-C | 2 fenêtres (C = 128, W = 64) | 142 | 1.018 | 128 ; 128 | c2:3 1.056 ; c3:3 1.088 ; c4:3 1.142 ; c8:3 1.198 **>** ; c12:3 1.146 ; tous 1.066 |
| VisitesCourtes | P-C | 3 fenêtres (C = 192, W = 64) | 142 | 1.015 | 192 ; 192 | c2:3 1.069 ; c3:3 1.087 ; c4:3 1.140 ; c8:3 1.179 **>** ; c12:3 1.211 **>** ; tous 1.085 |
| VisitesCourtes | P-C | 5 fenêtres (C = 320, W = 64) | 142 | 1.016 | 320 ; 320 | c2:3 1.072 ; c3:3 1.104 ; c4:3 1.105 ; c8:3 1.205 **>** ; c12:3 1.254 **>** ; tous 1.097 |
| VisitesCourtes | P-C | 13 fenêtres (C = 832, W = 64) | 142 | 1.014 | 832 ; 832 | c2:3 1.078 ; c3:3 1.074 ; c4:3 1.168 **>** ; c8:3 1.222 **>** ; c12:3 1.177 **>** ; tous 1.110 |
| VisitesCourtes | P-C | W = 1 (C = 2, 2 fenêtres) | 142 | 1.222 | 2 ; 2 | c2:3 1.396 **>** ; c3:3 1.146 ; c4:3 1.066 ; c8:3 1.017 ; c12:3 1.002 ; tous 1.248 **>** |

## Programmes tirés

200 programmes valides (graines 0 à 199 : 2 à 6 types distincts, cellules {2, 3, 4, 6, 8, 12},
codes 0 à 3, période 16, 32 ou 64, chaque type avec au moins un bloc sur l'écran), fenêtres de
16 chunks (C = 16 × fenêtres), compteur 11, mêmes trois arrivées. « Sous 1,15 » : tous les
récepteurs du programme (chaque type seul et tous les types) sous 1,15.

| Variante | Fenêtres (W = 16) | Programmes sous 1,15 (tous récepteurs) | Pire type seul | Pire « tous les types » | Pire « tous » / actuel | Ouverts au plus (tous ; un type) |
|---|---|---|---|---|---|---|
| Actuel | 1 | 200 / 200 | 1.043 | 1.045 | 1.000 | 16 ; 16 |
| Actuel | 2 | 55 / 200 | 1.504 | 1.077 | 1.000 | 32 ; 32 |
| Actuel | 3 | 38 / 200 | 1.672 | 1.080 | 1.000 | 32 ; 48 |
| Actuel | 5 | 28 / 200 | 1.804 | 1.090 | 1.000 | 32 ; 80 |
| Actuel | 13 | 26 / 200 | 1.926 | 1.099 | 1.000 | 32 ; 208 |
| PassageRobuste | 1 | 200 / 200 | 1.043 | 1.048 | 1.018 | 16 ; 16 |
| PassageRobuste | 2 | 57 / 200 | 1.504 | 1.077 | 1.013 | 32 ; 32 |
| PassageRobuste | 3 | 38 / 200 | 1.685 | 1.088 | 1.016 | 32 ; 48 |
| PassageRobuste | 5 | 29 / 200 | 1.804 | 1.103 | 1.018 | 32 ; 80 |
| PassageRobuste | 13 | 26 / 200 | 1.931 | 1.115 | 1.018 | 32 ; 208 |
| PassageOptimal | 1 | 200 / 200 | 1.043 | 1.050 | 1.018 | 16 ; 16 |
| PassageOptimal | 2 | 60 / 200 | 1.504 | 1.087 | 1.021 | 32 ; 32 |
| PassageOptimal | 3 | 44 / 200 | 1.683 | 1.094 | 1.016 | 32 ; 48 |
| PassageOptimal | 5 | 32 / 200 | 1.803 | 1.108 | 1.019 | 32 ; 80 |
| PassageOptimal | 13 | 30 / 200 | 1.929 | 1.118 | 1.019 | 32 ; 208 |
| QuotaProportionnel | 1 | 124 / 200 | 9.558 | 7.323 | 7.136 | 16 ; 16 |
| QuotaProportionnel | 2 | 26 / 200 | 9.482 | 7.415 | 7.000 | 32 ; 32 |
| QuotaProportionnel | 3 | 15 / 200 | 10.514 | 7.409 | 6.907 | 32 ; 48 |
| QuotaProportionnel | 5 | 12 / 200 | 10.513 | 7.311 | 6.730 | 32 ; 80 |
| QuotaProportionnel | 13 | 10 / 200 | 10.660 | 7.429 | 6.780 | 32 ; 208 |
| QuotaEntier | 1 | 116 / 200 | 4.187 | 5.845 | 5.724 | 16 ; 16 |
| QuotaEntier | 2 | 12 / 200 | 5.848 | 7.975 | 7.529 | 32 ; 32 |
| QuotaEntier | 3 | 4 / 200 | 7.997 | 10.321 | 9.622 | 32 ; 48 |
| QuotaEntier | 5 | 0 / 200 | 9.596 | 13.316 | 12.258 | 32 ; 80 |
| QuotaEntier | 13 | 0 / 200 | 10.308 | 14.357 | 13.104 | 32 ; 208 |
| FenetresParType | 1 | 200 / 200 | 1.032 | 1.045 | 1.009 | 16 ; 16 |
| FenetresParType | 2 | 20 / 200 | 1.068 | 2.796 | 2.636 | 32 ; 32 |
| FenetresParType | 3 | 18 / 200 | 1.080 | 3.144 | 2.932 | 48 ; 32 |
| FenetresParType | 5 | 13 / 200 | 1.088 | 3.456 | 3.186 | 80 ; 32 |
| FenetresParType | 13 | 12 / 200 | 1.097 | 3.523 | 3.217 | 144 ; 32 |
| VisitesCourtes | 1 | 200 / 200 | 1.114 | 1.039 | 1.017 | 16 ; 16 |
| VisitesCourtes | 2 | 189 / 200 | inf | 1.080 | 1.021 | 32 ; 32 |
| VisitesCourtes | 3 | 177 / 200 | inf | 1.095 | 1.022 | 48 ; 48 |
| VisitesCourtes | 5 | 183 / 200 | 1.539 | 1.111 | 1.026 | 80 ; 80 |
| VisitesCourtes | 13 | 173 / 200 | 1.790 | 1.126 | 1.029 | 208 ; 208 |
