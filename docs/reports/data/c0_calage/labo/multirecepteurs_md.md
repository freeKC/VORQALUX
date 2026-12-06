# Multirésolution : P1 contre multiplexage spatial (règle MODULATIONS.md §6.1) — MESURE

Résolutions : ÷1 (3840×2160) : direct, MESURE, retenu pour le verdict ; ÷1,5 (2560×1440) : direct, MESURE, retenu pour le verdict ; ÷2 (1920×1080) : direct (2 répétitions), MESURE, retenu pour le verdict ; ÷3 (1280×720) : direct (2 répétitions), MESURE, retenu pour le verdict.

Résolutions exigées R (amendement 5) : ÷1, ÷1,5, ÷2, ÷3 (taille(s) non annoncée(s) par probe.json : 960×540).

Contrôle de dérive (ordre inverse, règle 1) : aucun ordre inverse fourni ; jamais en ÷1,5, ÷3, ÷4 (pas de capture inverse prévue à ces tailles).

## Verdict RS(255,191) dur (amendement 3 : intervalle conservateur par états)

`utile_final` en Kio/s (répétitions cumulées), intervalle à 95 % CONSERVATEUR PAR ÉTATS (Wilson sur m_eff grappes) entre crochets ; entre parenthèses : blocs uniques vérifiés / affichés, m_eff, répétitions.

| Émission | modulation | ÷1 (3840×2160) | ÷1,5 (2560×1440) | ÷2 (1920×1080) | ÷3 (1280×720) |
|---|---|---|---|---|---|
| `p1d2-c2-rs` | haar_p1 | 80,1 [14,6 ; 367,0] (557/10260 ; m_eff 19,0 ; 1 rép.) | 79,7 [14,4 ; 366,4] (554/10260 ; m_eff 19,0 ; 1 rép.) | 83,2 [18,6 ; 322,4] (761/13500 ; m_eff 25,0 ; 2 rép.) | 71,9 [14,6 ; 307,0] (656/13500 ; m_eff 25,0 ; 2 rép.) |
| `mix248-prop-rs` | binary_mix | 36,4 [7,3 ; 151,7] (254/4085 ; m_eff 19,0 ; 1 rép.) | 35,4 [6,9 ; 150,8] (246/4085 ; m_eff 19,0 ; 1 rép.) | 34,9 [8,1 ; 130,7] (319/5375 ; m_eff 25,0 ; 2 rép.) | 27,5 [5,4 ; 120,1] (252/5375 ; m_eff 25,0 ; 2 rép.) |
| `mix248-equi-rs` | binary_mix | 68,5 [32,8 ; 116,8] (700/2100 ; m_eff 17,0 ; 1 rép.) | 67,5 [32,0 ; 115,9] (642/1950 ; m_eff 16,9 ; 1 rép.) | 68,3 [36,4 ; 110,1] (1025/3075 ; m_eff 23,0 ; 2 rép.) | 45,4 [20,5 ; 86,2] (449/2025 ; m_eff 23,5 ; 2 rép.) |
| `mix248-prop-b-rs` | binary_mix | 96,3 [32,3 ; 233,7] (879/5375 ; m_eff 16,9 ; 1 rép.) | 84,2 [26,4 ; 219,4] (861/6020 ; m_eff 17,0 ; 1 rép.) | 73,8 [26,3 ; 179,7] (677/5375 ; m_eff 25,0 ; 2 rép.) | 28,2 [5,3 ; 128,0] (403/8385 ; m_eff 22,7 ; 2 rép.) |
| `p1d3-c1-rs` | haar_p1 | 79,6 [4,7 ; 1 120,0] (554/41059 ; m_eff 19,0 ; 1 rép.) | 76,1 [4,3 ; 1 117,9] (528/41059 ; m_eff 19,0 ; 1 rép.) | 81,9 [6,3 ; 920,1] (751/54025 ; m_eff 25,0 ; 2 rép.) | 76,7 [5,6 ; 913,9] (702/54025 ; m_eff 25,0 ; 2 rép.) |
| `p1d3-c1-fins-rs` | haar_p1 | 10,0 [0,1 ; 1 002,4] (70/41059 ; m_eff 19,0 ; 1 rép.) | 2,4 [0,0 ; 996,3] (17/41059 ; m_eff 19,0 ; 1 rép.) | 2,6 [0,0 ; 785,1] (24/54025 ; m_eff 25,0 ; 2 rép.) | 0,0 [0,0 ; 786,5] (0/54025 ; m_eff 25,0 ; 2 rép.) |
| `mix1248-prop-rs` | binary_mix | 28,0 [1,9 ; 349,2] (195/12597 ; m_eff 19,0 ; 1 rép.) | 27,1 [1,8 ; 346,7] (189/12597 ; m_eff 19,0 ; 1 rép.) | 27,3 [2,3 ; 286,4] (250/16575 ; m_eff 25,0 ; 2 rép.) | 27,3 [2,3 ; 285,7] (250/16575 ; m_eff 25,0 ; 2 rép.) |
| `bin-c4-rs` | binary | 369,5 [307,1 ; 369,8] (2563/2565 ; m_eff 19,0 ; 1 rép.) | 364,5 [299,1 ; 369,5] (2528/2565 ; m_eff 19,0 ; 1 rép.) | 369,6 [320,2 ; 369,8] (3373/3375 ; m_eff 25,0 ; 2 rép.) | 1,3 [0,0 ; 51,5] (12/3375 ; m_eff 25,0 ; 2 rép.) |
| `bin-c8-rs` | binary | 90,4 [75,2 ; 90,4] (627/627 ; m_eff 19,0 ; 1 rép.) | 88,7 [72,7 ; 90,0] (617/627 ; m_eff 19,0 ; 1 rép.) | 90,4 [78,4 ; 90,4] (825/825 ; m_eff 25,0 ; 2 rép.) | 86,2 [72,0 ; 89,6] (787/825 ; m_eff 25,0 ; 2 rép.) |
| `aplats-9` | flat | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `bin-c1` | binary | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `bin-c2` | binary | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `bin-c4` | binary | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `pam4-c2` | pam | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `pam4-c4` | pam | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `pam8-c4` | pam | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `p0-c2` | haar_p0 | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `p1d2-c1` | haar_p1 | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `p1d2-c1-forts` | haar_p1 | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `p1d2-c2` | haar_p1 | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `p1d3-c1` | haar_p1 | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `p1d3-c1-fins` | haar_p1 | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `mix248-prop` | binary_mix | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `mix1248-prop` | binary_mix | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `bin-c2-rs` | binary | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `bin-c3-rs` | binary | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `pam4-c4-rs` | pam | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `p0-c2-rs` | haar_p0 | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |
| `p1d2-c1-rs` | haar_p1 | ABSENT | ABSENT | ABSENT de la répétition 1 sur 2 | ABSENT de la répétition 1 sur 2 |

Pour information, intervalle par grappes de Kish de l'amendement 1 — **NON CONSERVATEUR** (retombe sur l'intervalle par blocs quand aucune hétérogénéité n'est observée ; jamais utilisé pour un verdict) :

| Émission | ÷1 | ÷1,5 | ÷2 | ÷3 |
|---|---|---|---|---|
| `p1d2-c2-rs` | [73,9 ; 86,8] | [73,5 ; 86,4] | [77,7 ; 89,2] | [66,7 ; 77,4] |
| `mix248-prop-rs` | [32,3 ; 41,0] | [31,3 ; 39,9] | [31,4 ; 38,8] | [24,3 ; 31,0] |
| `mix248-equi-rs` | [64,4 ; 72,7] | [63,3 ; 71,8] | [65,0 ; 71,8] | [37,6 ; 54,2] |
| `mix248-prop-b-rs` | [87,9 ; 105,4] | [76,4 ; 92,7] | [68,3 ; 79,7] | [25,6 ; 31,1] |
| `p1d3-c1-rs` | [73,3 ; 86,5] | [69,9 ; 82,8] | [76,3 ; 87,9] | [71,3 ; 82,6] |
| `p1d3-c1-fins-rs` | [5,4 ; 18,6] | [1,2 ; 4,8] | [1,6 ; 4,3] | [0,0 ; 0,4] |
| `mix1248-prop-rs` | [24,4 ; 32,2] | [23,5 ; 31,2] | [24,2 ; 30,9] | [24,1 ; 30,8] |
| `bin-c4-rs` | [368,7 ; 369,7] | [359,8 ; 367,0] | [369,0 ; 369,7] | [0,6 ; 3,0] |
| `bin-c8-rs` | [89,8 ; 90,4] | [86,8 ; 89,5] | [90,0 ; 90,4] | [81,4 ; 88,5] |

Frontière sur les valeurs (sans intervalles, pour information) : `mix248-prop-b-rs`, `bin-c4-rs`, `bin-c8-rs`.

**Frontière prudente** (dominance à intervalles par états disjoints, émissions complètes, résolutions retenues ÷1, ÷1,5, ÷2, ÷3) : `p1d2-c2-rs`, `mix248-prop-rs`, `mix248-equi-rs`, `mix248-prop-b-rs`, `p1d3-c1-rs`, `p1d3-c1-fins-rs`, `mix1248-prop-rs`, `bin-c4-rs`, `bin-c8-rs`.

- domination de `mix248-prop-rs` par `bin-c4-rs` NON ÉTABLIE (amendement 5) : `mix248-prop-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-equi-rs` par `bin-c4-rs` NON ÉTABLIE (amendement 5) : `mix248-equi-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `mix248-prop-b-rs` par `bin-c4-rs` NON ÉTABLIE (amendement 5) : `mix248-prop-b-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).
- domination de `mix1248-prop-rs` par `bin-c4-rs` NON ÉTABLIE (amendement 5) : `mix1248-prop-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).

### `p1d2-c2-rs` contre `mix248-prop-rs`, `mix248-equi-rs` — excursion inégale (témoin ± 0,5, B de P1 ± 0,2) — RS dur

Verdict : **non tranché** — contre `mix248-prop-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 ; contre `mix248-equi-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 393 ; ÷1,5 : P1 devant, 379 ; ÷2 : P1 devant, 325 ; ÷3 : P1 devant, 323.
- contre `mix248-equi-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 4857 ; ÷1,5 : P1 devant, 4368 ; ÷2 : P1 devant, 2989 ; ÷3 : P1 devant, 715.

### `p1d2-c2-rs` contre `mix248-prop-b-rs` — excursion appariée (amendement 2 : témoin aux niveaux de B) — RS dur

Verdict : **non tranché** — contre `mix248-prop-b-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix248-prop-b-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : témoin devant, 4695 ; ÷1,5 : témoin devant, > 5 000 ; ÷2 : P1 devant, > 5 000 ; ÷3 : P1 devant, 339.

### `p1d3-c1-rs` contre `mix1248-prop-rs` — excursion inégale — RS dur

Verdict : **non tranché** — contre `mix1248-prop-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix1248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 939 ; ÷1,5 : P1 devant, 998 ; ÷2 : P1 devant, 846 ; ÷3 : P1 devant, 988.

### `p1d3-c1-fins-rs` contre `mix1248-prop-rs` — excursion inégale — RS dur

Verdict : **non tranché** — contre `mix1248-prop-rs` : puissance insuffisante en ÷1, ÷1,5, ÷2, ÷3 (sur ÷1, ÷1,5, ÷2, ÷3 ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix1248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1, ÷1,5, ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : témoin devant, 3598 ; ÷1,5 : témoin devant, 1642 ; ÷2 : témoin devant, 1642 ; ÷3 : témoin devant, 1288.

## Verdict à codes souples (amendement 4 : meilleur code par classe, validation croisée)

Aucune évaluation de codes (`<étape>/codes/codes_states.csv`, `vqlab codes` ou `lab-run.sh --codes`) : verdict NON CALCULÉ.

## Information (explication, pas critère)

`information_bit_s` en Kio/s (borne sans code, METRIQUES.md §2 ; moyenne des répétitions pondérée par la durée).

| Condition | ÷1 | ÷1,5 | ÷2 | ÷3 |
|---|---|---|---|---|
| `p1d2-c2-rs` | 410,9 | 364,8 | 340,0 | 196,2 |
| `mix248-prop-rs` | 308,7 | 297,4 | 282,1 | 157,1 |
| `mix248-equi-rs` | 201,2 | 196,8 | 193,5 | 103,3 |
| `mix248-prop-b-rs` | 328,0 | 299,0 | 280,5 | 165,8 |
| `p1d3-c1-rs` | 390,0 | 336,0 | 320,5 | 226,7 |
| `p1d3-c1-fins-rs` | 586,4 | 524,1 | 477,5 | 328,3 |
| `mix1248-prop-rs` | 322,3 | 306,5 | 283,9 | 203,1 |
| `bin-c4-rs` | 503,9 | 500,8 | 504,1 | 466,6 |
| `bin-c8-rs` | 126,1 | 124,4 | 126,2 | 120,7 |
| `aplats-9` | — | — | — | — |
| `bin-c1` | — | — | — | — |
| `bin-c2` | — | — | — | — |
| `bin-c4` | — | — | — | — |
| `pam4-c2` | — | — | — | — |
| `pam4-c4` | — | — | — | — |
| `pam8-c4` | — | — | — | — |
| `p0-c2` | — | — | — | — |
| `p1d2-c1` | — | — | — | — |
| `p1d2-c1-forts` | — | — | — | — |
| `p1d2-c2` | — | — | — | — |
| `p1d3-c1` | — | — | — | — |
| `p1d3-c1-fins` | — | — | — | — |
| `mix248-prop` | — | — | — | — |
| `mix1248-prop` | — | — | — | — |
| `bin-c2-rs` | — | — | — | — |
| `bin-c3-rs` | — | — | — | — |
| `pam4-c4-rs` | — | — | — | — |
| `p0-c2-rs` | — | — | — | — |
| `p1d2-c1-rs` | — | — | — | — |
