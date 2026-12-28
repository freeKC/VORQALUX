# Fuzzing guidé par la couverture : première campagne (2026-12-28)

Date : 2026-12-28. Cadre : ligne `IND-I5-04` de `docs/backlog.csv` ; surfaces et protections dans
[`docs/security/THREAT_MODEL.md`](../../docs/security/THREAT_MODEL.md) ; cibles et mode d'emploi dans
[`fuzz/README.md`](../../fuzz/README.md).

Étiquettes : **TEST** pour ce qui a été exécuté ; **NOT RUN** pour ce qui ne l'a pas été. Rien ici
n'est une mesure de sûreté : une campagne sans constat ne prouve pas l'absence de défaut.

## 1. Résultat

- Les 26 cibles ont tourné chacune 1 800 secondes avec 8 processus (TEST) : 11 525 253 613 exécutions en
  tout, 13,4 heures de passage à 8 processus.
- **Aucun défaut du produit n'a été trouvé par cette campagne.** Aucune allocation hors borne
  (512 Mo par allocation, 2 Go en tout) et aucune entrée de plus de 60 secondes.
- Deux cibles ont signalé des entrées fautives, `fontaine` et `merkle`. Dans les deux cas le défaut
  était dans la cible d'essai (§ 4). Les deux cibles ont été corrigées, les entrées rejouées sans
  faute, et chaque cible corrigée a tourné de nouveau 1 800 secondes sans entrée fautive (TEST).
- Les deux défauts du produit connus de ce chantier avaient été trouvés avant la campagne, par les
  essais stables des cibles (nom réservé de Windows après troncature ; reprise d'une session
  au-delà de la taille admise) ; ils sont corrigés et gardés dans
  `fuzz/cibles/tests/regressions.rs`.

## 2. Conditions

| | |
|---|---|
| Machine | PC Linux x86-64, 24 fils, partagé avec d'autres travaux pendant la campagne (charge moyenne de 30 relevée une fois, en fin de campagne) |
| Environnement | conteneur Debian 13 avec `g++`, sans réseau ; dépôt monté tel quel |
| Outils | `rustc 1.103.0-nightly (69d1f356e 2026-12-27)`, `cargo-fuzz 0.13.2`, libFuzzer en mode `-fork=8` |
| Assainisseur | AddressSanitizer (réglage par défaut de `cargo-fuzz` ; symbole `__asan_init` présent dans les programmes) |
| Profil | `release` de `fuzz/Cargo.toml` : contrôles de débordement et assertions de débogage gardés, sauf dans `raptorq` |
| Commande | `tools/fuzz.sh --toutes --duree 1800 --jobs 8` |
| Options libFuzzer | `-max_total_time=1800`, `-max_len` de la table des cibles, `-timeout=60`, `-rss_limit_mb=2048`, `-malloc_limit_mb=512`, `-ignore_crashes=1` |
| Graines | celles du dépôt (`fuzz/graines`), lues seulement |
| Révision | `0b587416` (tête du lot de fuzzing) pour la campagne ; `77abc7d6` pour la relance de `fontaine` ; `916a62e7` pour celle de `merkle` |

Le code du produit a changé après `0b587416` (interface C 3.3, application de bureau 0.3.5, crates
en 0.4.0) : ces changements n'ont pas été soumis à la campagne.

## 3. Bilan par cible

« Couverture » est le compteur d'arêtes de libFuzzer (`cov`) à la fin du passage, propre à chaque
programme ; ce n'est pas un taux de couverture du code. « Corpus » compte les entrées gardées.
La machine étant partagée, les nombres d'exécutions ne se comparent pas d'un passage à l'autre.

| Cible | Durée (s) | Exécutions | Couverture | Corpus | Entrées fautives |
|---|---:|---:|---:|---:|---:|
| `bandeau_ff1` | 1 808 | 426 221 014 | 624 | 109 | 0 |
| `bloc_ff1` | 1 808 | 1 230 242 954 | 139 | 18 | 0 |
| `bloc_ldpc` | 1 802 | 118 683 | 647 | 62 | 0 |
| `catalogue_d1` | 1 808 | 2 658 778 640 | 213 | 25 | 0 |
| `config_json` | 1 811 | 822 198 860 | 5 395 | 7 173 | 0 |
| `contenu_livre` | 1 810 | 318 102 378 | 1 253 | 1 184 | 0 |
| `etat_emetteur` | 1 810 | 50 439 022 | 4 876 | 204 | 0 |
| `fontaine` | 2 930 | 7 298 226 | 3 498 | 1 418 | 27 936 |
| `geometrie_image` | 1 810 | 2 330 489 449 | 255 | 105 | 0 |
| `image_brute` | 1 803 | 353 258 | 1 845 | 909 | 0 |
| `image_ff1` | 1 827 | 34 828 | 16 576 | 1 691 | 0 |
| `image_p0` | 1 812 | 102 267 | 11 000 | 1 424 | 0 |
| `ingestion_ff1` | 1 825 | 336 075 | 9 939 | 2 779 | 0 |
| `interface_c` | 1 809 | 565 583 177 | 2 352 | 2 396 | 0 |
| `jeu_de_captures` | 1 811 | 306 440 361 | 1 680 | 3 508 | 0 |
| `manifeste` | 1 811 | 233 403 254 | 1 387 | 1 468 | 0 |
| `merkle` | 1 803 | 2 385 922 | 3 562 | 64 | 36 |
| `mjpeg` | 1 808 | 106 736 020 | 2 910 | 1 931 | 0 |
| `nom_fichier` | 1 810 | 382 880 590 | 544 | 478 | 0 |
| `paquet_e3` | 1 808 | 577 562 388 | 467 | 140 | 0 |
| `paquet_v1` | 1 809 | 273 452 297 | 424 | 133 | 0 |
| `paquet_v2` | 1 810 | 39 781 312 | 529 | 174 | 0 |
| `programme_ff1` | 1 814 | 1 171 571 897 | 708 | 498 | 0 |
| `recepteur_v1` | 1 804 | 744 237 | 11 186 | 2 828 | 0 |
| `reed_solomon` | 1 812 | 17 091 343 | 403 | 292 | 0 |
| `reprise_session` | 1 823 | 2 905 161 | 8 992 | 880 | 0 |

Relances après correction de la cible (TEST) :

| Cible | Révision | Durée (s) | Exécutions | Couverture | Corpus | Entrées fautives |
|---|---|---:|---:|---:|---:|---:|
| `fontaine` | `77abc7d6` | 1 812 | 6 958 795 | 3 561 | 1 647 | 0 |
| `merkle` | `916a62e7` | 1 811 | 1 118 412 | 3 557 | 51 | 0 |

Données : [`data/fuzzing_20261228/`](data/fuzzing_20261228/) (`bilan_campagne.tsv`,
`bilan_relances.tsv`, tels qu'écrits par `tools/fuzz.sh`).

## 4. Les deux constats

**`fontaine` : 27 936 entrées fautives, défaut de la cible.** La cible tire de l'entrée le premier
identifiant d'une suite de symboles et en fabrique `n` à la suite. Près de `u32::MAX`, l'addition
dépassait dans la cible elle-même (`(debut..).take(n)`), avant tout appel au produit. Correction :
`fuzz/cibles/src/transport.rs` (`checked_add`). Preuves (TEST) : l'essai
`fontaine_suite_de_symboles_pres_du_dernier_identifiant` échoue sans la correction et passe avec ;
les 27 936 entrées rejouées avec la cible corrigée ne plantent plus ; relance de 1 812 secondes sans
entrée fautive. La durée de 2 930 secondes du premier passage vient du temps pris à écrire ces
entrées.

**`merkle` : 36 entrées fautives, défaut de la cible.** La cible affirmait qu'aucune preuve tirée de
l'entrée ne pouvait être admise. Le fuzzer a présenté la racine elle-même comme feuille, avec une
preuve vide et l'index 0 : `verify_proof` l'admet, à juste titre, c'est l'identité d'un arbre sans
étage. Le produit n'atteint pas ce cas : `verify_record` tient la profondeur du manifeste et
calcule la feuille à partir des octets reçus, ce que la même cible vérifie par ailleurs (profondeur
altérée refusée). Correction : la propriété dit maintenant quelles preuves sont vraies pour l'arbre
de deux feuilles de la cible (chaque feuille avec sa sœur, et le cas sans étage) et exige le refus de
toutes les autres (`fuzz/cibles/src/contenu.rs`). Preuves (TEST) : l'essai
`merkle_racine_presentee_comme_feuille` échoue sans la correction et passe avec ; les 36 entrées
rejouées passent ; relance de 1 811 secondes sans entrée fautive.

## 5. Limites

- **Trente minutes par cible, une seule fois.** Six cibles lentes ont fait moins d'un million
  d'exécutions : `image_ff1` (34 828), `image_p0` (102 267), `bloc_ldpc` (118 683), `ingestion_ff1`
  (336 075), `image_brute` (353 258), `recepteur_v1` (744 237). Ce sont aussi celles qui portent le
  plus de code. Leur exploration est courte.
- **Taux de couverture du code : NOT RUN** (`cargo fuzz coverage` n'a pas été lancé). On ne sait pas
  quelles lignes des décodeurs n'ont jamais été atteintes.
- **Surfaces sans cible** : celles que liste le § 3 du modèle de menace (pipeline à fils, collecteur
  multi-sources, liaisons JNI, module WebAssembly de réception, code Kotlin, Swift et JavaScript,
  accès aux webcams).
- **Pas de dictionnaire**, pas d'autre assainisseur qu'AddressSanitizer, Linux x86-64 seulement.
- Les corpus de travail (128 Mo) restent sur la machine d'essai ; ils ne sont pas versés au dépôt.

## 6. Suite proposée

1. Redonner plusieurs heures aux six cibles lentes, sur une machine libre.
2. Produire le rapport de couverture et ajouter des graines ou des cibles là où il montre des trous.
3. Rejouer une campagne avant chaque version qui touche un décodeur, sur la révision publiée, et
   ajouter une cible pour les fonctions d'interface nouvelles.
