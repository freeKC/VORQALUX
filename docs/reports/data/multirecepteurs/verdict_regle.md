# Multirésolution : P1 contre multiplexage spatial (règle MODULATIONS.md §6.1) - mesure physique

Résolutions : ÷1 (3840×2160) : direct, mesure physique, retenu pour le verdict.

Résolutions exigées R (amendement 5) : ÷1, ÷1,5, ÷2, ÷3 (taille(s) non annoncée(s) par probe.json : 960×540) ; SANS point direct valide en ÷1,5, ÷2, ÷3 : toutes les paires sortent « incomplet ».

Contrôle de dérive (ordre inverse, règle 1) : aucun ordre inverse fourni ; jamais en ÷1,5, ÷3, ÷4 (pas de capture inverse prévue à ces tailles).

## Verdict RS(255,191) dur (amendement 3 : intervalle conservateur par états)

`utile_final` en Kio/s (répétitions cumulées), intervalle à 95 % CONSERVATEUR PAR ÉTATS (Wilson sur m_eff grappes) entre crochets ; entre parenthèses : blocs uniques vérifiés / affichés, m_eff, répétitions.

| Émission | modulation | ÷1 (3840×2160) |
|---|---|---|
| `bin-c2-rs` | binary | 0,0 [0,0 ; 559,9] (0/3240 ; m_eff 6,0 ; 1 rép.) |
| `bin-c3-rs` | binary | 359,8 [147,0 ; 537,1] (821/1434 ; m_eff 6,0 ; 1 rép.) |
| `bin-c4-rs` | binary | 342,7 [200,2 ; 357,6] (774/810 ; m_eff 6,0 ; 1 rép.) |
| `bin-c8-rs` | binary | 82,3 [47,4 ; 87,2] (186/198 ; m_eff 6,0 ; 1 rép.) |
| `pam4-c4-rs` | pam | 0,0 [0,0 ; 282,8] (0/1620 ; m_eff 6,0 ; 1 rép.) |
| `p0-c2-rs` | haar_p0 | 292,8 [61,5 ; 849,8] (668/3240 ; m_eff 6,0 ; 1 rép.) |
| `p1d2-c1-rs` | haar_p1 | 242,4 [14,3 ; 2 499,4] (553/12966 ; m_eff 6,0 ; 1 rép.) |
| `p1d2-c2-rs` | haar_p1 | 81,4 [6,1 ; 658,7] (182/3240 ; m_eff 6,0 ; 1 rép.) |
| `p1d3-c1-rs` | haar_p1 | 76,7 [1,6 ; 2 310,1] (175/12966 ; m_eff 6,0 ; 1 rép.) |
| `p1d3-c1-fins-rs` | haar_p1 | 0,0 [0,0 ; 2 240,6] (0/12966 ; m_eff 6,0 ; 1 rép.) |
| `mix248-prop-rs` | binary_mix | 30,6 [2,3 ; 249,3] (72/1290 ; m_eff 6,0 ; 1 rép.) |
| `mix248-equi-rs` | binary_mix | 65,3 [18,9 ; 137,7] (149/450 ; m_eff 6,0 ; 1 rép.) |
| `mix1248-prop-rs` | binary_mix | 26,6 [0,6 ; 719,2] (60/3978 ; m_eff 6,0 ; 1 rép.) |
| `mix248-prop-b-rs` | binary_mix | 68,2 [9,6 ; 296,5] (154/1290 ; m_eff 6,0 ; 1 rép.) |

Pour information, intervalle par grappes de Kish de l'amendement 1 - **NON CONSERVATEUR** (retombe sur l'intervalle par blocs quand aucune hétérogénéité n'est observée ; jamais utilisé pour un verdict) :

| Émission | ÷1 |
|---|---|
| `bin-c2-rs` | [0,0 ; 1,7] |
| `bin-c3-rs` | [304,0 ; 412,8] |
| `bin-c4-rs` | [332,7 ; 348,9] |
| `bin-c8-rs` | [78,0 ; 84,8] |
| `pam4-c4-rs` | [0,0 ; 1,7] |
| `p0-c2-rs` | [273,5 ; 313,0] |
| `p1d2-c1-rs` | [219,1 ; 267,9] |
| `p1d2-c2-rs` | [70,6 ; 93,7] |
| `p1d3-c1-rs` | [66,2 ; 88,8] |
| `p1d3-c1-fins-rs` | [0,0 ; 1,7] |
| `mix248-prop-rs` | [24,5 ; 38,3] |
| `mix248-equi-rs` | [57,0 ; 74,1] |
| `mix1248-prop-rs` | [20,7 ; 34,1] |
| `mix248-prop-b-rs` | [58,7 ; 78,9] |

Frontière sur les valeurs (sans intervalles, pour information) : `bin-c3-rs`.

**Frontière prudente** (dominance à intervalles par états disjoints, émissions complètes, résolutions retenues ÷1) : `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `pam4-c4-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-rs`, `p1d3-c1-fins-rs`, `mix248-prop-rs`, `mix1248-prop-rs`, `mix248-prop-b-rs`.

- `bin-c8-rs` dominée par `bin-c3-rs`, `bin-c4-rs`.
- `mix248-equi-rs` dominée par `bin-c3-rs`, `bin-c4-rs`.

### `p1d2-c2-rs` contre `mix248-prop-rs`, `mix248-equi-rs` - excursion inégale (témoin ± 0,5, B de P1 ± 0,2) - RS dur

Verdict : **incomplet (pas de capture directe valide en ÷1,5, ÷2, ÷3 : amendement 5)** (sur ÷1 ; SANS ÷1,5, ÷2, ÷3 (pas de capture directe valide, ou rejeu non validé) ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 265.
- contre `mix248-equi-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 2408.

### `p1d2-c2-rs` contre `mix248-prop-b-rs` - excursion appariée (amendement 2 : témoin aux niveaux de B) - RS dur

Verdict : **incomplet (pas de capture directe valide en ÷1,5, ÷2, ÷3 : amendement 5)** (sur ÷1 ; SANS ÷1,5, ÷2, ÷3 (pas de capture directe valide, ou rejeu non validé) ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix248-prop-b-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, > 5 000.

### `p1d3-c1-rs` contre `mix1248-prop-rs` - excursion inégale - RS dur

Verdict : **incomplet (pas de capture directe valide en ÷1,5, ÷2, ÷3 : amendement 5)** (sur ÷1 ; SANS ÷1,5, ÷2, ÷3 (pas de capture directe valide, ou rejeu non validé) ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix1248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 922.

### `p1d3-c1-fins-rs` contre `mix1248-prop-rs` - excursion inégale - RS dur

Verdict : **incomplet (pas de capture directe valide en ÷1,5, ÷2, ÷3 : amendement 5)** (sur ÷1 ; SANS ÷1,5, ÷2, ÷3 (pas de capture directe valide, ou rejeu non validé) ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix1248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : témoin devant, 1285.

## Verdict à codes souples (amendement 4 : meilleur code par classe, validation croisée)

Kio/s, somme sur les classes du meilleur (code, entrelacement aucun|etat) choisi sur une moitié des états et évalué sur l'autre (octets d'information k/8 par bloc correct, CRC non déduit, CODES.md §2.7) ; intervalle CONSERVATEUR par états ; (m_eff ; répétitions). Complète, sans le remplacer, le verdict RS dur. Contrôle de dérive : aucun (pas de codes sur l'ordre inverse).

| Émission | ÷1 |
|---|---|
| `bin-c1` | 0,0 [0,0 ; 756,3] (6,0 ; 1 rép.) |
| `bin-c2` | 706,4 [335,2 ; 907,4] (6,0 ; 1 rép.) |
| `bin-c4` | 358,5 [197,6 ; 377,7] (5,3 ; 1 rép.) |
| `pam4-c2` | 0,0 [0,0 ; 380,5] (6,0 ; 1 rép.) |
| `pam4-c4` | 469,7 [269,7 ; 479,5] (5,4 ; 1 rép.) |
| `pam8-c4` | 505,4 [304,2 ; 511,9] (6,0 ; 1 rép.) |
| `p0-c2` | 397,6 [153,8 ; 626,6] (6,0 ; 1 rép.) |
| `p1d2-c1` | 409,3 [78,3 ; 1 304,1] (6,0 ; 1 rép.) |
| `p1d2-c1-forts` | 515,2 [118,2 ; 1 368,5] (6,0 ; 1 rép.) |
| `p1d2-c2` | 188,1 [55,3 ; 390,4] (6,0 ; 1 rép.) |
| `p1d3-c1` | 173,0 [18,6 ; 983,7] (6,0 ; 1 rép.) |
| `p1d3-c1-fins` | 185,5 [20,8 ; 1 006,9] (6,0 ; 1 rép.) |
| `mix248-prop` | 78,4 [21,5 ; 173,9] (6,0 ; 1 rép.) |
| `mix1248-prop` | 98,0 [16,0 ; 366,8] (6,0 ; 1 rép.) |
| `bin-c2-rs` | 945,0 [559,9 ; 972,4] (6,0 ; 1 rép.) |
| `bin-c3-rs` | 528,0 [286,9 ; 591,8] (6,0 ; 1 rép.) |
| `bin-c4-rs` | 405,7 [247,3 ; 405,7] (6,0 ; 1 rép.) |
| `bin-c8-rs` | 101,4 [61,8 ; 101,4] (6,0 ; 1 rép.) |
| `pam4-c4-rs` | 493,0 [300,2 ; 493,6] (6,0 ; 1 rép.) |
| `p0-c2-rs` | 401,6 [155,4 ; 632,9] (6,0 ; 1 rép.) |
| `p1d2-c1-rs` | 318,4 [51,4 ; 1 202,6] (6,0 ; 1 rép.) |
| `p1d2-c2-rs` | 187,1 [53,4 ; 400,1] (6,0 ; 1 rép.) |
| `p1d3-c1-rs` | 158,4 [16,0 ; 955,6] (6,0 ; 1 rép.) |
| `p1d3-c1-fins-rs` | 218,7 [27,8 ; 1 047,8] (6,0 ; 1 rép.) |
| `mix248-prop-rs` | 102,0 [32,8 ; 193,3] (6,0 ; 1 rép.) |
| `mix248-equi-rs` | 119,1 [61,2 ; 141,3] (6,0 ; 1 rép.) |
| `mix1248-prop-rs` | 84,1 [12,4 ; 347,8] (6,0 ; 1 rép.) |
| `mix248-prop-b-rs` | 109,3 [35,7 ; 204,1] (6,0 ; 1 rép.) |

Frontière sur les valeurs (sans intervalles, pour information) : `bin-c2-rs`.

**Frontière prudente** (dominance à intervalles par états disjoints, émissions complètes, résolutions retenues ÷1) : `bin-c1`, `bin-c2`, `p0-c2`, `p1d2-c1`, `p1d2-c1-forts`, `p1d3-c1`, `p1d3-c1-fins`, `bin-c2-rs`, `bin-c3-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d3-c1-rs`, `p1d3-c1-fins-rs`.

- `bin-c4` dominée par `bin-c2-rs`.
- `pam4-c2` dominée par `bin-c2-rs`.
- `pam4-c4` dominée par `bin-c2-rs`.
- `pam8-c4` dominée par `bin-c2-rs`.
- `p1d2-c2` dominée par `bin-c2-rs`.
- `mix248-prop` dominée par `bin-c2`, `bin-c4`, `pam4-c4`, `pam8-c4`, `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `pam4-c4-rs`.
- `mix1248-prop` dominée par `bin-c2-rs`.
- `bin-c4-rs` dominée par `bin-c2-rs`.
- `bin-c8-rs` dominée par `bin-c2`, `bin-c4`, `pam4-c4`, `pam8-c4`, `p0-c2`, `p1d2-c1-forts`, `bin-c2-rs`, `bin-c3-rs`, `p0-c2-rs`.
- `pam4-c4-rs` dominée par `bin-c2-rs`.
- `p1d2-c2-rs` dominée par `bin-c2-rs`.
- `mix248-prop-rs` dominée par `bin-c2`, `bin-c4`, `pam4-c4`, `pam8-c4`, `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `pam4-c4-rs`.
- `mix248-equi-rs` dominée par `bin-c2`, `bin-c4`, `pam4-c4`, `pam8-c4`, `p0-c2`, `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `pam4-c4-rs`, `p0-c2-rs`.
- `mix1248-prop-rs` dominée par `bin-c2-rs`.
- `mix248-prop-b-rs` dominée par `bin-c2`, `pam4-c4`, `pam8-c4`, `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `pam4-c4-rs`.

### `p1d2-c2-rs` contre `mix248-prop-rs`, `mix248-equi-rs` - excursion inégale (témoin ± 0,5, B de P1 ± 0,2) - codes souples

Verdict : **incomplet (pas de capture directe valide en ÷1,5, ÷2, ÷3 : amendement 5)** (sur ÷1 ; SANS ÷1,5, ÷2, ÷3 (pas de capture directe valide, ou rejeu non validé) ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 74.
- contre `mix248-equi-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 69.

### `p1d2-c2-rs` contre `mix248-prop-b-rs` - excursion appariée (amendement 2 : témoin aux niveaux de B) - codes souples

Verdict : **incomplet (pas de capture directe valide en ÷1,5, ÷2, ÷3 : amendement 5)** (sur ÷1 ; SANS ÷1,5, ÷2, ÷3 (pas de capture directe valide, ou rejeu non validé) ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix248-prop-b-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 93.

### `p1d3-c1-rs` contre `mix1248-prop-rs` - excursion inégale - codes souples

Verdict : **incomplet (pas de capture directe valide en ÷1,5, ÷2, ÷3 : amendement 5)** (sur ÷1 ; SANS ÷1,5, ÷2, ÷3 (pas de capture directe valide, ou rejeu non validé) ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix1248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 343.

### `p1d3-c1-fins-rs` contre `mix1248-prop-rs` - excursion inégale - codes souples

Verdict : **incomplet (pas de capture directe valide en ÷1,5, ÷2, ÷3 : amendement 5)** (sur ÷1 ; SANS ÷1,5, ÷2, ÷3 (pas de capture directe valide, ou rejeu non validé) ; hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)).

- contre `mix1248-prop-rs` : P1 significativement meilleure en aucune ; témoin significativement meilleur en aucune ; intervalles qui se chevauchent en ÷1.
  États par émission qu'il faudrait, si les fractions observées se maintenaient (CALCUL) : ÷1 : P1 devant, 125.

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

## Information (explication, pas critère)

`information_bit_s` en Kio/s (borne sans code, METRIQUES.md §2 ; moyenne des répétitions pondérée par la durée).

| Condition | ÷1 |
|---|---|
| `aplats-9` | 0,0 |
| `bin-c1` | 1 163,4 |
| `bin-c2` | 1 271,7 |
| `bin-c4` | 464,1 |
| `pam4-c2` | 1 001,9 |
| `pam4-c4` | 682,9 |
| `pam8-c4` | 904,4 |
| `p0-c2` | 693,4 |
| `p1d2-c1` | 623,2 |
| `p1d2-c1-forts` | 870,5 |
| `p1d2-c2` | 290,6 |
| `p1d3-c1` | 277,6 |
| `p1d3-c1-fins` | 382,5 |
| `mix248-prop` | 235,3 |
| `mix1248-prop` | 256,0 |
| `bin-c2-rs` | 1 246,8 |
| `bin-c3-rs` | 751,9 |
| `bin-c4-rs` | 471,1 |
| `bin-c8-rs` | 118,5 |
| `pam4-c4-rs` | 711,2 |
| `p0-c2-rs` | 697,9 |
| `p1d2-c1-rs` | 616,9 |
| `p1d2-c2-rs` | 309,5 |
| `p1d3-c1-rs` | 268,5 |
| `p1d3-c1-fins-rs` | 390,4 |
| `mix248-prop-rs` | 238,8 |
| `mix248-equi-rs` | 172,2 |
| `mix1248-prop-rs` | 227,5 |
| `mix248-prop-b-rs` | 249,3 |
