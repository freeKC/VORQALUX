# Optical Lab : séance 1, premier contact physique (2026-12-03)

Mise à jour du 2026-12-03, 14 h 30 : une salve de cinq rafales prise à midi est décrite au §9 (elle ne modifie pas les §1 à §8, qui portent sur la rafale du matin).

Statut : **PRÉLIMINAIRE**. Une seule rafale de mesure exploitée, tronquée (352 images sur 386),
une seule visite de 6 états (≈ 0,4 s) par condition, aucune répétition. Séance interrompue à
9 h 19 (téléphone débranché). Les chiffres « RS dur » sont des **mesures physiques** (écran réel
filmé par le téléphone réel, décodage sur le PC) ; les chiffres « codes souples » sont un **rejeu
hors ligne, à bits connus**, des valeurs reçues. Aucun n'est un transfert de fichier ; aucune
donnée de la rafale n'a été décodée sur le téléphone.

Pièces : `research/reports/data/lab_seance1_20261203/` (sondage, banc de stockage, auto-tests de
l'émetteur, contrôle du réglage, analyse et rejeu des codes de la rafale dont `codes.csv`, banc de
décodage sur le téléphone ; `corrections/` : validation croisée, journal de l'émetteur par état,
recalculs de la relecture). Captures brutes hors dépôt : `D:/dev/VORQALUX/work/lab/seance1-20261203/`
(`A-d1/capture-interrompu/…/luma.raw` partiel, SHA-256 `38ac660e…2a514b`, 2 925 490 176 octets ;
`codes_states.csv`, source de la validation croisée, 3 Mo). Le jeu complet
(`s1_A-d1_091552`, 3 201 638 400 octets, SHA-256 `6bc0ce33…fc25391c8` vérifié des deux côtés) a
été rapatrié à 10 h 47 après rebranchement du téléphone : §4 bis ; le jeu partiel en est le
préfixe exact (comparaison octet à octet).

## 1. Matériel et conditions

| Élément | Valeur |
|---|---|
| Émetteur | `lab-tx` (arbre `1f871d2`), écran interne 3200 × 2000 à 120 Hz nominaux (**115,8 Hz mesurés**, −3,5 %), **HDR actif**, plein écran |
| Récepteur | Galaxy S24+ (SM-S926B, Android 17), caméra arrière principale, application `com.vorqalux.lab` |
| Capture | YUV 3840 × 2160 à 30 i/s, luma seule, pose 8 ms, ISO 77, mise au point 3,083 dioptries (32 cm), téléphone posé |
| Géométrie mesurée | 0,924 pixel capteur par pixel d'écran (médiane), résidu d'homographie 1,17 px ; 352 images verrouillées sur 352, 318 identifiées |
| Campagne | `seance1/modulations_ecranA.json` (étiquette 228794F4), 15 états/s nominaux (tenue de 8 rafraîchissements), 29 conditions (aplats + 28 conditions de données), tour de 11,8 s |
| Émission | 3 239 présentations en 28 s, 116 rafraîchissements manqués (estimation), **100 états prolongés sur 398** (84 d'un rafraîchissement, 16 de deux), dernier état coupé par la fin d'émission (3 rafraîchissements sur 8) ; le journal de l'émetteur est passé à l'analyse |
| Outils | `vqlab analyze`, `vqlab codes --interleave aucun,etat --batch 3` (binaires du commit `1f871d2`, copie figée dans le dossier de séance) ; validation croisée par `multirecepteurs.soft_points` (outil figé), faite à la relecture |

Le PC exécutait en même temps des lots de calcul (processeur chargé) : c'est une cause possible,
non vérifiée, des états prolongés.

## 2. Ce que le téléphone offre (sondage et bancs)

- Tailles YUV de la caméra principale : 4080 × 3060, 4000 × 3000, 3840 × 2160, 2560 × 1440 à
  30 i/s ; 1920 × 1080, 1280 × 720, 640 × 480 à 60 i/s. **960 × 540 n'est pas offert** (la
  résolution ÷4 sort des résolutions exigées du verdict multi-récepteurs, MODULATIONS.md §6.1,
  amendement 5). Pose 0,085 à 100 ms, ISO 25 à 3200, base de temps REALTIME, `MANUAL_SENSOR`.
- Écriture du stockage interne : 4 Gio en 3,62 s, **1 132 Mio/s** (segment le plus lent
  917 Mio/s). La rafale 4K de 386 images s'est écrite sans aucune perte (`pool_drops` 0).
- Rapatriement par adb (`run-as … cat`) : **≈ 14 Mio/s** sur la rafale 4K (2,72 Gio en 196 s
  d'après les horodatages des fichiers ; transfert interrompu, débit non mesuré par l'outil ;
  7,8 Mio/s mesurés par `check` sur le réglage), soit ≈ 3,6 min pour 3 Gio. C'est la durée
  dominante d'une séance.
- Décodage LDPC sur le téléphone (`vqlab codes-bench` compilé pour arm64, un fil, canal
  SYNTHÉTIQUE BI-AWGN, décodeur flottant du labo, écran en veille, une passe ; aucune donnée de
  la rafale) :

| Code | Mbit/s codés au seuil | Mbit/s codés à +1 dB | Écart à la limite |
|---|---|---|---|
| LDPC(16128, 8064), 1/2 | 4,1 | 11,3 | 0,92 dB |
| LDPC(16128, 10752), 2/3 | 4,0 | 13,1 | 0,68 dB |
| LDPC(16128, 13440), 5/6 | 6,2 | 19,8 | 0,58 dB |
| LDPC(2016, 1680), 5/6 | 14,6 | 32,4 | 1,05 dB |
| RS(255,191) dur | 28,7 | 33,1 | 3,80 dB |

## 3. Réglage de séance (étape A-reglage, 1920 × 1080)

Pose 8,000 ms confirmée, ISO déduit de l'exposition automatique 77, mise au point verrouillée à
3,083 dioptries, blanc de la rampe à 182 (non écrêté), noir à 5,8, dynamique 176 codes. Sur les
25 images verrouillées (mire affichée) : 15 marqueurs, résidu 0,51 à 0,83 px (médiane 0,56),
0,46 pixel capteur par pixel d'écran. L'étape est sortie en ÉCHEC (25 images verrouillées sur 62)
parce que l'émetteur a commencé à afficher 1,2 s après le début de la capture ; les étapes
suivantes ont reçu `warmup_ms=4000` et la rafale 4K a commencé mire affichée (première image :
condition 3).

## 4. Résultats de la rafale 4K (A-d1, préliminaire)

Débits en Kio/s. « Brut affiché » : à 15 états/s nominaux. Les autres colonnes divisent par la
durée d'affichage corrigée par le journal de l'émetteur (≈ 14,0 à 14,7 états/s effectifs) :
durée nominale des 6 états × taux de prolongation moyen de la condition sur toute l'émission
(correction statistique ; sur la visite réellement filmée, l'écart est de ±2 %, par exemple
bin-c3-rs 578,6 au lieu de 567,0 en code souple, bin-c2-rs 935,5 au lieu de 945,0). Chaque débit
porte sur **une seule fenêtre de ≈ 0,4 s** : ce n'est pas un débit soutenu.
« Information » : information mutuelle mesurée entre bits affichés et valeurs reçues.
« RS dur » : octets des blocs RS(255,191) **uniques**, corrigés et vérifiés par CRC (187 octets par
bloc, union des images d'un état). « Codes souples validés » : rejeu hors ligne avec le meilleur
code de la liste de `vqlab codes` (LDPC de 2 016 ou 16 128 bits, RS(255,k) dur ou à effacements ;
entrelacement aucun ou par état), **choisi par validation croisée à deux plis par parité d'état**
(amendement 4 : le code des états pairs est choisi sur les impairs et inversement), k/8 octets par
bloc correct (CRC non déduit), meilleure observation de chaque état. Pour les modulations à
plusieurs classes (Haar, témoins), valeur par classe de l'amendement 4 (un code par classe, blocs
sommés). « best.csv » : code choisi et évalué sur les mêmes états (**estimation optimiste**).
Entre crochets : intervalle à 95 % conservateur par états (6 états, donc très large).

| Condition | Erreur symbole | Brut affiché | Information | RS dur [IC] | Codes souples validés [IC] (code, blocs faux) | best.csv (optimiste) |
|---|---|---|---|---|---|---|
| binaire 2 px (`bin-c2-rs`) | 8,5 % | 2 018,7 | 1 246,8 | 0,0 [0 ; 559,9] (0 / 3 240 blocs) | **945,0** [559,9 ; 972,4] (LDPC 1/2 dans les deux plis, 12 / 408) | 945,0 |
| binaire 3 px (`bin-c3-rs`) | 2,8 % | 896,2 | 751,9 | **359,8** [147,0 ; 537,1] (821 / 1 434) | **528,0** [286,9 ; 591,8] (LDPC 3/4 ou 2/3 selon le pli, 21 / 180) | 567,0 |
| binaire 4 px (`bin-c4-rs`) | 0,4 % | 504,7 | 471,1 | **342,7** [200,2 ; 357,6] (774 / 810) | 405,7 [247,3 ; 405,7] (LDPC 5/6, 0 / 102) | 405,7 |
| binaire 8 px (`bin-c8-rs`) | 0,0 % | 126,2 | 118,5 | 82,3 [47,4 ; 87,2] | 101,4 [61,8 ; 101,4] (LDPC court 5/6, 0 / 204) | 101,4 |
| PAM4 4 px (`pam4-c4-rs`) | 16,1 % | 1 009,5 | 711,2 | 0,0 [0 ; 282,8] | 493,0 [300,2 ; 493,6] (LDPC court 1/2, 2 / 1 638) | 493,0 |
| PAM8 4 px (`pam8-c4`, non codée) ¹ | 34,4 % | 1 514,2 | 870,7 | sans objet | 486,5 [292,8 ; 492,8] (LDPC court 1/3, 32 / 2 460 dont 2 non détectés) | 505,4 ¹ |
| P0 Haar 2 px (`p0-c2-rs`) ² | 21,4 % | 2 018,9 | 697,9 | 292,8 [61,5 ; 849,8] | 401,6 [155,4 ; 632,9] par classe (étage B seul) | 401,6 |
| P1 Haar D2 1 px (`p1d2-c1-rs`) | 42,4 % | 8 075,7 | 616,9 | 242,4 [14,3 ; 2 499,4] | 318,4 [51,4 ; 1 202,6] par classe (étage B seul) | 356,3 |
| P1 Haar D2 1 px « forts » (non codée) | 39,4 % | 8 075,7 | 870,5 | sans objet | 515,2 [118,2 ; 1 368,5] par classe (B + E1) | 515,2 |
| P1 Haar D2 2 px (`p1d2-c2-rs`) | 35,2 % | 2 018,6 | 309,5 | 81,4 [6,1 ; 658,7] | 187,1 [53,4 ; 400,1] par classe | 194,7 |
| P1 Haar D3 1 px (`p1d3-c1-rs`) | 46,5 % | 8 074,2 | 268,5 | 76,7 [1,6 ; 2 310,1] | 158,4 [16,0 ; 955,6] par classe | 163,3 |
| P1 Haar D3 « fins » (`p1d3-c1-fins-rs`) | 44,5 % | 8 074,2 | 390,4 | 0,0 [0 ; 2 240,6] | 218,7 [27,8 ; 1 047,8] par classe | 230,3 |
| témoin `mix248-equi-rs` ² | 18,4 % | 288,2 | 172,2 | 65,3 [18,9 ; 137,7] | 119,1 [61,2 ; 141,3] par classe | 122,0 |
| témoin `mix248-prop-b-rs` | 25,9 % | 807,5 | 249,3 | 68,2 [9,6 ; 296,5] | 109,3 [35,7 ; 204,1] par classe (classe 8 px en RS dur) | 122,8 |
| témoin `mix248-prop-rs` | 30,7 % | 807,5 | 238,8 | 30,6 [2,3 ; 249,3] | 102,0 [32,8 ; 193,3] par classe | 113,7 |
| témoin `mix1248-prop-rs` | 42,8 % | 2 484,0 | 227,5 | 26,6 [0,6 ; 719,2] | 84,1 [12,4 ; 347,8] par classe (classe 8 px en RS dur) | 92,5 |

¹ PAM8 : `vqlab` divise par une durée trop courte (rapport de prolongation 0,985) parce qu'il compte
l'état coupé par la fin d'émission (tour 2, jamais filmé) ; recalculé sans cet état (rapport
1,023) : 486,5 au lieu de 505,4 et information 870,7 au lieu de 904,4 (487,8 sur la visite
filmée). Les 2 blocs faux non détectés ne sont écartés que par l'oracle (vérité connue).
² Avec un code unique sur toute la condition (validé) : `p0-c2-rs` 479,6 [291,0 ; 481,9]
(LDPC 1/4, 2 / 408) ; `mix248-equi-rs` 133,2 [78,4 ; 137,9].

CRC de 4 octets déduit (comme en RS dur) : bin-c2-rs 941,2 ; bin-c3-rs 526,5 ; pam4-c4-rs 477,3 ;
pam8-c4 463,4 (−3 à −5 % pour les codes de 2 016 bits, −0,3 % pour ceux de 16 128). Les colonnes
RS dur (union des observations, k − 4) et codes souples (meilleure observation, k) ne sont pas
homogènes : le rejeu RS(255,191) dur de `vqlab codes` donne 344,7 et 340,5 Kio/s pour bin-c3-rs et
bin-c4-rs (au lieu de 359,8 et 342,7).

Compléments (`codes.csv`, entrelacement « etat ») pour le binaire 2 px : LDPC(16128, 5376)
(rendement 1/3) décode 408 blocs sur 408 (204 / 204 dans chaque pli), soit 649,1 Kio/s utiles
[395,7 ; 649,1] ; LDPC(16128, 10752) (2/3) n'en décode aucun. Au rendement 1/2, les 3 % de blocs
perdus sont une moyenne (13 % dans l'état 0, 59 / 68). Sans entrelacement, le rendement 1/2 perd
38 % des blocs au lieu de 3 % : les erreurs sont groupées dans l'image. La jumelle non codée
`bin-c2` (données PRBS, 3 états seulement, jeu tronqué) donne 976,9 [428,4 ; 976,9] avec le même
code, 0 / 204 bloc faux, inchangé en validation croisée.

Par étage (`stages.csv`) : dans toutes les modulations Haar, les étages à blocs de 1 px sont
perdus (rapport signal/bruit de −20 à −43 dB, information ≤ 0,01 bit), ceux à 2 px sont faibles
(−3 à −21 dB) ; l'étage de base passe à 7 à 10,6 dB avec l'amplitude nominale de 0,2, mais à
4,6 dB pour « forts » (amplitude 0,1) et 2,5 à 2,6 dB pour « fins » (0,05) ; les étages de détail
à 4 px sont faibles (−1,7 à +2,2 dB, erreur binaire 9 à 16 %). Le capteur échantillonne l'écran à
0,92 pixel par pixel : une cellule de 1 px est très atténuée sans être muette (binaire 1 px,
`bin-c1` : erreur symbole 30 %, 0,15 bit par symbole, 1 163 Kio/s d'information, non décodable
par la famille de codes, dont le rendement minimal est 1/4) ; les étages Haar à 1 px cumulent
cette atténuation et une amplitude nominale faible (0,0125 à 0,06).

## 4 bis. Jeu complet (386 images), ajouté le 2026-12-03 à 11 h 20

Pièces : `data/lab_seance1_20261203/A-d1-complet/`. Contrôle de l'étape : 386 images sur 386,
aucune perdue, 386 verrouillées, 348 identifiées, 0,922 pixel capteur par pixel d'écran, résidu
1,18 px, blanc de la rampe 206, noir 7,6 ; verdict ALERTE (états prolongés de l'émetteur).

- **Les 14 conditions codées sont inchangées** : mêmes blocs, mêmes débits RS dur et mêmes
  meilleurs codes que sur le jeu partiel (25 lignes de `best.csv` identiques sur 28). Les
  tableaux du §4 et la validation croisée valent donc pour le jeu complet.
- **Trois conditions non codées gagnent des états** (elles sont revues en fin de rafale) :

| Condition | Jeu partiel | Jeu complet |
|---|---|---|
| `bin-c2` (binaire 2 px, PRBS) | 3 états ; LDPC 1/2 : 976,9 [428,4 ; 976,9], 0 / 204 bloc faux | 6 états ; LDPC 1/2 : **826,1** [437,4 ; 951,2], 63 / 408 blocs faux (15 %) ; LDPC 1/3 : 649,7 [395,1 ; 651,3], 1 / 408 |
| `bin-c4` (binaire 4 px, PRBS) | 2 états ; 387,2 [128,7 ; 398,8] | 8 états ; 378,4 [243,6 ; 397,1] |
| `pam4-c4` (PAM4 4 px, PRBS) | 6 états ; 476,4 [289,0 ; 478,7] | 7 états ; 476,7 [306,5 ; 478,7] |

  Valeurs de `best.csv` (code choisi et évalué sur les mêmes états ; validation croisée non
  refaite pour ces trois lignes).
- **Conséquence pour la lecture.** Le binaire 2 px au rendement 1/2 est au bord du seuil : selon
  la visite, il perd 0 %, 3 % ou 15 % de ses blocs (976,9 sur 3 états, 945,0 pour `bin-c2-rs`,
  826,1 sur 6 états pour `bin-c2`). Le rendement 1/3 tient dans les deux jumelles (649,1 et
  649,7 Kio/s, 0 et 1 bloc faux sur 408). Le point 2 du §5 reste vrai pour `bin-c2-rs` (borne
  basse 559,9) ; la jumelle `bin-c2` ne l'établit pas (borne basse 437,4). Le point 3 se lit
  désormais : meilleure estimation 945,0 (`bin-c2-rs`), 826,1 pour la jumelle sur 6 états.

**Décodeur produit sur le téléphone** (`vq-softfec`, commit `82f24e5`, TEST du 2026-12-03, canal
SYNTHÉTIQUE, un fil, médiane de 5 passes, `data/…/telephone_softfec/speed.csv`) : les 39 vecteurs
figés du décodeur entier sont reproduits à l'identique sur le Galaxy S24+ (arm64) ; en lots de
16 blocs, LDPC(16128, 8064) décode 17,6 Mbit/s codés au seuil et 56,4 à +1 dB, LDPC(16128, 5376)
27,3 et 70,0, LDPC(16128, 13440) 28,7 et 106,8. À titre de repère (CALCUL), 1 024 Kio/s utiles au
rendement 1/2 demandent 16,8 Mbit/s codés.

## 5. Lecture

1. **100 Kio/s : établi sur cette capture**, par la chaîne instrumentée avec le code actuel
   RS(255,191) en décision dure : binaire 3 px 359,8 Kio/s [147,0 ; 537,1] (821 blocs uniques
   vérifiés sur 1 434) et binaire 4 px 342,7 Kio/s [200,2 ; 357,6] (774 sur 810), aucun faux
   positif. La borne basse dépasse 100 Kio/s pour les deux. Portée : une rafale, une visite de
   6 états (≈ 0,4 s) par condition, pas un transfert, pas répété.
2. **500 Kio/s : établi seulement en rejeu à codes souples, par le binaire 2 px** :
   `bin-c2-rs` 945,0 Kio/s validés [559,9 ; 972,4] (même code LDPC 1/2 dans les deux plis ;
   931,8 [552,1 ; 958,9] CRC déduit et sur la durée de la visite filmée), seule condition dont la
   borne basse dépasse 500. En valeur ponctuelle seulement : binaire 3 px 528,0 [286,9 ; 591,8]
   (567,0 sans bloc faux si l'on retient a posteriori le code 2/3) et P1 « forts » 515,2
   [118,2 ; 1 368,5] (par classe). **Non atteint** : PAM4 4 px 493,0 [300,2 ; 493,6] et PAM8 4 px
   486,5 [292,8 ; 492,8] (le 505,4 de `best.csv` vient de la durée faussée, note ¹). Réserves du
   rejeu : bits connus pour étalonner les LLR et juger le succès d'un bloc (§6).
3. **1 024 Kio/s (1 Mio/s) : non atteint.** Meilleure estimation ponctuelle 945,0 Kio/s
   (`bin-c2-rs`, borne basse 559,9 ; 12 blocs perdus sur 408) ; la jumelle `bin-c2` (3 états) donne
   976,9 [428,4 ; 976,9]. Au rendement 1/2, même sans perte, `bin-c2-rs` plafonne à 973,6 Kio/s ;
   le rendement 2/3 ne décode rien. L'information mesurée (1 246,8 Kio/s) dépasse 1 024 : la cible
   n'est pas exclue, elle demanderait un code de rendement ≈ 0,52 à 0,64 qui décode à ce bruit
   (non testé).
4. **Ondelettes : aucun avantage observé, infériorité non établie.** En valeur, le binaire au
   meilleur pas de cellule (3 px en RS dur, 2 px en codes souples) est devant toutes les variantes
   P1 et tous les témoins. Au critère de l'amendement 3 (bas_E > haut_F), l'écart n'est
   significatif en RS dur que contre `mix248-equi-rs`, et en codes souples validés que contre
   `p1d2-c2-rs` et les quatre témoins mixtes ; il ne l'est pas contre les variantes P1 à 1 px ni,
   par classe, contre `p0-c2-rs`. À cellule égale de 2 px, P0 décode en RS dur là où le binaire
   échoue (292,8 contre 0). Face à leurs témoins appariés, les variantes P1 sont devant en valeur
   (RS dur 81,4 contre 30,6 pour `p1d2-c2-rs` / `mix248-prop-rs` ; exception : `p1d3-c1-fins-rs`
   en RS dur, 0 contre 26,6), sans écart significatif. Une
   résolution, une distance, une rafale de 6 états, HDR actif, amplitudes P1 non optimisées
   (« forts » : +40 % d'information) : la comparaison multi-récepteurs (plusieurs résolutions,
   8 rafales selon l'amendement 5) n'est pas faite : NOT RUN.

## 6. Réserves

- **Une rafale, une visite de 6 états par condition** : les intervalles par états sont très
  larges (binaire 4 px en RS dur : fraction de blocs vérifiés entre 0,56 et 1,00). Aucune
  répétition, aucune mesure de tenue dans la durée (dérive, thermique, phase).
- **Phase caméra / écran non maîtrisée** : aucun état capté proprement en une seule image
  (≥ 99 % des symboles) dans les conditions 12 à 25, dont 11 des 14 conditions codées (tous les
  binaires codés, PAM4, P0, P1 et `mix248-prop-rs`), contre 1 à 6 états propres dans chacune des
  conditions 3 à 11 et 26 à 28 (la phase dérive au cours du tour). Les comparaisons entre conditions, et entre une condition et sa jumelle non codée,
  sont confondues avec la position dans le tour.
- **Images non identifiées** : 34 images verrouillées sans en-tête (318 identifiées sur 352), une
  image sur deux par salves de 2 ou 4, probablement à cheval sur un changement d'état (non
  démontré). Elles retirent des observations sans retirer de temps et n'éliminent aucun état ;
  touchées : `bin-c2-rs` (9 images exploitées sur 13), `bin-c8-rs`, `p1d2-c1-rs`,
  `mix1248-prop-rs`, `pam8-c4`, `p1d2-c1-forts`.
- **Jeu tronqué** : 352 images sur 386 (rapatriement interrompu), `meta.json` reconstitué
  (`make_partial.py`), conforme aux métadonnées par image (pose et ISO identiques sur les
  386 images). Seules `bin-c2` (3 états sur 6) et `bin-c4` (2 sur 6), hors tableau, sont
  incomplètes ; le jeu complet ne devrait changer aucune ligne du tableau.
- **Codes souples : rejeu hors ligne à bits connus.** La validation croisée (amendement 4) a été
  faite à la relecture sur le jeu partiel (3 états par pli, donc bruitée) : biais de sélection
  nul pour 7 lignes sur 16, de −3 à −11 % ailleurs (binaire 3 px : 567,0 → 528,0). Limites qui
  demeurent : les LLR sont étalonnés avec les bits connus, sur les états de parité opposée (ceux
  qui servent au choix du code sont donc étalonnés sur les états évalués) ; l'écart avec un
  étalonnage aveugle n'est pas mesuré (CODES.md §2.7) ; le succès d'un bloc est jugé par oracle
  (blocs faux non détectés observés : 2 sur 2 460 en PAM8, d'où la nécessité d'un CRC) ; le choix
  de la meilleure condition parmi 28 n'est pas corrigé ; CRC non déduit dans le tableau.
- **Ce n'est pas un transfert** : pas de fichier, pas de RaptorQ, pas de décodage sur le
  téléphone ; mires fixes, téléphone posé à 32 cm, cadrage fait à la main avec un aperçu.
- **Émission dégradée** : un quart des états prolongés (84 d'un rafraîchissement, 16 de deux),
  écran mesuré à 115,8 Hz ; l'analyse en tient compte en moyenne par le journal de l'émetteur
  (pas sur la visite filmée), mais l'effet sur les erreurs n'est pas isolé.
- **HDR actif**, photométrie non interprétable en niveaux absolus (étapes A-a1 / A-a2 NOT RUN).
- Débit de décodage du rejeu sur le PC non représentatif (machine chargée ; 52 min pour le lot).

## 7. Défauts de l'outillage révélés par la séance

| Défaut | État |
|---|---|
| Aperçu de cadrage tourné de 90° et déformé en paysage | corrigé (commit `343ae7d`), confirmé sur l'appareil |
| L'émetteur affiche 1,2 s après le début de la capture (`sleep 3` insuffisant) | contourné par `--extra warmup_ms=4000` ; à corriger dans `lab-run.sh` (attendre le journal de l'émetteur) |
| Rapatriement à ≈ 14 Mio/s (non journalisé quand il est interrompu), capture et rapatriement indissociables dans `lab-run.sh` | à faire : capturer d'abord toutes les étapes (plafond de l'application : 8 Gio), rapatrier ensuite |
| États prolongés à l'émission (25 %) | à diagnostiquer machine au repos |
| `analyze` (lecture du journal) compte l'état coupé par `--seconds` (3 rafraîchissements sur 8) dans le rapport de prolongation : durée de `pam8-c4` sous-estimée de 3,7 %, débits gonflés de 3,9 % | à corriger : ignorer un dernier état tel que `presents < hold` |
| `check` : médiane du résidu d'homographie calculée en comptant les images non verrouillées (0,00 px affiché au réglage) | à corriger |
| Le téléphone se verrouille si l'application est tuée (réinstallation) ; caméra coupée écran verrouillé | procédure : ne pas réinstaller en séance, vérifier `mWakefulness` avant chaque étape |
| `vqlab codes` : 52 min sur une rafale 4K, PC chargé (dont 1 524 s d'évaluation des codes) | prévu sur la machine de calcul (phase 3d) |

## 8. Suite

1. (fait, §4 bis) Jeu complet rapatrié, analysé et rejoué. Reste : la lecture du journal
   corrigée (état tronqué) et la validation croisée des trois lignes non codées.
2. Séance complète réorganisée (captures groupées, rapatriement différé) : densité (A-b1),
   photométrie HDR actif / inactif, temps (résonance, phase caméra / écran), répétitions de la
   campagne dédiée.
3. Conditions à ajouter d'après ces mesures (hypothèses à tester) : binaire 2 px avec des
   rendements intermédiaires (≈ 0,55 à 0,6), binaire 2 px en 4080 × 3060, PAM4 à 3 px, plus
   d'états par seconde.
4. Profil rapide du produit : binaire dense + LDPC (`vq-softfec`, commit `82f24e5`), étalonnage aveugle
   des LLR, entrelacement dans l'image, CRC par bloc.

## 9. Salve de midi (ajout du 2026-12-03, 14 h 30 ; corrigé après deux relectures adverses)

Pièces : `data/lab_seance1_20261203/midi/` (calcul des paliers : `midi/paliers_calcul.txt`). Même
matériel, mêmes réglages de séance (pose 8 ms, ISO 77, mise au point 3,083 dioptries, HDR actif),
mêmes campagnes, PC chargé par d'autres calculs (charge non relevée dans les pièces). L'utilisateur
disposait de quelques minutes : cadrage refait (un peu plus serré), puis un essai court et cinq
rafales **capturées d'abord et rapatriées ensuite** (émission de 28 s par rafale, départs espacés
de 38 à 50 s, de 12 h 45 à 12 h 50). Statut : **PRÉLIMINAIRE**, une seule rafale exploitable
(`A-d1-r2`), une visite de 6 états par condition, aucune répétition. Rien de ce qui suit n'est un
transfert de fichier, un débit soutenu ni un décodage sur le téléphone.

### 9.1 Ce qui a été pris

| Étape | Taille | Images | Verrouillées | Pixel capteur par pixel d'écran | Verdict |
|---|---|---|---|---|---|
| `A-d1-r2` (modulations, ordre direct) | 3840 × 2160 | 386, 0 perdue | 386 | 0,984 (0,961 à 1,001) | exploitable (ALERTE : 339 images identifiées sur 386 ; 100 états prolongés sur 400) |
| `A-d2` (ordre inverse) | 3840 × 2160 | 386, 0 perdue | 379 | 0,818 (**0,727 à 0,988**) | cadrage instable (0,93, glissement jusqu'à 0,73, palier ≈ 0,81 sur les images 197 à 333) : non cumulée, non rejouée |
| `A-d1-r3` | 3840 × 2160 | 386, 0 perdue | **161** | 0,910 (0,31 à 1,07) | ÉCHEC (géométrie instable ; téléphone probablement déplacé) |
| `A-d8` (ajout de séance) | 4080 × 3060 | 386 écrites, **138 perdues** | 156 | 0,988 (0,26 à 1,04) | ÉCHEC |
| `A-d8-pool` (second essai, réserve de 1 800 Mio) | 4080 × 3060 | 321 écrites, 408 perdues (13 i/s) | non rapatriée | - | ÉCHEC |
| `t4080_a` (essai court, sans mire) | 4080 × 3060 | 90, 0 perdue, file d'écriture vide | - | - | la taille est offerte et tient 3 s |

- Rapatriement différé : 21,7 / 10,9 / 20,7 / 13,0 Mio/s selon la rafale (SHA-256 identiques),
  puis suppression contrôlée sur le téléphone. Les quatre bruts sont copiés sur la machine de
  calcul (`offload_manuel.json`) ; ceux de `A-d2`, `A-d1-r3` et `A-d8` n'existent plus que là.
- **Écriture du téléphone** (`stats.json`, appels d'écriture) : 1 363 Mio/s (`t4080_a`), 1 225 à
  1 343 sur les trois rafales 4K suivantes, puis 401 Mio/s sur `A-d8` (138 images perdues) après
  ≈ 10,7 Go écrits en 3 min 35 s, et 166 Mio/s sur `A-d8-pool` (≈ 15,5 Go cumulés) ; batterie
  35,3 puis 37 °C, état thermique NONE. Hypothèses non vérifiées : cache rapide de la mémoire
  flash épuisé, mode de réserve, taille 4080 × 3060. Précaution : pause au-delà de ≈ 10 Go.
- **Stabilité** : `A-d1-r2` est stable (déplacement maximal d'homographie entre images
  consécutives des conditions `bin-c2`, `bin-c2-rs`, `bin-c3-rs` : médiane 2,3 px capteur sur 23
  paires, 3,3 px le matin sur 27) ; les rafales suivantes ne le sont pas et le cadrage de
  `A-d1-r2` n'a pas été retrouvé (`A-d2` commence à 0,93).
- L'analyse du labo accepte la taille 4080 × 3060.

### 9.2 Rafale `A-d1-r2` : chaîne instrumentée, RS(255,191) dur (mesure)

| Condition | Erreur symbole (matin → midi) | Information (Kio/s) | Utile RS dur [IC par états] | Blocs uniques vérifiés |
|---|---|---|---|---|
| binaire 3 px (`bin-c3-rs`) | 2,8 % → 0,3 % | 751,9 → 844,2 | 359,8 → **616,2** [365,2 ; 634,1] | 1 392 / 1 434 |
| binaire 4 px (`bin-c4-rs`) | 0,4 % → 0,0 % | 471,1 → 470,4 | 342,7 → 343,6 [203,1 ; 354,5] | 784 / 810 |
| binaire 8 px (`bin-c8-rs`) | 0 % | 118,5 → 120,2 | 82,3 → 83,2 | 186 / 198 |
| binaire 2 px (`bin-c2-rs`) | 8,5 % → 6,1 % | 1 246,8 → 1 454,5 | 0 → 23,2 [0,6 ; 582,0] | 53 / 3 240 |
| P0 Haar 2 px (`p0-c2-rs`) | 21,4 % → 19,6 % | 697,9 → 703,1 | 292,8 → 284,9 [57,9 ; 855,1] | 637 / 3 240 |
| P1 Haar D2 1 px (`p1d2-c1-rs`) | 42,4 % → 41,5 % | 616,9 → 669,2 | 242,4 → 281,8 [19,0 ; 2 542,8] | 643 / 12 966 |

Ont changé depuis le matin (`check.txt`, `conditions.csv`) : le cadrage (0,922 → 0,984 pixel
capteur par pixel d'écran, +6,7 % en linéaire, +13,9 % en surface), mais aussi l'heure
(9 h 16 → 12 h 46), le noir de la rampe (7,6 → 9,0), la phase caméra / écran (états captés
proprement, par exemple `pam8-c4` 0,83 → 0) et la fraction de rangées propres (`bin-c2-rs`
0,916 → 0,969). **Le binaire 3 px passe 500 Kio/s en estimation ponctuelle en RS dur** ; sa
borne basse (365,2, 6 états) ne l'établit pas, et son intervalle recouvre celui du matin
([147,0 ; 537,1]).

### 9.3 Rafale `A-d1-r2` : rejeu des codes du labo (oracle gaussien, meilleure observation)

`vqlab codes` sur la machine de calcul (binaire construit sur les mêmes sources Rust ; 1 829 s
d'évaluation, `summary_codes.txt`). Code choisi et évalué sur les mêmes états (optimiste),
validation croisée non faite. Débits = blocs corrects × k/8 / T (CRC non déduit, contrairement au
RS dur du 9.2).

| Condition | Code (source) | Utile [IC par états] | Blocs perdus |
|---|---|---|---|
| binaire 3 px (`bin-c3-rs`) | LDPC(2016, 1680), 5/6 (`best.csv`) | 721,9 [440,1 ; 721,9] | 0 |
| PAM4 4 px (`pam4-c4-rs`) | LDPC(2016, 1512), 3/4 (`best.csv`) | 725,6 [442,4 ; 725,6] | 0 |
| PAM8 4 px (`pam8-c4`, non codée) | LDPC(16128, 10752), 2/3 (`best.csv`) | 913,1 [523,2 ; 971,4] | 20 / 306 |
| PAM8 4 px | LDPC(16128, 8064), 1/2 (`codes.csv`) | 732,7 [446,7 ; 732,7] | 0 / 306 |
| binaire 2 px (`bin-c2-rs`) | LDPC(16128, 8064), 1/2 (`codes.csv`) | 803,2 [420,7 ; 934,9] | 68 / 408 |
| binaire 2 px (`bin-c2`) | LDPC(16128, 8064), 1/2 (`codes.csv`) | 651,3 [293,1 ; 882,4] | 136 / 408 |

Pour le binaire 2 px, `best.csv` retient des codes courts qui perdent un tiers des blocs :
LDPC(2016, 1344) 841,4 [373,4 ; 1 156,1], 35 % perdus (`bin-c2-rs`) ; LDPC(2016, 1008) 657,6,
33 % perdus (`bin-c2`). Avec cette méthode, le binaire 2 px perd 17 à 33 % de ses blocs au
rendement 1/2 malgré une information plus élevée que le matin : le lot L1 a montré que le modèle
gaussien des LLR et le choix d'une seule image par état en sont la cause (`research/reports/FF1_L1_rejeu.md` §13).

### 9.4 Rafale `A-d1-r2` : rejeu du récepteur produit, étalonnage aveugle, capture neuve

`ff1-labreplay` avec la méthode recommandée par le lot L1 **avant** ce rejeu (consignée à 13 h 50
dans le rapport de suite du lot, commitée à 14 h 04 dans `82d386c` ; rejeu de 14 h 05 à 14 h 09) :
front de `vq-fast`, étalonnage sur les seuls pilotes par histogramme de 64 cases en zones 2 × 2
(`a-hist64x2-w8`), moyenne des observations d'un état, décodeur entier par lots de 16. Binaire
construit à 13 h 51 sur l'arbre de travail : `crates/fast` identique au commit ; `vq-lab-core`
(vérité terrain et front de référence du labo) avec des modifications non commitées. La méthode
a été choisie sur la rafale du matin : `A-d1-r2` est pour elle une capture **neuve** des mêmes
mires (mêmes bits affichés). Aucun bit de données n'entre dans l'étalonnage ;
le succès d'un bloc est jugé contre les bits affichés (mode coset : aucun code du produit n'a été
affiché). Débits en Kio/s = blocs corrects × k/8 / T (métrique utile du labo : **CRC, en-tête FF1
et réserve ε du code fontaine NON déduits**) ; T = durée d'affichage corrigée par le journal de
l'émetteur (moyenne des tours de la condition, pas la visite filmée : écart ≤ 1 %, par
inférence ; FF1 §6 donne au contraire la durée nominale en principal) ; entre crochets, borne
basse par états (6 états).

| Code | `bin-c2` | `bin-c2-rs` | `bin-c3-rs` |
|---|---|---|---|
| LDPC(18720, 6240), 1/3 (réglage S) | 348 / 348 ; 644,8 [393,1] | 348 / 348 ; 636,2 [387,9] | 156 / 156 ; 288,1 [175,6] |
| LDPC(16128, 8064), 1/2 | 408 / 408 ; 976,9 [595,6] | 408 / 408 ; 963,9 [587,7] | 180 / 180 ; 429,6 [261,9] |
| LDPC(16576, 8288), 1/2 (réglage R) | 396 / 396 ; 974,5 [594,1] | 396 / 396 ; 961,5 [586,2] | 174 / 174 ; 426,8 [260,2] |
| LDPC(18088, 10336), 4/7 | **360 / 360 ; 1 104,9 [673,6]** | **360 / 360 ; 1 090,1 [664,6]** | 162 / 162 ; 495,5 [302,1] |
| LDPC(16128, 10752), 2/3 | 148 / 408 ; 472,5 [144,8] | 369 / 408 ; 1 162,4 [648,2] | 180 / 180 ; 572,7 [349,2] |

Dans la métrique « Débits visés » de l'ADR 0012 (symboles de données de 256 o : 173, 263 et 299
par état ; ε = 10 %, défaut provisoire ; × 0,998 ; même T ; CALCUL), `bin-c2` / `bin-c2-rs` :
réglage S 572,7 [349,1] / 565,0 [344,5] ; réglage R 870,6 [530,8] / 859,0 [523,7] ; 4/7
989,8 [603,4] / 976,6 [595,4].

Le front produit reste identique bit à bit à celui du labo sur cette rafale (27 805 167 cellules).
Décodeur flottant exécuté seulement sur LDPC(16128, 5376) et LDPC(16128, 8064) : mêmes blocs que
l'entier ; non comparé pour 18720, 16576, 18088 et le 2/3. Aucun mot faux à syndrome nul pour la
variante gelée. Avec la durée nominale (0,400 s par visite), les débits sont 2,8 à 4,2 % plus
hauts (1 135,5 au 4/7). Variantes témoins (FF1 §10 ; moyenne, entier) : au 4/7, tous les
histogrammes décodent 354 à 360 / 360 (`a-hist64-w8` et `a-hist64x4-w8` : 360 / 360 sur les
deux), les LLR gaussiens non (`o-gauss` 166 et 287) ; au 2/3, la variante gelée est battue comme le
matin (`a-hist64x4-w8` 338 et 408 / 408, `a-hist64x3-w8` 362 et 408, contre 148 et 369).

### 9.5 Lecture de la salve de midi

1. **1 024 Kio/s : non établi.** *Ponctuel* : dépassé dans la métrique du labo seulement. Au 4/7,
   les deux conditions jumelles `bin-c2` et `bin-c2-rs` (une visite de 6 états chacune, ≈ 0,41 s)
   décodent 360 / 360 blocs : 1 104,9 et 1 090,1 Kio/s, en rejeu aveugle sur une capture neuve
   pour la méthode. Dans la métrique de l'ADR (ε = 10 %) : 989,8 et 976,6, sous 1 024 ; il y
   faudrait ε ≤ 6,3 % et 4,9 % (CALCUL). *Borne basse* : 673,6 et 664,6 sur les 6 états neufs de
   chaque condition ; 836,9 et 829,9 en cumulant chaque condition avec la rafale du matin (12
   états, dont les 6 qui ont servi à choisir la méthode). Il faudrait ≥ 49 états sans échec dans
   la métrique du labo ; dans celle de l'ADR à ε = 10 %, même le ponctuel est sous 1 024 (le lot L9
   exige ≥ 78 états et un transfert soutenu).
2. **500 Kio/s.** *Ponctuel* : dépassé sur les 6 états neufs de chaque jumelle, dans les deux
   métriques, par les réglages S et R et par le 4/7 (S : 644,8 / 636,2 labo, 572,7 / 565,0 ADR).
   *Borne basse* : **non établi par le réglage S** (critère du lot L2, `bin-c2`) : 393,1 (labo)
   et 349,1 (ADR) sur les 6 états neufs ; 488,4 et 433,8 en cumulant avec le matin (12 états, dont
   6 non neufs) ; il faudrait ≥ 27 états sans échec en métrique ADR (29 selon l'ADR). Le réglage S
   décode pourtant tout (348 / 348 dans les deux rafales et sur les deux jumelles). Les réglages
   R (1/2 aligné) et 4/7, prévus d'avance par le lot L1, ont une borne basse au-dessus de 500 sur
   les 6 états neufs de chaque jumelle : R 594,1 / 586,2 (labo), 530,8 / 523,7 (ADR) ; 4/7
   673,6 / 664,6 (labo), 603,4 / 595,4 (ADR). Portée : une rafale, un cadrage non retrouvé ensuite,
   une visite de 0,4 s par condition, non répété. En RS dur, le binaire 3 px : 616,2 en ponctuel,
   borne 365,2 : non établi.
3. **Cadrage : hypothèse appuyée, non démontrée.** Avec un cadrage plus serré, le binaire 3 px
   passe de 359,8 à 616,2 Kio/s en RS dur (intervalles par états recouvrants) et l'information de
   `bin-c2` de 1 271,7 à 1 355,8 Kio/s (+6,6 %) ; celle de `bin-c2-rs` (+16,7 %) profite aussi de
   rangées propres plus nombreuses. Une rafale de chaque côté ; heure, noir et phase caméra / écran
   ont aussi changé (9.2). À l'inverse, dans `A-d2` (segment de `bin-c2` à ≈ 0,81, non rejoué),
   `bin-c2` n'a que 902,8 Kio/s d'information : à ce cadrage, 1 024 est hors d'atteinte.
4. **Multiniveau** (méthode du labo, oracle gaussien, code choisi sur les mêmes états :
   optimiste) : PAM8 4 px 913,1 [523,2] au 2/3 avec 20 blocs perdus sur 306, 732,7 [446,7] au 1/2
   sans perte ; PAM4 4 px 725,6 [442,4] sans perte. Non rejoué avec la méthode produit : pas de
   comparaison directe avec le binaire 2 px.
5. **Réserves** : une rafale, 6 états par condition et par visite, fenêtres de 0,4 s ; rejeu
   hors ligne sur PC, pas un transfert, rien décodé sur le téléphone ; codes du produit jamais
   affichés (coset) et `BlockCodec` (CRC, en-tête, graines) non exécuté ; codes S, R et 4/7
   construits par `LdpcCode::standard`, hors `STANDARD_CODES` de `vq-softfec` (4/7 « réservé,
   exploratoire » dans l'ADR) ; 25 % d'états prolongés à l'émission ; HDR actif ; PC chargé. Le
   bord entre 4/7 et 2/3 ne vaut que pour la variante gelée (148 et 369 / 408 au 2/3) : les zones
   3 × 3 et 4 × 4 décodent `bin-c2-rs` à 408 / 408 au 2/3, choix a posteriori à valider sur données
   neuves. La capture en 4080 × 3060 n'a rien donné d'exploitable.

## Note du 2026-12-07 : pièces archivées et tiret cadratin

Le 2026-12-07, par délégation du propriétaire, le caractère U+2014 (tiret cadratin) a été remplacé par
un trait d'union dans 21 fichiers texte de `data/lab_seance1_20261203/` (`check.txt`, `summary.txt`,
`summary_codes.txt`, `tx_bilan.json`, auto-tests `selftest_*.json`) : tiret entouré d'espaces remplacé par un trait d'union entouré d'espaces, tiret isolé par un trait
d'union, aucun autre changement.
Ces pièces ne sont donc plus identiques octet pour octet aux sorties des outils de la séance : elles
n'en diffèrent que par ce caractère. Les fichiers d'origine restent dans le dossier de séance (hors
dépôt) et dans l'historique du dépôt (commit `c694979` et antérieurs). Les bruts ne sont pas concernés.
