# Multirésolution : P1 contre multiplexage spatial (règle MODULATIONS.md §6.1) - MESURE

Résolutions : ÷1 (3840×2160) : direct, MESURE, retenu pour le verdict ; ÷1,5 (2560×1440) : direct, MESURE, retenu pour le verdict ; ÷2 (1920×1080) : direct, MESURE, retenu pour le verdict ; ÷3 (1280×720) : direct, MESURE, retenu pour le verdict.

Résolutions exigées R (amendement 5) : ÷1, ÷1,5, ÷2, ÷3 (taille(s) non annoncée(s) par probe.json : 960×540).

Contrôle de dérive (ordre inverse, règle 1) : aucun ordre inverse fourni ; jamais en ÷1,5, ÷3, ÷4 (pas de capture inverse prévue à ces tailles).

## Verdict RS(255,191) dur (amendement 3 : intervalle conservateur par états)

`utile_final` en Kio/s (répétitions cumulées), intervalle à 95 % CONSERVATEUR PAR ÉTATS (Wilson sur m_eff grappes) entre crochets ; entre parenthèses : blocs uniques vérifiés / affichés, m_eff, répétitions.

| Émission | modulation | ÷1 (3840×2160) | ÷1,5 (2560×1440) | ÷2 (1920×1080) | ÷3 (1280×720) |
|---|---|---|---|---|---|
| `p1d2-c2-rs` | haar_p1 | 80,1 [14,6 ; 367,0] (557/10260 ; m_eff 19,0 ; 1 rép.) | 79,7 [14,4 ; 366,4] (554/10260 ; m_eff 19,0 ; 1 rép.) | 83,3 [15,5 ; 371,3] (579/10260 ; m_eff 19,0 ; 1 rép.) | 70,1 [11,5 ; 353,8] (486/10260 ; m_eff 19,0 ; 1 rép.) |
| `mix248-prop-rs` | binary_mix | 36,4 [7,3 ; 151,7] (254/4085 ; m_eff 19,0 ; 1 rép.) | 35,4 [6,9 ; 150,8] (246/4085 ; m_eff 19,0 ; 1 rép.) | 34,7 [6,7 ; 149,8] (241/4085 ; m_eff 19,0 ; 1 rép.) | 25,0 [3,8 ; 136,4] (174/4085 ; m_eff 19,0 ; 1 rép.) |
| `mix248-equi-rs` | binary_mix | 68,5 [32,8 ; 116,8] (700/2100 ; m_eff 17,0 ; 1 rép.) | 67,5 [32,0 ; 115,9] (642/1950 ; m_eff 16,9 ; 1 rép.) | 68,3 [33,6 ; 115,0] (875/2625 ; m_eff 18,3 ; 1 rép.) | 38,8 [14,4 ; 85,9] (299/1575 ; m_eff 17,6 ; 1 rép.) |
| `mix248-prop-b-rs` | binary_mix | 96,3 [32,3 ; 233,7] (879/5375 ; m_eff 16,9 ; 1 rép.) | 84,2 [26,4 ; 219,4] (861/6020 ; m_eff 17,0 ; 1 rép.) | 76,6 [24,2 ; 201,7] (535/4085 ; m_eff 19,0 ; 1 rép.) | 26,9 [4,1 ; 144,1] (325/7095 ; m_eff 17,9 ; 1 rép.) |
| `p1d3-c1-rs` | haar_p1 | 79,6 [4,7 ; 1 120,0] (554/41059 ; m_eff 19,0 ; 1 rép.) | 76,1 [4,3 ; 1 117,9] (528/41059 ; m_eff 19,0 ; 1 rép.) | 81,9 [5,0 ; 1 120,4] (572/41059 ; m_eff 19,0 ; 1 rép.) | 76,4 [4,4 ; 1 115,1] (532/41059 ; m_eff 19,0 ; 1 rép.) |
| `p1d3-c1-fins-rs` | haar_p1 | 10,0 [0,1 ; 1 002,4] (70/41059 ; m_eff 19,0 ; 1 rép.) | 2,4 [0,0 ; 996,3] (17/41059 ; m_eff 19,0 ; 1 rép.) | 3,3 [0,0 ; 991,3] (23/41059 ; m_eff 19,0 ; 1 rép.) | 0,0 [0,0 ; 992,3] (0/41059 ; m_eff 19,0 ; 1 rép.) |
| `mix1248-prop-rs` | binary_mix | 28,0 [1,9 ; 349,2] (195/12597 ; m_eff 19,0 ; 1 rép.) | 27,1 [1,8 ; 346,7] (189/12597 ; m_eff 19,0 ; 1 rép.) | 27,3 [1,8 ; 348,1] (190/12597 ; m_eff 19,0 ; 1 rép.) | 27,2 [1,8 ; 346,9] (190/12597 ; m_eff 19,0 ; 1 rép.) |
| `bin-c4-rs` | binary | 369,5 [307,1 ; 369,8] (2563/2565 ; m_eff 19,0 ; 1 rép.) | 364,5 [299,1 ; 369,5] (2528/2565 ; m_eff 19,0 ; 1 rép.) | 369,8 [307,6 ; 369,8] (2565/2565 ; m_eff 19,0 ; 1 rép.) | 1,7 [0,0 ; 65,0] (12/2565 ; m_eff 19,0 ; 1 rép.) |
| `bin-c8-rs` | binary | 90,4 [75,2 ; 90,4] (627/627 ; m_eff 19,0 ; 1 rép.) | 88,7 [72,7 ; 90,0] (617/627 ; m_eff 19,0 ; 1 rép.) | 90,4 [75,2 ; 90,4] (627/627 ; m_eff 19,0 ; 1 rép.) | 84,9 [67,2 ; 89,3] (589/627 ; m_eff 19,0 ; 1 rép.) |

Pour information, intervalle par grappes de Kish de l'amendement 1 - **NON CONSERVATEUR** (retombe sur l'intervalle par blocs quand aucune hétérogénéité n'est observée ; jamais utilisé pour un verdict) :

| Émission | ÷1 | ÷1,5 | ÷2 | ÷3 |
|---|---|---|---|---|
| `p1d2-c2-rs` | [73,9 ; 86,8] | [73,5 ; 86,4] | [76,9 ; 90,1] | [64,2 ; 76,4] |
| `mix248-prop-rs` | [32,3 ; 41,0] | [31,3 ; 39,9] | [30,7 ; 39,2] | [21,6 ; 28,9] |
| `mix248-equi-rs` | [64,4 ; 72,7] | [63,3 ; 71,8] | [64,7 ; 72,1] | [30,5 ; 48,7] |
| `mix248-prop-b-rs` | [87,9 ; 105,4] | [76,4 ; 92,7] | [70,2 ; 83,6] | [24,1 ; 30,0] |
| `p1d3-c1-rs` | [73,3 ; 86,5] | [69,9 ; 82,8] | [75,5 ; 88,9] | [70,3 ; 83,2] |
| `p1d3-c1-fins-rs` | [5,4 ; 18,6] | [1,2 ; 4,8] | [2,0 ; 5,3] | [0,0 ; 0,6] |
| `mix1248-prop-rs` | [24,4 ; 32,2] | [23,5 ; 31,2] | [23,7 ; 31,4] | [23,6 ; 31,3] |
| `bin-c4-rs` | [368,7 ; 369,7] | [359,8 ; 367,0] | [369,2 ; 369,8] | [0,8 ; 3,9] |
| `bin-c8-rs` | [89,8 ; 90,4] | [86,8 ; 89,5] | [89,8 ; 90,4] | [78,9 ; 87,9] |

Frontière sur les valeurs (sans intervalles, pour information) : `mix248-prop-b-rs`, `bin-c4-rs`, `bin-c8-rs`.

**Frontière prudente** (dominance à intervalles par états disjoints, émissions complètes, résolutions retenues ÷1, ÷1,5, ÷2, ÷3) : `p1d2-c2-rs`, `mix248-prop-rs`, `mix248-equi-rs`, `mix248-prop-b-rs`, `p1d3-c1-rs`, `p1d3-c1-fins-rs`, `mix1248-prop-rs`, `bin-c4-rs`, `bin-c8-rs`.

- domination de `mix248-prop-rs` par `bin-c4-rs` NON ÉTABLIE (amendement 5) : `mix248-prop-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-equi-rs` par `bin-c4-rs` NON ÉTABLIE (amendement 5) : `mix248-equi-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-prop-b-rs` par `bin-c4-rs` NON ÉTABLIE (amendement 5) : `mix248-prop-b-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).

### `p1d2-c2-rs` contre `mix248-prop-rs`, `mix248-equi-rs` - excursion inégale (témoin ± 0,5, B de P1 ± 0,2) - RS dur

Verdict : **non tranché** - contre `mix248-prop-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 ; contre `mix248-equi-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 393 ; ÷1,5 : P1 devant, 379 ; ÷2 : P1 devant, 320 ; ÷3 : P1 devant, 299.
- contre `mix248-equi-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 4857 ; ÷1,5 : P1 devant, 4368 ; ÷2 : P1 devant, 2959 ; ÷3 : P1 devant, 467.

### `p1d2-c2-rs` contre `mix248-prop-b-rs` - excursion appariée (amendement 2 : témoin aux niveaux de B) - RS dur

Verdict : **non tranché** - contre `mix248-prop-b-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix248-prop-b-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : témoin devant, 4695 ; ÷1,5 : témoin devant, > 5 000 ; ÷2 : P1 devant, > 5 000 ; ÷3 : P1 devant, 335.

### `p1d3-c1-rs` contre `mix1248-prop-rs` - excursion inégale - RS dur

Verdict : **non tranché** - contre `mix1248-prop-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix1248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 939 ; ÷1,5 : P1 devant, 998 ; ÷2 : P1 devant, 843 ; ÷3 : P1 devant, 994.

### `p1d3-c1-fins-rs` contre `mix1248-prop-rs` - excursion inégale - RS dur

Verdict : **non tranché** - contre `mix1248-prop-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix1248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : témoin devant, 3598 ; ÷1,5 : témoin devant, 1642 ; ÷2 : témoin devant, 1761 ; ÷3 : témoin devant, 1289.

## Verdict à codes souples (amendement 4 : meilleur code par classe, validation croisée)

Aucune évaluation de codes (`<étape>/codes/codes_states.csv`, `vqlab codes` ou `lab-run.sh --codes`) : verdict NON CALCULÉ.

## Information (explication, pas critère)

`information_bit_s` en Kio/s (borne sans code, METRIQUES.md §2 ; moyenne des répétitions pondérée par la durée).

| Condition | ÷1 | ÷1,5 | ÷2 | ÷3 |
|---|---|---|---|---|
| `p1d2-c2-rs` | 410,9 | 364,8 | 341,3 | 191,0 |
| `mix248-prop-rs` | 308,7 | 297,4 | 280,3 | 143,1 |
| `mix248-equi-rs` | 201,2 | 196,8 | 194,6 | 87,4 |
| `mix248-prop-b-rs` | 328,0 | 299,0 | 282,1 | 161,2 |
| `p1d3-c1-rs` | 390,0 | 336,0 | 322,7 | 234,6 |
| `p1d3-c1-fins-rs` | 586,4 | 524,1 | 482,1 | 335,8 |
| `mix1248-prop-rs` | 322,3 | 306,5 | 289,2 | 209,9 |
| `bin-c4-rs` | 503,9 | 500,8 | 504,3 | 472,5 |
| `bin-c8-rs` | 126,1 | 124,4 | 126,2 | 119,0 |
