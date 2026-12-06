# Multirésolution : P1 contre multiplexage spatial (règle MODULATIONS.md §6.1) — MESURE

Résolutions : ÷2 (1920×1080) : direct, MESURE, retenu pour le verdict ; ÷3 (1280×720) : direct, MESURE, retenu pour le verdict.

Résolutions exigées R (amendement 5) : ÷1, ÷1,5, ÷2, ÷3 (taille(s) non annoncée(s) par probe.json : 960×540) ; SANS point direct valide en ÷1, ÷1,5 : toutes les paires sortent « incomplet ».

Contrôle de dérive (ordre inverse, règle 1) : aucun ordre inverse fourni ; jamais en ÷1,5, ÷3, ÷4 (pas de capture inverse prévue à ces tailles).

## Verdict RS(255,191) dur (amendement 3 : intervalle conservateur par états)

`utile_final` en Kio/s (répétitions cumulées), intervalle à 95 % CONSERVATEUR PAR ÉTATS (Wilson sur m_eff grappes) entre crochets ; entre parenthèses : blocs uniques vérifiés / affichés, m_eff, répétitions.

| Émission | modulation | ÷2 (1920×1080) | ÷3 (1280×720) |
|---|---|---|---|
| `bin-c2-rs` | binary | 0,0 [0,0 ; 571,4] (0/3240 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 577,4] (0/3240 ; m_eff 6,0 ; 1 rép.) |
| `bin-c3-rs` | binary | 33,3 [2,3 ; 293,9] (73/1434 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 255,5] (0/1434 ; m_eff 6,0 ; 1 rép.) |
| `bin-c4-rs` | binary | 368,9 [224,3 ; 369,8] (808/810 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 144,3] (0/810 ; m_eff 6,0 ; 1 rép.) |
| `bin-c8-rs` | binary | 90,4 [55,1 ; 90,4] (198/198 ; m_eff 6,0 ; 1 rép.) | 90,4 [55,1 ; 90,4] (198/198 ; m_eff 6,0 ; 1 rép.) |
| `pam4-c4-rs` | pam | 0,0 [0,0 ; 288,7] (0/1620 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 288,7] (0/1620 ; m_eff 6,0 ; 1 rép.) |
| `p0-c2-rs` | haar_p0 | 315,4 [68,3 ; 887,7] (698/3240 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 577,4] (0/3240 ; m_eff 6,0 ; 1 rép.) |
| `p1d2-c1-rs` | haar_p1 | 314,1 [22,5 ; 2 671,1] (688/12966 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 2 310,6] (0/12966 ; m_eff 6,0 ; 1 rép.) |
| `p1d2-c2-rs` | haar_p1 | 83,1 [6,3 ; 672,4] (182/3240 ; m_eff 6,0 ; 1 rép.) | 77,6 [5,5 ; 666,5] (170/3240 ; m_eff 6,0 ; 1 rép.) |
| `p1d3-c1-rs` | haar_p1 | 81,7 [1,7 ; 2 408,6] (179/12966 ; m_eff 6,0 ; 1 rép.) | 77,6 [1,5 ; 2 403,7] (170/12966 ; m_eff 6,0 ; 1 rép.) |
| `p1d3-c1-fins-rs` | haar_p1 | 0,5 [0,0 ; 2 287,3] (1/12966 ; m_eff 6,0 ; 1 rép.) | 0,0 [0,0 ; 2 310,6] (0/12966 ; m_eff 6,0 ; 1 rép.) |
| `mix248-prop-rs` | binary_mix | 35,6 [2,9 ; 270,4] (78/1290 ; m_eff 6,0 ; 1 rép.) | 35,2 [2,8 ; 267,7] (78/1290 ; m_eff 6,0 ; 1 rép.) |
| `mix248-equi-rs` | binary_mix | 68,5 [19,9 ; 143,8] (150/450 ; m_eff 6,0 ; 1 rép.) | 68,5 [19,9 ; 143,8] (150/450 ; m_eff 6,0 ; 1 rép.) |
| `mix1248-prop-rs` | binary_mix | 27,4 [0,6 ; 741,7] (60/3978 ; m_eff 6,0 ; 1 rép.) | 27,4 [0,6 ; 741,7] (60/3978 ; m_eff 6,0 ; 1 rép.) |
| `mix248-prop-b-rs` | binary_mix | 64,8 [8,5 ; 300,4] (142/1290 ; m_eff 6,0 ; 1 rép.) | 35,6 [2,9 ; 270,4] (78/1290 ; m_eff 6,0 ; 1 rép.) |

Pour information, intervalle par grappes de Kish de l'amendement 1 — **NON CONSERVATEUR** (retombe sur l'intervalle par blocs quand aucune hétérogénéité n'est observée ; jamais utilisé pour un verdict) :

| Émission | ÷2 | ÷3 |
|---|---|---|
| `bin-c2-rs` | [0,0 ; 1,7] | [0,0 ; 1,8] |
| `bin-c3-rs` | [19,9 ; 55,1] | [0,0 ; 1,7] |
| `bin-c4-rs` | [366,5 ; 369,5] | [0,0 ; 1,7] |
| `bin-c8-rs` | [88,7 ; 90,4] | [88,7 ; 90,4] |
| `pam4-c4-rs` | [0,0 ; 1,7] | [0,0 ; 1,7] |
| `p0-c2-rs` | [295,2 ; 336,6] | [0,0 ; 1,8] |
| `p1d2-c1-rs` | [292,0 ; 337,7] | [0,0 ; 1,8] |
| `p1d2-c2-rs` | [72,1 ; 95,6] | [67,0 ; 89,8] |
| `p1d3-c1-rs` | [70,7 ; 94,5] | [66,8 ; 90,1] |
| `p1d3-c1-fins-rs` | [0,1 ; 2,6] | [0,0 ; 1,8] |
| `mix248-prop-rs` | [28,7 ; 44,1] | [28,4 ; 43,6] |
| `mix248-equi-rs` | [59,9 ; 77,7] | [59,9 ; 77,7] |
| `mix1248-prop-rs` | [21,3 ; 35,2] | [21,3 ; 35,2] |
| `mix248-prop-b-rs` | [55,4 ; 75,6] | [28,7 ; 44,1] |

Frontière sur les valeurs (sans intervalles, pour information) : `bin-c4-rs`, `bin-c8-rs`.

**Frontière prudente** (dominance à intervalles par états disjoints, émissions complètes, résolutions retenues ÷2, ÷3) : `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`, `pam4-c4-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-rs`, `p1d3-c1-fins-rs`, `mix248-prop-rs`, `mix248-equi-rs`, `mix1248-prop-rs`, `mix248-prop-b-rs`.

- domination de `mix248-equi-rs` par `bin-c4-rs` NON ÉTABLIE (amendement 5) : `mix248-equi-rs` est devant en valeur en ÷3, écart non significatif (puissance insuffisante).

### `p1d2-c2-rs` contre `mix248-prop-rs`, `mix248-equi-rs` — excursion inégale (témoin ± 0,5, B de P1 ± 0,2) — RS dur

Verdict : **incomplet (pas de capture directe valide en ÷1, ÷1,5 : amendement 5)** (sur ÷2, ÷3 ; SANS ÷1, ÷1,5 (pas de capture directe valide, ou rejeu non validé) ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷2 : P1 devant, 339 ; ÷3 : P1 devant, 407.
- contre `mix248-equi-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷2 : P1 devant, 3117 ; ÷3 : P1 devant, > 5 000.

### `p1d2-c2-rs` contre `mix248-prop-b-rs` — excursion appariée (amendement 2 : témoin aux niveaux de B) — RS dur

Verdict : **incomplet (pas de capture directe valide en ÷1, ÷1,5 : amendement 5)** (sur ÷2, ÷3 ; SANS ÷1, ÷1,5 (pas de capture directe valide, ou rejeu non validé) ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix248-prop-b-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷2 : P1 devant, 3000 ; ÷3 : P1 devant, 418.

### `p1d3-c1-rs` contre `mix1248-prop-rs` — excursion inégale — RS dur

Verdict : **incomplet (pas de capture directe valide en ÷1, ÷1,5 : amendement 5)** (sur ÷2, ÷3 ; SANS ÷1, ÷1,5 (pas de capture directe valide, ou rejeu non validé) ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix1248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷2 : P1 devant, 856 ; ÷3 : P1 devant, 971.

### `p1d3-c1-fins-rs` contre `mix1248-prop-rs` — excursion inégale — RS dur

Verdict : **incomplet (pas de capture directe valide en ÷1, ÷1,5 : amendement 5)** (sur ÷2, ÷3 ; SANS ÷1, ÷1,5 (pas de capture directe valide, ou rejeu non validé) ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix1248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷2, ÷3.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷2 : témoin devant, 1329 ; ÷3 : témoin devant, 1285.

## Verdict à codes souples (amendement 4 : meilleur code par classe, validation croisée)

Aucune évaluation de codes (`<étape>/codes/codes_states.csv`, `vqlab codes` ou `lab-run.sh --codes`) : verdict NON CALCULÉ.

## Information (explication, pas critère)

`information_bit_s` en Kio/s (borne sans code, METRIQUES.md §2 ; moyenne des répétitions pondérée par la durée).

| Condition | ÷2 | ÷3 |
|---|---|---|
| `aplats-9` | 0,0 | 0,0 |
| `bin-c1` | 775,0 | 325,9 |
| `bin-c2` | 995,5 | 407,4 |
| `bin-c4` | 502,8 | 445,6 |
| `pam4-c2` | 985,0 | 399,2 |
| `pam4-c4` | 750,4 | 494,2 |
| `pam8-c4` | 861,4 | 503,1 |
| `p0-c2` | 609,2 | 397,7 |
| `p1d2-c1` | 588,3 | 385,3 |
| `p1d2-c1-forts` | 800,6 | 397,2 |
| `p1d2-c2` | 327,7 | 209,7 |
| `p1d3-c1` | 301,0 | 193,0 |
| `p1d3-c1-fins` | 457,1 | 301,3 |
| `mix248-prop` | 276,0 | 200,4 |
| `mix1248-prop` | 265,9 | 183,6 |
| `bin-c2-rs` | 1 016,9 | 409,0 |
| `bin-c3-rs` | 846,5 | 480,0 |
| `bin-c4-rs` | 503,7 | 447,8 |
| `bin-c8-rs` | 126,2 | 126,2 |
| `pam4-c4-rs` | 758,3 | 491,2 |
| `p0-c2-rs` | 620,0 | 395,4 |
| `p1d2-c1-rs` | 595,0 | 386,5 |
| `p1d2-c2-rs` | 335,8 | 212,7 |
| `p1d3-c1-rs` | 313,3 | 201,5 |
| `p1d3-c1-fins-rs` | 463,1 | 304,7 |
| `mix248-prop-rs` | 287,8 | 201,1 |
| `mix248-equi-rs` | 186,9 | 159,4 |
| `mix1248-prop-rs` | 267,2 | 181,4 |
| `mix248-prop-b-rs` | 275,4 | 191,5 |
