> **Note de lecture (ajoutée après relecture, `annoter_lecture.py`)** : l'outil étiquette tous les points « direct » et « REJEU NON VALIDÉ » (option `--nature`). En réalité, ÷1 est la capture réelle (MESURE, aucun flou ajouté) ; ÷1,5, ÷2 et ÷3 sont des réductions de cette capture avec un flou AJOUTÉ de 0 px de sortie et un bruit de 1 code (REJEU NON VALIDÉ, MODULATIONS.md §5). Lecture manuelle, pas un verdict de séance.

# Multirésolution : P1 contre multiplexage spatial (règle MODULATIONS.md §6.1) - REJEU NON VALIDÉ (MODULATIONS.md §5)

Résolutions : ÷1 (3840×2160) : direct, REJEU NON VALIDÉ (MODULATIONS.md §5), retenu pour le verdict ; ÷1,5 (2560×1440) : direct, REJEU NON VALIDÉ (MODULATIONS.md §5), retenu pour le verdict ; ÷2 (1920×1080) : direct, REJEU NON VALIDÉ (MODULATIONS.md §5), retenu pour le verdict ; ÷3 (1280×720) : direct, REJEU NON VALIDÉ (MODULATIONS.md §5), retenu pour le verdict.

Résolutions exigées R (amendement 5) : ÷1, ÷1,5, ÷2, ÷3 (taille(s) non annoncée(s) par probe.json : 960×540 ; R RÉDUIT déclaré par l'appelant (--resolutions) : lecture manuelle, pas un verdict de séance).

Contrôle de dérive (ordre inverse, règle 1) : aucun ordre inverse fourni ; jamais en ÷1,5, ÷3, ÷4 (pas de capture inverse prévue à ces tailles).

## Verdict RS(255,191) dur (amendement 3 : intervalle conservateur par états)

`utile_final` en Kio/s (répétitions cumulées), intervalle à 95 % CONSERVATEUR PAR ÉTATS (Wilson sur m_eff grappes) entre crochets ; entre parenthèses : blocs uniques vérifiés / affichés, m_eff, répétitions.

| Émission | modulation | ÷1 (3840×2160) | ÷1,5 (2560×1440) | ÷2 (1920×1080) | ÷3 (1280×720) |
|---|---|---|---|---|---|
| `bin-c2-rs` | binary | 0,0 [0,0 ; 559,9] (0/3240 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 559,9] (0/3240 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 559,9] (0/3240 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 559,9] (0/3240 ; m_eff 6,0 ; 1 rép.) |
| `bin-c3-rs` | binary | 359,8 [147,0 ; 537,1] (821/1434 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 245,3] (0/1434 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 245,3] (0/1434 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 245,3] (0/1434 ; m_eff 6,0 ; 1 rép.) |
| `bin-c4-rs` | binary | 342,7 [200,2 ; 357,6] (774/810 ; m_eff 6,0 ; 1 rép.) | 302,4 [159,8 ; 348,9] (683/810 ; m_eff 6,0 ; 1 rép.) | 210,7 [87,5 ; 309,4] (476/810 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 140,0] (0/810 ; m_eff 6,0 ; 1 rép.) |
| `bin-c8-rs` | binary | 82,3 [47,4 ; 87,2] (186/198 ; m_eff 6,0 ; 1 rép.) | 76,6 [41,6 ; 86,0] (173/198 ; m_eff 6,0 ; 1 rép.) | 78,4 [43,3 ; 86,5] (177/198 ; m_eff 6,0 ; 1 rép.) | 79,2 [44,2 ; 86,7] (179/198 ; m_eff 6,0 ; 1 rép.) |
| `pam4-c4-rs` | pam | 0,0 [0,0 ; 282,8] (0/1620 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 282,8] (0/1620 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 282,8] (0/1620 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 282,8] (0/1620 ; m_eff 6,0 ; 1 rép.) |
| `p0-c2-rs` | haar_p0 | 292,8 [61,5 ; 849,8] (668/3240 ; m_eff 6,0 ; 1 rép.) | 212,1 [35,3 ; 777,7] (484/3240 ; m_eff 6,0 ; 1 rép.) | 135,4 [15,9 ; 703,5] (309/3240 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 554,3] (0/3240 ; m_eff 6,0 ; 1 rép.) |
| `p1d2-c1-rs` | haar_p1 | 242,4 [14,3 ; 2 499,4] (553/12966 ; m_eff 6,0 ; 1 rép.) | 176,6 [7,8 ; 2 425,7] (403/12966 ; m_eff 6,0 ; 1 rép.) | 65,3 [1,1 ; 2 296,7] (149/12966 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 2 218,2] (0/12966 ; m_eff 6,0 ; 1 rép.) |
| `p1d2-c2-rs` | haar_p1 | 81,4 [6,1 ; 658,7] (182/3240 ; m_eff 6,0 ; 1 rép.) | 73,3 [5,0 ; 650,0] (164/3240 ; m_eff 6,0 ; 1 rép.) | 74,2 [5,2 ; 651,0] (166/3240 ; m_eff 6,0 ; 1 rép.) | 77,8 [5,6 ; 654,8] (174/3240 ; m_eff 6,0 ; 1 rép.) |
| `p1d3-c1-rs` | haar_p1 | 76,7 [1,6 ; 2 310,1] (175/12966 ; m_eff 6,0 ; 1 rép.) | 67,1 [1,2 ; 2 298,7] (153/12966 ; m_eff 6,0 ; 1 rép.) | 69,7 [1,3 ; 2 301,9] (159/12966 ; m_eff 6,0 ; 1 rép.) | 64,4 [1,1 ; 2 295,6] (147/12966 ; m_eff 6,0 ; 1 rép.) |
| `p1d3-c1-fins-rs` | haar_p1 | 0,0 [0,0 ; 2 240,6] (0/12966 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 2 240,6] (0/12966 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 2 240,6] (0/12966 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 2 240,6] (0/12966 ; m_eff 6,0 ; 1 rép.) |
| `mix248-prop-rs` | binary_mix | 30,6 [2,3 ; 249,3] (72/1290 ; m_eff 6,0 ; 1 rép.) | 28,5 [2,0 ; 247,0] (67/1290 ; m_eff 6,0 ; 1 rép.) | 28,5 [2,0 ; 247,0] (67/1290 ; m_eff 6,0 ; 1 rép.) | 28,5 [2,0 ; 247,0] (67/1290 ; m_eff 6,0 ; 1 rép.) |
| `mix248-equi-rs` | binary_mix | 65,3 [18,9 ; 137,7] (149/450 ; m_eff 6,0 ; 1 rép.) | 63,1 [17,8 ; 136,1] (144/450 ; m_eff 6,0 ; 1 rép.) | 62,7 [17,6 ; 135,8] (143/450 ; m_eff 6,0 ; 1 rép.) | 62,7 [17,6 ; 135,8] (143/450 ; m_eff 6,0 ; 1 rép.) |
| `mix1248-prop-rs` | binary_mix | 26,6 [0,6 ; 719,2] (60/3978 ; m_eff 6,0 ; 1 rép.) | 26,6 [0,6 ; 719,2] (60/3978 ; m_eff 6,0 ; 1 rép.) | 26,1 [0,6 ; 718,7] (59/3978 ; m_eff 6,0 ; 1 rép.) | 25,7 [0,6 ; 718,2] (58/3978 ; m_eff 6,0 ; 1 rép.) |
| `mix248-prop-b-rs` | binary_mix | 68,2 [9,6 ; 296,5] (154/1290 ; m_eff 6,0 ; 1 rép.) | 59,8 [7,6 ; 288,2] (135/1290 ; m_eff 6,0 ; 1 rép.) | 39,0 [3,5 ; 267,0] (88/1290 ; m_eff 6,0 ; 1 rép.) | 33,6 [2,6 ; 261,3] (76/1290 ; m_eff 6,0 ; 1 rép.) |

Pour information, intervalle par grappes de Kish de l'amendement 1 - **NON CONSERVATEUR** (retombe sur l'intervalle par blocs quand aucune hétérogénéité n'est observée ; jamais utilisé pour un verdict) :

| Émission | ÷1 | ÷1,5 | ÷2 | ÷3 |
|---|---|---|---|---|
| `bin-c2-rs` | [0,0 ; 1,7] | [0,0 ; 1,7] | [0,0 ; 1,7] | [0,0 ; 1,7] |
| `bin-c3-rs` | [304,0 ; 412,8] | [0,0 ; 1,7] | [0,0 ; 1,7] | [0,0 ; 1,7] |
| `bin-c4-rs` | [332,7 ; 348,9] | [285,7 ; 315,8] | [198,5 ; 222,7] | [0,0 ; 1,7] |
| `bin-c8-rs` | [78,0 ; 84,8] | [65,6 ; 82,5] | [68,3 ; 83,5] | [74,5 ; 82,4] |
| `pam4-c4-rs` | [0,0 ; 1,7] | [0,0 ; 1,7] | [0,0 ; 1,7] | [0,0 ; 1,7] |
| `p0-c2-rs` | [273,5 ; 313,0] | [193,1 ; 232,7] | [120,9 ; 151,5] | [0,0 ; 1,7] |
| `p1d2-c1-rs` | [219,1 ; 267,9] | [158,9 ; 196,3] | [54,6 ; 78,1] | [0,0 ; 1,7] |
| `p1d2-c2-rs` | [70,6 ; 93,7] | [63,2 ; 85,1] | [64,0 ; 86,0] | [67,3 ; 89,9] |
| `p1d3-c1-rs` | [66,2 ; 88,8] | [57,3 ; 78,5] | [59,7 ; 81,3] | [54,9 ; 75,6] |
| `p1d3-c1-fins-rs` | [0,0 ; 1,7] | [0,0 ; 1,7] | [0,0 ; 1,7] | [0,0 ; 1,7] |
| `mix248-prop-rs` | [24,5 ; 38,3] | [22,6 ; 35,9] | [22,6 ; 35,9] | [22,6 ; 35,9] |
| `mix248-equi-rs` | [57,0 ; 74,1] | [54,9 ; 71,9] | [54,5 ; 71,4] | [54,5 ; 71,4] |
| `mix1248-prop-rs` | [20,7 ; 34,1] | [20,7 ; 34,1] | [20,3 ; 33,6] | [19,9 ; 33,1] |
| `mix248-prop-b-rs` | [58,7 ; 78,9] | [50,9 ; 70,0] | [31,8 ; 47,6] | [27,0 ; 41,8] |

Frontière sur les valeurs (sans intervalles, pour information) : `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`.

**Frontière prudente** (dominance à intervalles par états disjoints, émissions complètes, résolutions retenues ÷1, ÷1,5, ÷2, ÷3) : `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`, `pam4-c4-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-rs`, `p1d3-c1-fins-rs`, `mix248-prop-rs`, `mix248-equi-rs`, `mix1248-prop-rs`, `mix248-prop-b-rs`.

- domination de `bin-c8-rs` par `bin-c3-rs` NON ÉTABLIE (amendement 5) : `bin-c8-rs` est devant en valeur en ÷1,5, ÷2, ÷3, écart non significatif (puissance insuffisante).
- domination de `bin-c8-rs` par `bin-c4-rs` NON ÉTABLIE (amendement 5) : `bin-c8-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-equi-rs` par `bin-c3-rs` NON ÉTABLIE (amendement 5) : `mix248-equi-rs` est devant en valeur en ÷1,5, ÷2, ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-equi-rs` par `bin-c4-rs` NON ÉTABLIE (amendement 5) : `mix248-equi-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).

### `p1d2-c2-rs` contre `mix248-prop-rs`, `mix248-equi-rs` - excursion inégale (témoin ± 0,5, B de P1 ± 0,2) - RS dur

Verdict : **non tranché** - contre `mix248-prop-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 ; contre `mix248-equi-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540 ; R RÉDUIT déclaré par l'appelant (--resolutions) : lecture manuelle, pas un verdict de séance)).

- contre `mix248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 265 ; ÷1,5 : P1 devant, 311 ; ÷2 : P1 devant, 301 ; ÷3 : P1 devant, 266.
- contre `mix248-equi-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 2408 ; ÷1,5 : P1 devant, > 5 000 ; ÷2 : P1 devant, 4451 ; ÷3 : P1 devant, 2625.

### `p1d2-c2-rs` contre `mix248-prop-b-rs` - excursion appariée (amendement 2 : témoin aux niveaux de B) - RS dur

Verdict : **non tranché** - contre `mix248-prop-b-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540 ; R RÉDUIT déclaré par l'appelant (--resolutions) : lecture manuelle, pas un verdict de séance)).

- contre `mix248-prop-b-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, > 5 000 ; ÷1,5 : P1 devant, 4818 ; ÷2 : P1 devant, 585 ; ÷3 : P1 devant, 360.

### `p1d3-c1-rs` contre `mix1248-prop-rs` - excursion inégale - RS dur

Verdict : **non tranché** - contre `mix1248-prop-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540 ; R RÉDUIT déclaré par l'appelant (--resolutions) : lecture manuelle, pas un verdict de séance)).

- contre `mix1248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 922 ; ÷1,5 : P1 devant, 1305 ; ÷2 : P1 devant, 1145 ; ÷3 : P1 devant, 1373.

### `p1d3-c1-fins-rs` contre `mix1248-prop-rs` - excursion inégale - RS dur

Verdict : **non tranché** - contre `mix1248-prop-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540 ; R RÉDUIT déclaré par l'appelant (--resolutions) : lecture manuelle, pas un verdict de séance)).

- contre `mix1248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : témoin devant, 1285 ; ÷1,5 : témoin devant, 1285 ; ÷2 : témoin devant, 1307 ; ÷3 : témoin devant, 1330.

## Verdict à codes souples (amendement 4 : meilleur code par classe, validation croisée)

Kio/s, somme sur les classes du meilleur (code, entrelacement aucun|etat) choisi sur une moitié des états et évalué sur l'autre (octets d'information k/8 par bloc correct, CRC non déduit, CODES.md §2.7) ; intervalle CONSERVATEUR par états ; (m_eff ; répétitions). Complète, sans le remplacer, le verdict RS dur. Contrôle de dérive : aucun (pas de codes sur l'ordre inverse).

| Émission | ÷1 | ÷1,5 | ÷2 | ÷3 |
|---|---|---|---|---|
| `bin-c1` | 0,0 [0,0 ; 756,3] (6,0 ; 1 rép.) | ABSENT | ABSENT | ABSENT |
| `bin-c2` | 706,4 [335,2 ; 907,4] (6,0 ; 1 rép.) | ABSENT | ABSENT | ABSENT |
| `bin-c4` | 358,5 [197,6 ; 377,7] (5,3 ; 1 rép.) | ABSENT | ABSENT | ABSENT |
| `pam4-c2` | 0,0 [0,0 ; 380,5] (6,0 ; 1 rép.) | ABSENT | ABSENT | ABSENT |
| `pam4-c4` | 469,7 [269,7 ; 479,5] (5,4 ; 1 rép.) | ABSENT | ABSENT | ABSENT |
| `pam8-c4` | 505,4 [304,2 ; 511,9] (6,0 ; 1 rép.) | ABSENT | ABSENT | ABSENT |
| `p0-c2` | 397,6 [153,8 ; 626,6] (6,0 ; 1 rép.) | ABSENT | ABSENT | ABSENT |
| `p1d2-c1` | 409,3 [78,3 ; 1 304,1] (6,0 ; 1 rép.) | ABSENT | ABSENT | ABSENT |
| `p1d2-c1-forts` | 515,2 [118,2 ; 1 368,5] (6,0 ; 1 rép.) | ABSENT | ABSENT | ABSENT |
| `p1d2-c2` | 188,1 [55,3 ; 390,4] (6,0 ; 1 rép.) | ABSENT | ABSENT | ABSENT |
| `p1d3-c1` | 173,0 [18,6 ; 983,7] (6,0 ; 1 rép.) | ABSENT | ABSENT | ABSENT |
| `p1d3-c1-fins` | 185,5 [20,8 ; 1 006,9] (6,0 ; 1 rép.) | ABSENT | ABSENT | ABSENT |
| `mix248-prop` | 78,4 [21,5 ; 173,9] (6,0 ; 1 rép.) | ABSENT | ABSENT | ABSENT |
| `mix1248-prop` | 98,0 [16,0 ; 366,8] (6,0 ; 1 rép.) | ABSENT | ABSENT | ABSENT |
| `bin-c2-rs` | 945,0 [559,9 ; 972,4] (6,0 ; 1 rép.) | 537,7 [280,4 ; 628,6] (6,0 ; 1 rép.) | 386,6 [195,6 ; 465,8] (6,0 ; 1 rép.) | 0,0 [0,0 ; 190,7] (6,0 ; 1 rép.) |
| `bin-c3-rs` | 528,0 [286,9 ; 591,8] (6,0 ; 1 rép.) | 535,5 [309,6 ; 564,6] (6,0 ; 1 rép.) | 259,8 [99,2 ; 411,8] (5,9 ; 1 rép.) | 212,7 [112,6 ; 243,1] (5,9 ; 1 rép.) |
| `bin-c4-rs` | 405,7 [247,3 ; 405,7] (6,0 ; 1 rép.) | 325,7 [172,2 ; 375,2] (6,0 ; 1 rép.) | 349,6 [195,2 ; 381,3] (6,0 ; 1 rép.) | 311,8 [183,0 ; 323,8] (6,0 ; 1 rép.) |
| `bin-c8-rs` | 101,4 [61,8 ; 101,4] (6,0 ; 1 rép.) | 91,3 [55,6 ; 91,3] (6,0 ; 1 rép.) | 93,0 [53,7 ; 98,0] (6,0 ; 1 rép.) | 101,4 [61,8 ; 101,4] (6,0 ; 1 rép.) |
| `pam4-c4-rs` | 493,0 [300,2 ; 493,6] (6,0 ; 1 rép.) | ABSENT | ABSENT | ABSENT |
| `p0-c2-rs` | 401,6 [155,4 ; 632,9] (6,0 ; 1 rép.) | 361,5 [135,4 ; 588,2] (6,0 ; 1 rép.) | 361,5 [135,4 ; 588,2] (6,0 ; 1 rép.) | 241,0 [78,5 ; 451,2] (6,0 ; 1 rép.) |
| `p1d2-c1-rs` | 318,4 [51,4 ; 1 202,6] (6,0 ; 1 rép.) | 276,4 [40,6 ; 1 146,4] (6,0 ; 1 rép.) | 320,5 [53,5 ; 1 171,7] (6,0 ; 1 rép.) | 241,0 [33,3 ; 1 063,5] (6,0 ; 1 rép.) |
| `p1d2-c2-rs` | 187,1 [53,4 ; 400,1] (6,0 ; 1 rép.) | 159,9 [42,3 ; 368,2] (6,0 ; 1 rép.) | 108,8 [22,0 ; 328,1] (6,0 ; 1 rép.) | 84,3 [14,1 ; 307,3] (6,0 ; 1 rép.) |
| `p1d3-c1-rs` | 158,4 [16,0 ; 955,6] (6,0 ; 1 rép.) | 118,6 [9,4 ; 910,7] (6,0 ; 1 rép.) | 94,8 [6,2 ; 885,9] (6,0 ; 1 rép.) | 79,1 [4,4 ; 867,6] (6,0 ; 1 rép.) |
| `p1d3-c1-fins-rs` | 218,7 [27,8 ; 1 047,8] (6,0 ; 1 rép.) | 158,4 [15,8 ; 970,7] (6,0 ; 1 rép.) | 139,3 [12,4 ; 950,7] (6,0 ; 1 rép.) | 130,8 [11,3 ; 920,2] (6,0 ; 1 rép.) |
| `mix248-prop-rs` | 102,0 [32,8 ; 193,3] (6,0 ; 1 rép.) | 103,1 [34,5 ; 187,6] (6,0 ; 1 rép.) | 97,8 [31,8 ; 183,6] (6,0 ; 1 rép.) | 78,4 [23,5 ; 159,3] (6,0 ; 1 rép.) |
| `mix248-equi-rs` | 119,1 [61,2 ; 141,3] (6,0 ; 1 rép.) | 116,9 [59,6 ; 140,0] (6,0 ; 1 rép.) | 109,6 [53,3 ; 137,2] (6,0 ; 1 rép.) | 99,8 [51,3 ; 118,3] (6,0 ; 1 rép.) |
| `mix1248-prop-rs` | 84,1 [12,4 ; 347,8] (6,0 ; 1 rép.) | 81,4 [11,7 ; 345,3] (6,0 ; 1 rép.) | 77,6 [10,7 ; 341,6] (6,0 ; 1 rép.) | 66,6 [8,5 ; 318,9] (6,0 ; 1 rép.) |
| `mix248-prop-b-rs` | 109,3 [35,7 ; 204,1] (6,0 ; 1 rép.) | 105,0 [32,3 ; 207,9] (6,0 ; 1 rép.) | 130,4 [46,5 ; 222,9] (6,0 ; 1 rép.) | 72,8 [19,5 ; 165,2] (6,0 ; 1 rép.) |

Frontière sur les valeurs (sans intervalles, pour information) : `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `p0-c2-rs`.

**Frontière prudente** (dominance à intervalles par états disjoints, émissions complètes, résolutions retenues ÷1, ÷1,5, ÷2, ÷3) : `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-rs`, `p1d3-c1-fins-rs`, `mix1248-prop-rs`.

- `bin-c8-rs` dominée par `bin-c3-rs`, `bin-c4-rs`, `p0-c2-rs`.
- `mix248-prop-rs` dominée par `bin-c3-rs`, `bin-c4-rs`.
- `mix248-equi-rs` dominée par `bin-c3-rs`, `bin-c4-rs`, `p0-c2-rs`.
- `mix248-prop-b-rs` dominée par `bin-c3-rs`, `bin-c4-rs`.
- domination de `bin-c4-rs` par `bin-c2-rs` NON ÉTABLIE (amendement 5) : `bin-c4-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `bin-c8-rs` par `bin-c2-rs` NON ÉTABLIE (amendement 5) : `bin-c8-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `p1d2-c2-rs` par `bin-c2-rs` NON ÉTABLIE (amendement 5) : `p1d2-c2-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-prop-rs` par `bin-c2-rs` NON ÉTABLIE (amendement 5) : `mix248-prop-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-equi-rs` par `bin-c2-rs` NON ÉTABLIE (amendement 5) : `mix248-equi-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `mix1248-prop-rs` par `bin-c2-rs` NON ÉTABLIE (amendement 5) : `mix1248-prop-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-prop-b-rs` par `bin-c2-rs` NON ÉTABLIE (amendement 5) : `mix248-prop-b-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).

**Émissions incomplètes** (aucun point à une résolution retenue : ni dominantes ni dominées) : `bin-c1` (÷1,5, ÷2, ÷3) ; `bin-c2` (÷1,5, ÷2, ÷3) ; `bin-c4` (÷1,5, ÷2, ÷3) ; `pam4-c2` (÷1,5, ÷2, ÷3) ; `pam4-c4` (÷1,5, ÷2, ÷3) ; `pam8-c4` (÷1,5, ÷2, ÷3) ; `p0-c2` (÷1,5, ÷2, ÷3) ; `p1d2-c1` (÷1,5, ÷2, ÷3) ; `p1d2-c1-forts` (÷1,5, ÷2, ÷3) ; `p1d2-c2` (÷1,5, ÷2, ÷3) ; `p1d3-c1` (÷1,5, ÷2, ÷3) ; `p1d3-c1-fins` (÷1,5, ÷2, ÷3) ; `mix248-prop` (÷1,5, ÷2, ÷3) ; `mix1248-prop` (÷1,5, ÷2, ÷3) ; `pam4-c4-rs` (÷1,5, ÷2, ÷3).

### `p1d2-c2-rs` contre `mix248-prop-rs`, `mix248-equi-rs` - excursion inégale (témoin ± 0,5, B de P1 ± 0,2) - codes souples

Verdict : **non tranché** - contre `mix248-prop-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 ; contre `mix248-equi-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540 ; R RÉDUIT déclaré par l'appelant (--resolutions) : lecture manuelle, pas un verdict de séance)).

- contre `mix248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 74 ; ÷1,5 : P1 devant, 149 ; ÷2 : P1 devant, 3617 ; ÷3 : P1 devant, > 5 000.
- contre `mix248-equi-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 69 ; ÷1,5 : P1 devant, 167 ; ÷2 : témoin devant, > 5 000 ; ÷3 : témoin devant, 1092.

### `p1d2-c2-rs` contre `mix248-prop-b-rs` - excursion appariée (amendement 2 : témoin aux niveaux de B) - codes souples

Verdict : **non tranché** - contre `mix248-prop-b-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540 ; R RÉDUIT déclaré par l'appelant (--resolutions) : lecture manuelle, pas un verdict de séance)).

- contre `mix248-prop-b-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 93 ; ÷1,5 : P1 devant, 179 ; ÷2 : témoin devant, 1129 ; ÷3 : P1 devant, 2742.

### `p1d3-c1-rs` contre `mix1248-prop-rs` - excursion inégale - codes souples

Verdict : **non tranché** - contre `mix1248-prop-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540 ; R RÉDUIT déclaré par l'appelant (--resolutions) : lecture manuelle, pas un verdict de séance)).

- contre `mix1248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 343 ; ÷1,5 : P1 devant, 1193 ; ÷2 : P1 devant, 4969 ; ÷3 : P1 devant, > 5 000.

### `p1d3-c1-fins-rs` contre `mix1248-prop-rs` - excursion inégale - codes souples

Verdict : **non tranché** - contre `mix1248-prop-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540 ; R RÉDUIT déclaré par l'appelant (--resolutions) : lecture manuelle, pas un verdict de séance)).

- contre `mix1248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 125 ; ÷1,5 : P1 devant, 319 ; ÷2 : P1 devant, 458 ; ÷3 : P1 devant, 371.

Codes choisis (classe : code choisi sur les états impairs → évalué sur les pairs | choisi sur les pairs → évalué sur les impairs ; « défaut » = aucun code ne décodait sur la moitié de sélection, le plus robuste de la liste) :

- ÷1 `bin-c1` : * : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1 `bin-c2` : * : LDPC(16128,8064) aucun | LDPC(16128,8064) etat.
- ÷1 `bin-c4` : * : LDPC(16128,12096) etat | LDPC(16128,13440) etat.
- ÷1 `pam4-c2` : * : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1 `pam4-c4` : * : LDPC(2016,1008) etat | LDPC(16128,8064) etat.
- ÷1 `pam8-c4` : * : LDPC(2016,672) etat | LDPC(2016,672) etat.
- ÷1 `p0-c2` : B : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1 `p1d2-c1` : B : LDPC(2016,1680) etat | LDPC(16128,13440) etat ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1 `p1d2-c1-forts` : B : LDPC(16128,12096) etat | LDPC(16128,12096) etat ; E1 : LDPC(2016,504) aucun | LDPC(2016,504) aucun ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1 `p1d2-c2` : B : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; E1 : LDPC(2016,504) etat | LDPC(2016,504) etat ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1 `p1d3-c1` : B : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; E1 : LDPC(2016,504) etat | LDPC(2016,504) etat ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E3 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1 `p1d3-c1-fins` : B : LDPC(16128,8064) etat | LDPC(16128,8064) etat ; E1 : LDPC(2016,1008) aucun | LDPC(2016,1008) aucun ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E3 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1 `mix248-prop` : 8px : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; 4px : LDPC(16128,10752) etat | LDPC(2016,672) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1 `mix1248-prop` : 8px : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; 4px : LDPC(2016,1344) etat | LDPC(2016,1344) etat ; 2px : LDPC(2016,504) aucun | LDPC(2016,504) aucun ; 1px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1 `bin-c2-rs` : * : LDPC(16128,8064) etat | LDPC(16128,8064) etat.
- ÷1 `bin-c3-rs` : * : LDPC(16128,12096) etat | LDPC(16128,10752) etat.
- ÷1 `bin-c4-rs` : * : LDPC(16128,13440) etat | LDPC(16128,13440) etat.
- ÷1 `bin-c8-rs` : * : LDPC(2016,1680) etat | LDPC(2016,1680) etat.
- ÷1 `pam4-c4-rs` : * : LDPC(2016,1008) etat | LDPC(2016,1008) etat.
- ÷1 `p0-c2-rs` : B : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1 `p1d2-c1-rs` : B : LDPC(2016,1680) etat | LDPC(2016,1680) aucun ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1 `p1d2-c2-rs` : B : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; E1 : LDPC(2016,504) etat | LDPC(16128,5376) etat ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1 `p1d3-c1-rs` : B : LDPC(2016,1512) etat | LDPC(2016,1512) etat ; E1 : LDPC(16128,4032) etat | LDPC(2016,504) etat ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E3 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1 `p1d3-c1-fins-rs` : B : LDPC(2016,1008) etat | LDPC(2016,1008) etat ; E1 : LDPC(2016,1008) etat | LDPC(16128,8064) etat ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E3 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1 `mix248-prop-rs` : 8px : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; 4px : LDPC(2016,1344) etat | LDPC(2016,1008) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1 `mix248-equi-rs` : 8px : RS(255,223) dur etat | LDPC(2016,1680) etat ; 4px : LDPC(2016,1008) etat | LDPC(2016,1008) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1 `mix1248-prop-rs` : 8px : RS(255,223) dur aucun | RS(255,223) dur aucun ; 4px : LDPC(2016,1008) etat | LDPC(2016,1344) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; 1px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1 `mix248-prop-b-rs` : 8px : RS(255,213) dur aucun | RS(255,223) dur etat ; 4px : LDPC(2016,1344) etat | LDPC(2016,1008) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun.
- ÷1,5 `bin-c2-rs` : * : LDPC(16128,5376) etat | LDPC(16128,5376) etat.
- ÷1,5 `bin-c3-rs` : * : LDPC(16128,10752) etat | LDPC(16128,10752) etat.
- ÷1,5 `bin-c4-rs` : * : LDPC(16128,13440) etat | LDPC(16128,12096) etat.
- ÷1,5 `bin-c8-rs` : * : LDPC(2016,1512) etat | LDPC(2016,1512) etat.
- ÷1,5 `p0-c2-rs` : B : LDPC(2016,1512) etat | LDPC(2016,1512) etat ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1,5 `p1d2-c1-rs` : B : LDPC(16128,12096) etat | LDPC(2016,1512) aucun ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1,5 `p1d2-c2-rs` : B : LDPC(2016,1512) etat | LDPC(2016,1512) etat ; E1 : LDPC(2016,504) etat | LDPC(16128,4032) etat ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1,5 `p1d3-c1-rs` : B : LDPC(2016,1344) etat | LDPC(2016,1344) etat ; E1 : LDPC(2016,504) aucun | LDPC(2016,504) aucun ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E3 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1,5 `p1d3-c1-fins-rs` : B : LDPC(2016,1008) etat | LDPC(2016,672) etat ; E1 : LDPC(16128,8064) etat | LDPC(2016,672) etat ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E3 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1,5 `mix248-prop-rs` : 8px : LDPC(2016,1680) etat | LDPC(2016,1512) etat ; 4px : LDPC(2016,1008) etat | LDPC(2016,1008) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1,5 `mix248-equi-rs` : 8px : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; 4px : LDPC(2016,1008) etat | LDPC(2016,1008) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1,5 `mix1248-prop-rs` : 8px : RS(255,223) dur aucun | RS(255,223) dur aucun ; 4px : LDPC(2016,1008) etat | LDPC(2016,1344) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; 1px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1,5 `mix248-prop-b-rs` : 8px : RS(255,213) dur aucun | RS(255,213) dur aucun ; 4px : LDPC(16128,12096) etat | LDPC(16128,10752) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `bin-c2-rs` : * : LDPC(16128,4032) etat | LDPC(16128,4032) etat.
- ÷2 `bin-c3-rs` : * : LDPC(2016,1008) etat | LDPC(16128,10752) etat.
- ÷2 `bin-c4-rs` : * : LDPC(16128,13440) etat | LDPC(16128,12096) etat.
- ÷2 `bin-c8-rs` : * : LDPC(16128,13440) etat | LDPC(2016,1680) etat.
- ÷2 `p0-c2-rs` : B : LDPC(16128,12096) etat | LDPC(16128,12096) etat ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `p1d2-c1-rs` : B : LDPC(2016,1344) etat | LDPC(16128,10752) etat ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `p1d2-c2-rs` : B : LDPC(2016,1512) etat | LDPC(16128,13440) etat ; E1 : LDPC(2016,504) aucun | LDPC(2016,504) aucun ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `p1d3-c1-rs` : B : LDPC(2016,1344) etat | LDPC(16128,12096) etat ; E1 : LDPC(2016,504) aucun | LDPC(2016,504) aucun ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E3 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `p1d3-c1-fins-rs` : B : LDPC(2016,1008) etat | LDPC(2016,672) etat ; E1 : LDPC(16128,8064) etat | LDPC(2016,672) etat ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E3 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `mix248-prop-rs` : 8px : LDPC(2016,1680) etat | LDPC(2016,1512) etat ; 4px : LDPC(2016,1008) etat | LDPC(16128,8064) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `mix248-equi-rs` : 8px : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; 4px : LDPC(2016,1008) aucun | LDPC(2016,1008) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `mix1248-prop-rs` : 8px : RS(255,223) dur aucun | RS(255,223) dur aucun ; 4px : LDPC(2016,1008) etat | LDPC(2016,1344) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; 1px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `mix248-prop-b-rs` : 8px : RS(255,213) dur aucun | RS(255,213) dur aucun ; 4px : LDPC(2016,1344) etat | LDPC(16128,10752) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `bin-c2-rs` : * : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `bin-c3-rs` : * : LDPC(16128,5376) etat | LDPC(2016,504) etat.
- ÷3 `bin-c4-rs` : * : LDPC(16128,10752) etat | LDPC(16128,10752) etat.
- ÷3 `bin-c8-rs` : * : LDPC(2016,1680) etat | LDPC(2016,1680) etat.
- ÷3 `p0-c2-rs` : B : LDPC(2016,1008) etat | LDPC(2016,1008) etat ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `p1d2-c1-rs` : B : LDPC(16128,8064) etat | LDPC(16128,8064) etat ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `p1d2-c2-rs` : B : LDPC(2016,1512) etat | LDPC(2016,1680) etat ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `p1d3-c1-rs` : B : LDPC(2016,1344) etat | LDPC(2016,1344) etat ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E3 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `p1d3-c1-fins-rs` : B : LDPC(2016,672) etat | LDPC(2016,672) etat ; E1 : LDPC(16128,5376) etat | LDPC(2016,504) etat ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E3 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `mix248-prop-rs` : 8px : LDPC(2016,1512) etat | LDPC(2016,1680) etat ; 4px : LDPC(2016,672) etat | LDPC(2016,672) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `mix248-equi-rs` : 8px : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; 4px : LDPC(2016,504) etat | LDPC(2016,504) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `mix1248-prop-rs` : 8px : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; 4px : LDPC(2016,672) etat | LDPC(2016,672) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; 1px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `mix248-prop-b-rs` : 8px : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; 4px : LDPC(16128,8064) etat | LDPC(2016,672) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).

## Information (explication, pas critère)

`information_bit_s` en Kio/s (borne sans code, METRIQUES.md §2 ; moyenne des répétitions pondérée par la durée).

| Condition | ÷1 | ÷1,5 | ÷2 | ÷3 |
|---|---|---|---|---|
| `aplats-9` | 0,0 | 0,0 | 0,0 | 0,0 |
| `bin-c1` | 1 163,4 | 749,2 | 541,0 | 235,6 |
| `bin-c2` | 1 271,7 | 896,1 | 687,9 | 315,0 |
| `bin-c4` | 464,1 | 454,4 | 443,5 | 340,9 |
| `pam4-c2` | 1 001,9 | 736,9 | 583,5 | 293,2 |
| `pam4-c4` | 682,9 | 617,6 | 569,4 | 374,8 |
| `pam8-c4` | 904,4 | 785,2 | 703,5 | 436,7 |
| `p0-c2` | 693,4 | 568,3 | 505,4 | 348,1 |
| `p1d2-c1` | 623,2 | 527,6 | 473,0 | 304,8 |
| `p1d2-c1-forts` | 870,5 | 697,2 | 579,1 | 321,4 |
| `p1d2-c2` | 290,6 | 257,8 | 236,2 | 168,2 |
| `p1d3-c1` | 277,6 | 244,3 | 226,7 | 162,1 |
| `p1d3-c1-fins` | 382,5 | 351,5 | 341,8 | 240,9 |
| `mix248-prop` | 235,3 | 233,0 | 224,5 | 168,5 |
| `mix1248-prop` | 256,0 | 233,1 | 217,4 | 157,0 |
| `bin-c2-rs` | 1 246,8 | 903,6 | 715,4 | 336,2 |
| `bin-c3-rs` | 751,9 | 696,5 | 634,9 | 386,8 |
| `bin-c4-rs` | 471,1 | 461,4 | 460,5 | 376,7 |
| `bin-c8-rs` | 118,5 | 113,1 | 115,0 | 115,8 |
| `pam4-c4-rs` | 711,2 | 625,0 | 581,4 | 392,7 |
| `p0-c2-rs` | 697,9 | 545,4 | 487,2 | 340,6 |
| `p1d2-c1-rs` | 616,9 | 494,7 | 454,2 | 315,8 |
| `p1d2-c2-rs` | 309,5 | 262,9 | 242,1 | 178,9 |
| `p1d3-c1-rs` | 268,5 | 220,4 | 207,5 | 149,7 |
| `p1d3-c1-fins-rs` | 390,4 | 360,5 | 341,8 | 248,5 |
| `mix248-prop-rs` | 238,8 | 219,1 | 207,5 | 154,5 |
| `mix248-equi-rs` | 172,2 | 165,8 | 161,6 | 139,3 |
| `mix1248-prop-rs` | 227,5 | 217,4 | 205,3 | 152,9 |
| `mix248-prop-b-rs` | 249,3 | 238,2 | 225,2 | 169,5 |
