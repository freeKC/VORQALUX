> **Note de lecture (ajoutée après relecture, `annoter_lecture.py`)** : l'outil étiquette tous les points « direct » et « REJEU NON VALIDÉ » (option `--nature`). En réalité, ÷1 est la capture réelle (MESURE, aucun flou ajouté) ; ÷1,5, ÷2 et ÷3 sont des réductions de cette capture avec un flou AJOUTÉ de 0.8 px de sortie et un bruit de 1 code (REJEU NON VALIDÉ, MODULATIONS.md §5). Lecture manuelle, pas un verdict de séance.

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
| `bin-c4-rs` | binary | 342,7 [200,2 ; 357,6] (774/810 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 140,0] (0/810 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 140,0] (0/810 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 140,0] (0/810 ; m_eff 6,0 ; 1 rép.) |
| `bin-c8-rs` | binary | 82,3 [47,4 ; 87,2] (186/198 ; m_eff 6,0 ; 1 rép.) | 80,1 [45,1 ; 86,8] (181/198 ; m_eff 6,0 ; 1 rép.) | 73,9 [39,1 ; 85,3] (167/198 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 34,2] (0/198 ; m_eff 6,0 ; 1 rép.) |
| `pam4-c4-rs` | pam | 0,0 [0,0 ; 282,8] (0/1620 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 282,8] (0/1620 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 282,8] (0/1620 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 282,8] (0/1620 ; m_eff 6,0 ; 1 rép.) |
| `p0-c2-rs` | haar_p0 | 292,8 [61,5 ; 849,8] (668/3240 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 554,3] (0/3240 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 554,3] (0/3240 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 554,3] (0/3240 ; m_eff 6,0 ; 1 rép.) |
| `p1d2-c1-rs` | haar_p1 | 242,4 [14,3 ; 2 499,4] (553/12966 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 2 218,2] (0/12966 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 2 218,2] (0/12966 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 2 218,2] (0/12966 ; m_eff 6,0 ; 1 rép.) |
| `p1d2-c2-rs` | haar_p1 | 81,4 [6,1 ; 658,7] (182/3240 ; m_eff 6,0 ; 1 rép.) | 64,8 [4,0 ; 640,7] (145/3240 ; m_eff 6,0 ; 1 rép.) | 51,0 [2,5 ; 625,2] (114/3240 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 565,6] (0/3240 ; m_eff 6,0 ; 1 rép.) |
| `p1d3-c1-rs` | haar_p1 | 76,7 [1,6 ; 2 310,1] (175/12966 ; m_eff 6,0 ; 1 rép.) | 55,7 [0,8 ; 2 285,2] (127/12966 ; m_eff 6,0 ; 1 rép.) | 41,6 [0,5 ; 2 268,5] (95/12966 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 2 218,2] (0/12966 ; m_eff 6,0 ; 1 rép.) |
| `p1d3-c1-fins-rs` | haar_p1 | 0,0 [0,0 ; 2 240,6] (0/12966 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 2 240,6] (0/12966 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 2 240,6] (0/12966 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 2 240,6] (0/12966 ; m_eff 6,0 ; 1 rép.) |
| `mix248-prop-rs` | binary_mix | 30,6 [2,3 ; 249,3] (72/1290 ; m_eff 6,0 ; 1 rép.) | 30,2 [2,2 ; 248,9] (71/1290 ; m_eff 6,0 ; 1 rép.) | 30,2 [2,2 ; 248,9] (71/1290 ; m_eff 6,0 ; 1 rép.) | 8,9 [0,2 ; 224,9] (21/1290 ; m_eff 6,0 ; 1 rép.) |
| `mix248-equi-rs` | binary_mix | 65,3 [18,9 ; 137,7] (149/450 ; m_eff 6,0 ; 1 rép.) | 62,2 [17,4 ; 135,4] (142/450 ; m_eff 6,0 ; 1 rép.) | 57,0 [15,1 ; 131,4] (130/450 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 77,0] (0/450 ; m_eff 6,0 ; 1 rép.) |
| `mix1248-prop-rs` | binary_mix | 26,6 [0,6 ; 719,2] (60/3978 ; m_eff 6,0 ; 1 rép.) | 26,1 [0,6 ; 718,7] (59/3978 ; m_eff 6,0 ; 1 rép.) | 26,1 [0,6 ; 718,7] (59/3978 ; m_eff 6,0 ; 1 rép.) | 17,7 [0,3 ; 708,7] (40/3978 ; m_eff 6,0 ; 1 rép.) |
| `mix248-prop-b-rs` | binary_mix | 68,2 [9,6 ; 296,5] (154/1290 ; m_eff 6,0 ; 1 rép.) | 33,6 [2,6 ; 261,3] (76/1290 ; m_eff 6,0 ; 1 rép.) | 34,5 [2,8 ; 262,3] (78/1290 ; m_eff 6,0 ; 1 rép.) | 21,7 [1,2 ; 248,2] (49/1290 ; m_eff 6,0 ; 1 rép.) |

Pour information, intervalle par grappes de Kish de l'amendement 1 - **NON CONSERVATEUR** (retombe sur l'intervalle par blocs quand aucune hétérogénéité n'est observée ; jamais utilisé pour un verdict) :

| Émission | ÷1 | ÷1,5 | ÷2 | ÷3 |
|---|---|---|---|---|
| `bin-c2-rs` | [0,0 ; 1,7] | [0,0 ; 1,7] | [0,0 ; 1,7] | [0,0 ; 1,7] |
| `bin-c3-rs` | [304,0 ; 412,8] | [0,0 ; 1,7] | [0,0 ; 1,7] | [0,0 ; 1,7] |
| `bin-c4-rs` | [332,7 ; 348,9] | [0,0 ; 1,7] | [0,0 ; 1,7] | [0,0 ; 1,7] |
| `bin-c8-rs` | [78,0 ; 84,8] | [71,8 ; 84,3] | [57,4 ; 82,3] | [0,0 ; 1,7] |
| `pam4-c4-rs` | [0,0 ; 1,7] | [0,0 ; 1,7] | [0,0 ; 1,7] | [0,0 ; 1,7] |
| `p0-c2-rs` | [273,5 ; 313,0] | [0,0 ; 1,7] | [0,0 ; 1,7] | [0,0 ; 1,7] |
| `p1d2-c1-rs` | [219,1 ; 267,9] | [0,0 ; 1,7] | [0,0 ; 1,7] | [0,0 ; 1,7] |
| `p1d2-c2-rs` | [70,6 ; 93,7] | [55,3 ; 76,0] | [42,6 ; 61,0] | [0,0 ; 1,7] |
| `p1d3-c1-rs` | [66,2 ; 88,8] | [46,8 ; 66,2] | [34,1 ; 50,8] | [0,0 ; 1,7] |
| `p1d3-c1-fins-rs` | [0,0 ; 1,7] | [0,0 ; 1,7] | [0,0 ; 1,7] | [0,0 ; 1,7] |
| `mix248-prop-rs` | [24,5 ; 38,3] | [24,1 ; 37,8] | [24,1 ; 37,8] | [5,9 ; 13,6] |
| `mix248-equi-rs` | [57,0 ; 74,1] | [54,1 ; 71,0] | [49,1 ; 65,6] | [0,0 ; 1,7] |
| `mix1248-prop-rs` | [20,7 ; 34,1] | [20,3 ; 33,6] | [20,3 ; 33,6] | [13,0 ; 24,1] |
| `mix248-prop-b-rs` | [58,7 ; 78,9] | [27,0 ; 41,8] | [27,8 ; 42,7] | [15,2 ; 30,9] |

Frontière sur les valeurs (sans intervalles, pour information) : `bin-c3-rs`, `bin-c8-rs`, `mix248-prop-b-rs`.

**Frontière prudente** (dominance à intervalles par états disjoints, émissions complètes, résolutions retenues ÷1, ÷1,5, ÷2, ÷3) : `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`, `pam4-c4-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-rs`, `p1d3-c1-fins-rs`, `mix248-prop-rs`, `mix248-equi-rs`, `mix1248-prop-rs`, `mix248-prop-b-rs`.

- domination de `bin-c8-rs` par `bin-c3-rs` NON ÉTABLIE (amendement 5) : `bin-c8-rs` est devant en valeur en ÷1,5, ÷2, écart non significatif (puissance insuffisante).
- domination de `bin-c8-rs` par `bin-c4-rs` NON ÉTABLIE (amendement 5) : `bin-c8-rs` est devant en valeur en ÷1,5, ÷2, écart non significatif (puissance insuffisante).
- domination de `mix248-equi-rs` par `bin-c3-rs` NON ÉTABLIE (amendement 5) : `mix248-equi-rs` est devant en valeur en ÷1,5, ÷2, écart non significatif (puissance insuffisante).
- domination de `mix248-equi-rs` par `bin-c4-rs` NON ÉTABLIE (amendement 5) : `mix248-equi-rs` est devant en valeur en ÷1,5, ÷2, écart non significatif (puissance insuffisante).

### `p1d2-c2-rs` contre `mix248-prop-rs`, `mix248-equi-rs` - excursion inégale (témoin ± 0,5, B de P1 ± 0,2) - RS dur

Verdict : **non tranché** - contre `mix248-prop-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 ; contre `mix248-equi-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540 ; R RÉDUIT déclaré par l'appelant (--resolutions) : lecture manuelle, pas un verdict de séance)).

- contre `mix248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 265 ; ÷1,5 : P1 devant, 498 ; ÷2 : P1 devant, 1226 ; ÷3 : témoin devant, 1002.
- contre `mix248-equi-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 2408 ; ÷1,5 : P1 devant, > 5 000 ; ÷2 : témoin devant, > 5 000.

### `p1d2-c2-rs` contre `mix248-prop-b-rs` - excursion appariée (amendement 2 : témoin aux niveaux de B) - RS dur

Verdict : **non tranché** - contre `mix248-prop-b-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540 ; R RÉDUIT déclaré par l'appelant (--resolutions) : lecture manuelle, pas un verdict de séance)).

- contre `mix248-prop-b-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, > 5 000 ; ÷1,5 : P1 devant, 655 ; ÷2 : P1 devant, 2123 ; ÷3 : témoin devant, 413.

### `p1d3-c1-rs` contre `mix1248-prop-rs` - excursion inégale - RS dur

Verdict : **non tranché** - contre `mix1248-prop-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540 ; R RÉDUIT déclaré par l'appelant (--resolutions) : lecture manuelle, pas un verdict de séance)).

- contre `mix1248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 922 ; ÷1,5 : P1 devant, 2195 ; ÷2 : P1 devant, > 5 000 ; ÷3 : témoin devant, 1914.

### `p1d3-c1-fins-rs` contre `mix1248-prop-rs` - excursion inégale - RS dur

Verdict : **non tranché** - contre `mix1248-prop-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540 ; R RÉDUIT déclaré par l'appelant (--resolutions) : lecture manuelle, pas un verdict de séance)).

- contre `mix1248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : témoin devant, 1285 ; ÷1,5 : témoin devant, 1307 ; ÷2 : témoin devant, 1307 ; ÷3 : témoin devant, 1930.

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
| `bin-c2-rs` | 945,0 [559,9 ; 972,4] (6,0 ; 1 rép.) | 0,0 [0,0 ; 190,7] (6,0 ; 1 rép.) | 0,0 [0,0 ; 190,7] (6,0 ; 1 rép.) | 0,0 [0,0 ; 190,7] (6,0 ; 1 rép.) |
| `bin-c3-rs` | 528,0 [286,9 ; 591,8] (6,0 ; 1 rép.) | 226,4 [114,7 ; 272,5] (6,0 ; 1 rép.) | 95,7 [33,6 ; 166,0] (6,0 ; 1 rép.) | 0,0 [0,0 ; 83,7] (6,0 ; 1 rép.) |
| `bin-c4-rs` | 405,7 [247,3 ; 405,7] (6,0 ; 1 rép.) | 243,4 [148,4 ; 243,4] (6,0 ; 1 rép.) | 140,8 [63,9 ; 186,2] (5,8 ; 1 rép.) | 10,9 [1,2 ; 59,6] (6,0 ; 1 rép.) |
| `bin-c8-rs` | 101,4 [61,8 ; 101,4] (6,0 ; 1 rép.) | 101,4 [61,8 ; 101,4] (6,0 ; 1 rép.) | 62,8 [29,3 ; 81,5] (5,9 ; 1 rép.) | 9,0 [1,3 ; 34,4] (5,0 ; 1 rép.) |
| `pam4-c4-rs` | 493,0 [300,2 ; 493,6] (6,0 ; 1 rép.) | ABSENT | ABSENT | ABSENT |
| `p0-c2-rs` | 401,6 [155,4 ; 632,9] (6,0 ; 1 rép.) | 224,4 [66,9 ; 458,5] (6,0 ; 1 rép.) | 154,4 [39,3 ; 369,5] (6,0 ; 1 rép.) | 9,9 [0,3 ; 200,6] (6,0 ; 1 rép.) |
| `p1d2-c1-rs` | 318,4 [51,4 ; 1 202,6] (6,0 ; 1 rép.) | 241,0 [33,3 ; 1 063,5] (6,0 ; 1 rép.) | 160,6 [16,5 ; 951,0] (6,0 ; 1 rép.) | 9,6 [0,1 ; 767,6] (6,0 ; 1 rép.) |
| `p1d2-c2-rs` | 187,1 [53,4 ; 400,1] (6,0 ; 1 rép.) | 73,5 [11,2 ; 293,1] (6,0 ; 1 rép.) | 80,5 [13,1 ; 300,6] (6,0 ; 1 rép.) | 31,3 [2,5 ; 240,6] (6,0 ; 1 rép.) |
| `p1d3-c1-rs` | 158,4 [16,0 ; 955,6] (6,0 ; 1 rép.) | 69,4 [3,4 ; 858,7] (6,0 ; 1 rép.) | 79,1 [4,4 ; 867,6] (6,0 ; 1 rép.) | 16,5 [0,2 ; 795,5] (6,0 ; 1 rép.) |
| `p1d3-c1-fins-rs` | 218,7 [27,8 ; 1 047,8] (6,0 ; 1 rép.) | 150,0 [14,5 ; 943,8] (6,0 ; 1 rép.) | 105,7 [7,7 ; 884,8] (6,0 ; 1 rép.) | 6,9 [0,0 ; 771,9] (6,0 ; 1 rép.) |
| `mix248-prop-rs` | 102,0 [32,8 ; 193,3] (6,0 ; 1 rép.) | 83,3 [25,9 ; 163,7] (6,0 ; 1 rép.) | 69,7 [20,0 ; 148,2] (6,0 ; 1 rép.) | 14,9 [1,5 ; 91,3] (6,0 ; 1 rép.) |
| `mix248-equi-rs` | 119,1 [61,2 ; 141,3] (6,0 ; 1 rép.) | 98,5 [50,2 ; 117,9] (6,0 ; 1 rép.) | 62,0 [24,3 ; 96,4] (6,0 ; 1 rép.) | 38,8 [12,4 ; 73,9] (6,0 ; 1 rép.) |
| `mix1248-prop-rs` | 84,1 [12,4 ; 347,8] (6,0 ; 1 rép.) | 66,0 [8,3 ; 318,4] (6,0 ; 1 rép.) | 61,1 [7,3 ; 313,3] (6,0 ; 1 rép.) | 23,9 [1,3 ; 268,0] (6,0 ; 1 rép.) |
| `mix248-prop-b-rs` | 109,3 [35,7 ; 204,1] (6,0 ; 1 rép.) | 87,1 [26,3 ; 175,9] (6,0 ; 1 rép.) | 78,6 [23,0 ; 163,9] (6,0 ; 1 rép.) | 21,3 [2,5 ; 108,8] (6,0 ; 1 rép.) |

Frontière sur les valeurs (sans intervalles, pour information) : `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `mix248-equi-rs`, `mix248-prop-b-rs`.

**Frontière prudente** (dominance à intervalles par états disjoints, émissions complètes, résolutions retenues ÷1, ÷1,5, ÷2, ÷3) : `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-rs`, `p1d3-c1-fins-rs`, `mix248-prop-rs`, `mix248-equi-rs`, `mix1248-prop-rs`, `mix248-prop-b-rs`.

- `bin-c8-rs` dominée par `p0-c2-rs`.
- domination de `bin-c4-rs` par `bin-c2-rs` NON ÉTABLIE (amendement 5) : `bin-c4-rs` est devant en valeur en ÷1,5, ÷2, ÷3, écart non significatif (puissance insuffisante).
- domination de `bin-c8-rs` par `bin-c2-rs` NON ÉTABLIE (amendement 5) : `bin-c8-rs` est devant en valeur en ÷1,5, ÷2, ÷3, écart non significatif (puissance insuffisante).
- domination de `bin-c8-rs` par `bin-c3-rs` NON ÉTABLIE (amendement 5) : `bin-c8-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `p1d2-c2-rs` par `bin-c2-rs` NON ÉTABLIE (amendement 5) : `p1d2-c2-rs` est devant en valeur en ÷1,5, ÷2, ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-prop-rs` par `bin-c2-rs` NON ÉTABLIE (amendement 5) : `mix248-prop-rs` est devant en valeur en ÷1,5, ÷2, ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-prop-rs` par `bin-c3-rs` NON ÉTABLIE (amendement 5) : `mix248-prop-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-prop-rs` par `bin-c4-rs` NON ÉTABLIE (amendement 5) : `mix248-prop-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-equi-rs` par `bin-c2-rs` NON ÉTABLIE (amendement 5) : `mix248-equi-rs` est devant en valeur en ÷1,5, ÷2, ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-equi-rs` par `bin-c3-rs` NON ÉTABLIE (amendement 5) : `mix248-equi-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-equi-rs` par `bin-c4-rs` NON ÉTABLIE (amendement 5) : `mix248-equi-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-equi-rs` par `p0-c2-rs` NON ÉTABLIE (amendement 5) : `mix248-equi-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `mix1248-prop-rs` par `bin-c2-rs` NON ÉTABLIE (amendement 5) : `mix1248-prop-rs` est devant en valeur en ÷1,5, ÷2, ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-prop-b-rs` par `bin-c2-rs` NON ÉTABLIE (amendement 5) : `mix248-prop-b-rs` est devant en valeur en ÷1,5, ÷2, ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-prop-b-rs` par `bin-c3-rs` NON ÉTABLIE (amendement 5) : `mix248-prop-b-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-prop-b-rs` par `bin-c4-rs` NON ÉTABLIE (amendement 5) : `mix248-prop-b-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).

**Émissions incomplètes** (aucun point à une résolution retenue : ni dominantes ni dominées) : `bin-c1` (÷1,5, ÷2, ÷3) ; `bin-c2` (÷1,5, ÷2, ÷3) ; `bin-c4` (÷1,5, ÷2, ÷3) ; `pam4-c2` (÷1,5, ÷2, ÷3) ; `pam4-c4` (÷1,5, ÷2, ÷3) ; `pam8-c4` (÷1,5, ÷2, ÷3) ; `p0-c2` (÷1,5, ÷2, ÷3) ; `p1d2-c1` (÷1,5, ÷2, ÷3) ; `p1d2-c1-forts` (÷1,5, ÷2, ÷3) ; `p1d2-c2` (÷1,5, ÷2, ÷3) ; `p1d3-c1` (÷1,5, ÷2, ÷3) ; `p1d3-c1-fins` (÷1,5, ÷2, ÷3) ; `mix248-prop` (÷1,5, ÷2, ÷3) ; `mix1248-prop` (÷1,5, ÷2, ÷3) ; `pam4-c4-rs` (÷1,5, ÷2, ÷3).

### `p1d2-c2-rs` contre `mix248-prop-rs`, `mix248-equi-rs` - excursion inégale (témoin ± 0,5, B de P1 ± 0,2) - codes souples

Verdict : **non tranché** - contre `mix248-prop-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 ; contre `mix248-equi-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540 ; R RÉDUIT déclaré par l'appelant (--resolutions) : lecture manuelle, pas un verdict de séance)).

- contre `mix248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 74 ; ÷1,5 : témoin devant, 3629 ; ÷2 : P1 devant, 2755 ; ÷3 : P1 devant, 376.
- contre `mix248-equi-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 69 ; ÷1,5 : témoin devant, 412 ; ÷2 : P1 devant, 634 ; ÷3 : témoin devant, 2299.

### `p1d2-c2-rs` contre `mix248-prop-b-rs` - excursion appariée (amendement 2 : témoin aux niveaux de B) - codes souples

Verdict : **non tranché** - contre `mix248-prop-b-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540 ; R RÉDUIT déclaré par l'appelant (--resolutions) : lecture manuelle, pas un verdict de séance)).

- contre `mix248-prop-b-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 93 ; ÷1,5 : témoin devant, 2028 ; ÷2 : P1 devant, > 5 000 ; ÷3 : P1 devant, 1247.

### `p1d3-c1-rs` contre `mix1248-prop-rs` - excursion inégale - codes souples

Verdict : **non tranché** - contre `mix1248-prop-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540 ; R RÉDUIT déclaré par l'appelant (--resolutions) : lecture manuelle, pas un verdict de séance)).

- contre `mix1248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 343 ; ÷1,5 : P1 devant, > 5 000 ; ÷2 : P1 devant, 3609 ; ÷3 : témoin devant, > 5 000.

### `p1d3-c1-fins-rs` contre `mix1248-prop-rs` - excursion inégale - codes souples

Verdict : **non tranché** - contre `mix1248-prop-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540 ; R RÉDUIT déclaré par l'appelant (--resolutions) : lecture manuelle, pas un verdict de séance)).

- contre `mix1248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 125 ; ÷1,5 : P1 devant, 231 ; ÷2 : P1 devant, 661 ; ÷3 : témoin devant, 1109.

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
- ÷1,5 `bin-c2-rs` : * : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1,5 `bin-c3-rs` : * : LDPC(16128,5376) etat | LDPC(2016,672) etat.
- ÷1,5 `bin-c4-rs` : * : LDPC(16128,8064) etat | LDPC(16128,8064) etat.
- ÷1,5 `bin-c8-rs` : * : LDPC(2016,1680) etat | LDPC(2016,1680) etat.
- ÷1,5 `p0-c2-rs` : B : LDPC(2016,1008) etat | LDPC(16128,10752) etat ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1,5 `p1d2-c1-rs` : B : LDPC(2016,1008) etat | LDPC(2016,1008) etat ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1,5 `p1d2-c2-rs` : B : LDPC(2016,1344) etat | LDPC(2016,1512) etat ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1,5 `p1d3-c1-rs` : B : LDPC(2016,1512) etat | LDPC(2016,1344) etat ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E3 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1,5 `p1d3-c1-fins-rs` : B : LDPC(2016,504) etat | LDPC(2016,504) etat ; E1 : LDPC(2016,672) etat | LDPC(2016,672) etat ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E3 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1,5 `mix248-prop-rs` : 8px : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; 4px : LDPC(2016,672) etat | LDPC(2016,672) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1,5 `mix248-equi-rs` : 8px : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; 4px : LDPC(2016,504) etat | LDPC(2016,504) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1,5 `mix1248-prop-rs` : 8px : RS(255,213) dur aucun | LDPC(2016,1680) etat ; 4px : LDPC(2016,672) etat | LDPC(2016,672) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; 1px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷1,5 `mix248-prop-b-rs` : 8px : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; 4px : LDPC(16128,8064) etat | LDPC(2016,672) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `bin-c2-rs` : * : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `bin-c3-rs` : * : LDPC(16128,4032) aucun | LDPC(16128,4032) aucun.
- ÷2 `bin-c4-rs` : * : LDPC(2016,672) etat | LDPC(16128,8064) etat.
- ÷2 `bin-c8-rs` : * : RS(255,213) dur aucun | LDPC(16128,10752) etat.
- ÷2 `p0-c2-rs` : B : LDPC(2016,672) etat | LDPC(2016,1008) aucun ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `p1d2-c1-rs` : B : LDPC(2016,672) etat | LDPC(2016,672) etat ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `p1d2-c2-rs` : B : LDPC(16128,12096) etat | LDPC(2016,1512) etat ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `p1d3-c1-rs` : B : LDPC(2016,1344) etat | LDPC(2016,1344) etat ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E3 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `p1d3-c1-fins-rs` : B : LDPC(2016,504) aucun | LDPC(2016,504) aucun ; E1 : LDPC(2016,504) etat | LDPC(2016,504) etat ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E3 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `mix248-prop-rs` : 8px : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; 4px : LDPC(2016,504) etat | LDPC(16128,4032) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `mix248-equi-rs` : 8px : LDPC(16128,12096) etat | LDPC(2016,1680) etat ; 4px : LDPC(2016,504) aucun | LDPC(16128,4032) aucun ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `mix1248-prop-rs` : 8px : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; 4px : LDPC(2016,672) etat | LDPC(2016,672) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; 1px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷2 `mix248-prop-b-rs` : 8px : LDPC(2016,1680) etat | LDPC(2016,1680) etat ; 4px : LDPC(16128,5376) etat | LDPC(16128,5376) etat ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `bin-c2-rs` : * : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `bin-c3-rs` : * : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `bin-c4-rs` : * : LDPC(2016,504) aucun | LDPC(2016,504) aucun.
- ÷3 `bin-c8-rs` : * : LDPC(2016,672) etat | LDPC(16128,13440) etat.
- ÷3 `p0-c2-rs` : B : LDPC(2016,504) aucun | LDPC(2016,504) aucun ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `p1d2-c1-rs` : B : LDPC(2016,504) aucun | LDPC(2016,504) aucun ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `p1d2-c2-rs` : B : LDPC(2016,672) etat | LDPC(2016,1344) aucun ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `p1d3-c1-rs` : B : LDPC(2016,1344) aucun | LDPC(2016,1344) aucun ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E3 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `p1d3-c1-fins-rs` : B : LDPC(2016,504) aucun | LDPC(2016,504) aucun ; E1 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E2 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; E3 : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `mix248-prop-rs` : 8px : LDPC(2016,672) etat | LDPC(2016,672) etat ; 4px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `mix248-equi-rs` : 8px : LDPC(2016,1008) etat | LDPC(2016,1344) etat ; 4px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `mix1248-prop-rs` : 8px : LDPC(2016,1344) etat | LDPC(2016,1344) etat ; 4px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; 1px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).
- ÷3 `mix248-prop-b-rs` : 8px : RS(255,191) dur aucun | RS(255,191) eff aucun ; 4px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut) ; 2px : LDPC(2016,504) aucun (défaut) | LDPC(2016,504) aucun (défaut).

## Information (explication, pas critère)

`information_bit_s` en Kio/s (borne sans code, METRIQUES.md §2 ; moyenne des répétitions pondérée par la durée).

| Condition | ÷1 | ÷1,5 | ÷2 | ÷3 |
|---|---|---|---|---|
| `aplats-9` | 0,0 | 0,0 | 0,0 | 0,0 |
| `bin-c1` | 1 163,4 | 340,5 | 206,0 | 42,3 |
| `bin-c2` | 1 271,7 | 424,6 | 280,2 | 82,3 |
| `bin-c4` | 464,1 | 385,3 | 291,4 | 107,0 |
| `pam4-c2` | 1 001,9 | 372,2 | 242,2 | 86,4 |
| `pam4-c4` | 682,9 | 407,9 | 294,4 | 128,6 |
| `pam8-c4` | 904,4 | 480,0 | 339,8 | 137,3 |
| `p0-c2` | 693,4 | 368,4 | 260,9 | 51,1 |
| `p1d2-c1` | 623,2 | 326,2 | 216,5 | 45,9 |
| `p1d2-c1-forts` | 870,5 | 351,4 | 237,7 | 69,0 |
| `p1d2-c2` | 290,6 | 158,3 | 127,3 | 69,4 |
| `p1d3-c1` | 277,6 | 156,9 | 121,4 | 57,0 |
| `p1d3-c1-fins` | 382,5 | 268,7 | 191,0 | 37,6 |
| `mix248-prop` | 235,3 | 180,9 | 137,3 | 61,6 |
| `mix1248-prop` | 256,0 | 166,4 | 130,5 | 44,6 |
| `bin-c2-rs` | 1 246,8 | 466,5 | 299,9 | 85,9 |
| `bin-c3-rs` | 751,9 | 471,7 | 318,6 | 126,2 |
| `bin-c4-rs` | 471,1 | 425,9 | 329,2 | 124,2 |
| `bin-c8-rs` | 118,5 | 116,7 | 109,5 | 35,2 |
| `pam4-c4-rs` | 711,2 | 428,9 | 311,6 | 110,1 |
| `p0-c2-rs` | 697,9 | 370,4 | 274,9 | 97,3 |
| `p1d2-c1-rs` | 616,9 | 346,2 | 264,4 | 115,4 |
| `p1d2-c2-rs` | 309,5 | 172,2 | 141,9 | 67,1 |
| `p1d3-c1-rs` | 268,5 | 154,6 | 129,8 | 46,6 |
| `p1d3-c1-fins-rs` | 390,4 | 264,3 | 201,8 | 77,8 |
| `mix248-prop-rs` | 238,8 | 167,6 | 136,8 | 59,5 |
| `mix248-equi-rs` | 172,2 | 143,6 | 128,6 | 85,7 |
| `mix1248-prop-rs` | 227,5 | 163,3 | 131,1 | 75,1 |
| `mix248-prop-b-rs` | 249,3 | 174,3 | 138,0 | 66,1 |
