# Séance H du 2026-12-10 : rapport (volet A temps réel mono contre multicapteur, volet B double distance)

Séance physique H, 2026-12-10 de 12 h 19 à 13 h 26, propriétaire présent, Galaxy S24+ (S24PLUS-A) TENU À
LA MAIN, écran 3200 × 2000 à 120 Hz (HDR coupé). Volet A : décodage en temps réel SUR LE TÉLÉPHONE ; volet B :
prises décodées hors ligne sur l'ordinateur. Rapport écrit le jour même sur les sorties de l'analyse figée,
puis complété par le bilan des variantes de diagnostic du volet B (machine de calcul, 14 h 28 à 16 h 45).

Ce qui fait foi : `research/reports/data/h_seance/registre_H.json` (FIGÉ, SHA-256
`4e45f6cacd43b63063a2c8676d8867188dbcaeb27108d4a3927131395f3dfcfb`, commit `939b767`, publié avant tout
essai compté), le pré-gel `pregel_H.json` (`a146373b…35fa`), le projet, les plans `plan_H*.tsv` et
`H_seance_mode_emploi.md`. Pièces : `research/reports/data/h_seance/seance_20261210/` (noté `pièces/` ;
extraits normalisés, voir son `LISEZMOI.md`). Le dossier de séance (bruts, hors dépôt) est noté `<séance>`.

Étiquettes : **MESURE** = essai ou décodage d'une prise réelle ; **CALCUL** = calculé sur ces mesures ;
**DIAGNOSTIC** = rejeu référencé `ff1-run`, chaînes de la machine de calcul (pas le produit) ;
**HYPOTHÈSE** = explication non vérifiée ; **NOT RUN** = non fait.

## 1. Lecture rapide

- **Volet A, verdict du registre** (MESURE, `analyse_A complete`) : « Aucune différence établie entre le
  principal 3840 × 2160 seul et le même flux avec l'ultra grand-angle ». Médianes de Q : 15,61 s (M) contre
  16,54 s (R), réduction 5,6 % pour un seuil de 15 %, séparation non complète, 4 essais contre 4, borne de
  hasard 0,029. Ce n'est pas la preuve d'une absence d'effet, ni « aucun avantage multicapteur » en général.
- **Fait notable** (MESURE) : les 8 essais comptés reconstruisent `gA_12m.bin` (12 582 912 octets) SUR LE
  TÉLÉPHONE, pendant la capture, SHA-256 relu identique à l'attendu. Débit utile de fichier = taille ÷ Q :
  534 à 797 Kio/s selon l'essai (CALCUL, § 5.1, définition et exclusions comprises).
- **Volet B, QB1** (MESURE, décodeur du produit de H) : « La double distance échoue encore : GC-E5 à M = 20
  n'est pas reconstruit par le décodeur du produit (2 prises sur 2) » ; cause physique non établie.
  GC-E5p (de près) : PASS sur 2 prises sur 2.
- **Admission type par type** : aucun type admis sur aucune des 4 prises.
- **Volet B, variantes** (DIAGNOSTIC, pas le produit) : QB2 « répliqué sur 2 prises » (forme (ii) gardée) ;
  QB2b « répliqué sur 2 prises », réplications recevables (seuil 0,70) ; QB4 « non répété » ; QB3 sans
  objet. QB2 et QB2b sont jugées séparément, sans classement (registre).
- **Omis par les règles de temps écrites** : bloc secondaire du volet A et émission M = 32 (NOT RUN).

## 2. Ce qui a été figé, et quand

| Heure | Fait (commits privés ; « public » = instantané publié) |
|---|---|
| avant 11 h 46 | pré-gel révisé `a146373b…35fa` (commit `550aafd`, public `ce04cd6`), remplaçant le premier pré-gel `28c183a5…46f5c` (public `17abc55`), rien n'ayant été filmé |
| 12 h 19 min 35 s | accueil du propriétaire, téléphone branché, avertissement de scintillement écrit, « go » écrit |
| 12 h 19 à 12 h 25 | émission de mise en route et 5 essais de mise en route (ne comptent pas, § 4) |
| 12 h 25 min 43 s | choix mécaniques écrits au projet selon leur règle : bloc principal, D = 40 s (`5929c94`) |
| 12 h 25 min 52 s | premier gel `28763dad…071f` (`20127b8`), JAMAIS publié, refusé par `--verifier` (écart 2, § 3) |
| 12 h 32 min 21 s | correctif de la seule vérification (`00cb09f`, 6 lignes de `geler_registre_H.py`) |
| 12 h 34 min 50 s | gel retenu `4e45f6ca…dfcfb` (`939b767`), `--verifier` : tout concorde |
| 12 h 40 min 12 s | registre figé PUBLIÉ (public `86cb4e7`) |
| 12 h 43 min 43 s | « go » pour l'émission du volet A ; premier essai compté lancé à 12 h 44 min 27 s |

Premier gel contre gel retenu (CALCUL, `pièces/gel/premier_gel_ecarts.txt`, champ à champ contre `git show
20127b8:…/registre_H.json`) : 6 champs techniques diffèrent (commit et date de révision des binaires, date du
gel, `commit_base`, empreinte des sources, SHA-256 de `geler_registre_H.py`) ; tout le reste est identique.
Après la séance, `--verifier --seance <séance>` dans un clone propre à `8936574` : « tout concorde ; code 0 » ;
dans l'arbre de travail, 3 écarts dus à la migration des crates (chemins suivis) : vérifier à `939b767`.

## 3. Écarts au plan (tous consignés au journal, `pièces/journal_seance.txt`, sauf mention)

1. Pré-gel refait AVANT la mise en route, à la demande du propriétaire (pauses admises, « go » par
   émission, annonces courtes) ; aucun essai n'avait été fait.
2. Écart d'outil : le premier gel a été refusé par `--verifier` (« pre_gel : absent du recalcul ») : la
   vérification ne recalculait pas la référence au pré-gel inscrite au gel. Seule la vérification a été
   corrigée, puis gel refait avant tout essai compté ; les 6 champs du § 2 seulement diffèrent.
3. Le gel a duré 15 min (12 h 25 à 12 h 40). Le journal note « propriétaire en pause de gel », mais aucune
   pause n'a été déclarée au sens des règles (début et fin horodatés) : ces 15 min comptent en présence effective.
4. Bloc secondaire du volet A OMIS : 31,8 min de présence effective au départ possible du bloc (journal ;
   32,0 min entre les horodatages 12:19:35 et 12:51:32, CALCUL) > 30 min (règle écrite, non liée aux résultats).
5. Émission M = 32 OMISE : 66 min de présence effective > 45 min (règle écrite). Les 18 min entre la fin du
   bloc principal (12 h 51) et le « go » du volet B (13 h 09) ne sont pas une pause déclarée ; journal muet.
6. HB-E5-1 filmée au bord de la fenêtre de cadrage : 4 essais (0,977 ; 0,377 ; 0,494 ; 0,464 éq. 4K pour une
   fenêtre de 0,465 à 0,485), puis prise comme prévu après le quatrième. Échelle médiane de la prise : 0,474.
7. Consignes vocales de cadrage plus longues que demandé (annonces courtes) : constat du conducteur, hors journal.
8. L'APK de la séance (`1759250e…89ce`) a décodé avec émission pour la première fois à la mise en route
   (avant : ouverture des deux capteurs vérifiée sans émission).
9. Simulation rejouée après le gel : 63 réussis, 5 échecs, qui lisent le projet réel en supposant `duree_mesure_A`
   et `bloc_A` ouverts ; avec le projet de `550aafd` (clone hors dépôt) : 68 réussis, 0 échec (CALCUL).
10. Lot du volet B (`pièces/volet_B_diagnostic/BILAN_volet_B.md`) : la copie de `r_prise.sh` de la machine de
   calcul (`d207aa6a…`, une valeur par défaut de `TRAVAIL` en plus) n'était pas la version figée : la version
   du registre (`60b136b5…`, empreinte contrôlée avant lancement) a été recopiée et c'est elle qui a tourné.
   Les `tx_log.jsonl` absents de la machine y ont été copiés après coup, empreintes vérifiées des deux côtés.

## 4. Mise en route (NE COMPTE PAS ; MESURE, `pièces/mise_en_route/`)

Capture seule de la combinaison 3840 × 2160 + 1920 × 1080 tenue (28,9 i/s par flux) ; R en 19,50 s, M en
20,88 s ; S et P censurés à 40 s. Règle écrite (combinaison tenue, R en moins de 30 s) : bloc principal, D = 40 s.

## 5. Volet A (MESURE ; `pièces/volet_A/analyse_H_A.txt`, sortie de l'analyse figée, une famille, un bloc)

### 5.1 Essais comptés (ordre R M M R R M M R, tous « reussi »)

Q = de l'origine (session de mesure neuve créée après 2 s de bandeau sur le principal) au fichier au
SHA-256 attendu ; c'est le critère. Q_total = Q + origine_s, depuis le début de l'essai dans l'application
(découverte, ouverture de la caméra, attente de visée et bascule comprises ; démarrage de l'activité Android
non compris : 443 à 523 ms, `am start`). Débit = 12 582 912 octets ÷ Q (Kio = 1 024 octets, CALCUL) ; il
exclut l'ouverture de la caméra, l'attente de visée et la bascule ; sur Q_total il vaut 445 à 635 Kio/s.

| Essai | Q s | Q_total s | Débit Kio/s | caméra prête s | attente visée s | bascule s | CPU cœurs | états perdus |
|---|---|---|---|---|---|---|---|---|
| H-pri-1-R | 17,62 | 22,39 | 697 | 1,56 | 3,06 | 0,14 | 2,12 | 2 |
| H-pri-2-M | 15,41 | 20,04 | 797 | 2,22 | 2,20 | 0,21 | 2,76 | 165 (ultra grand-angle) |
| H-pri-3-M | 15,75 | 20,51 | 780 | 2,45 | 2,18 | 0,12 | 2,97 | 171 (ultra grand-angle) |
| H-pri-4-R | 15,47 | 19,38 | 794 | 1,54 | 2,22 | 0,16 | 2,06 | 0 |
| H-pri-5-R | 15,47 | 19,35 | 794 | 1,57 | 2,19 | 0,12 | 2,06 | 0 |
| H-pri-6-M | 15,46 | 20,70 | 795 | 1,94 | 3,18 | 0,12 | 3,22 | 161 (ultra grand-angle) |
| H-pri-7-M | 16,16 | 20,78 | 760 | 2,22 | 2,11 | 0,29 | 3,09 | 168 (ultra grand-angle) |
| H-pri-8-R | 23,02 | 27,63 | 534 | 1,55 | 2,80 | 0,27 | 2,41 | 42 |

« États perdus » = jamais vus, 0 abandonné. L'application écrit « temps réel NON TENU » dès qu'un état est
perdu (6 essais sur 8) ; le fichier est reconstruit pendant la capture dans les 8 cas.

### 5.2 Verdict (règle du registre, chronomètre Q)

M contre R : médianes 15,61 et 16,54 s, réduction 5,6 % < 15 % ; séparation non complète (16,16 > 15,47) :
**aucune différence établie**. Q_total (INFORMATION, jamais décisif) : 20,60 contre 20,88 s, réduction 1,3 %,
aucune différence établie. Borne de hasard de la famille 0,029 (une comparaison décisive). Composantes
(médianes, CALCUL) : caméra prête 2,22 s (M) contre 1,56 s (R), attente de visée 2,19 contre 2,51 s.
Puissance (CALCUL du registre, avant la séance) : à 4 contre 4, une réduction vraie de 15 % n'aurait été vue
qu'avec 5 à 14 % de chances ; seul un écart net (35 à 64 % selon la dispersion) l'était avec 80 % de chances.

### 5.3 Grandeurs secondaires (publiées, aucune ne conclut)

- Octets prouvés : 12 582 912 partout. Symboles distincts : 51 161 à 54 807 (octets uniques reçus : 13 097 216 à 14 030 592).
- Part propre de l'ultra grand-angle : 0, 0, 0 et 5 symboles exclusifs, pour 752 à 803 partagés ; il voit
  environ la moitié des états (161 à 171 jamais vus par lui, aucun par le principal).
- Saturation : ni refus de file, ni éviction, ni état abandonné, ni LDPC plafonné, ni gel, sauf H-pri-8-R
  (2 refus, 13 images évincées, attente de file p95 64,8 ms), le plus lent, seul aussi avec 2,0 s de visée
  perdue et 41 états jamais vus sans bandeau ; la cause n'est pas établie.
- Thermique 0 avant, pendant et après chaque essai (attente ≤ 1 s) ; 0 redémarrage, 0 repli, 13 essais sur 13.

## 6. Volet B (émission H-B20, M = 20 ; prises dans l'ordre HB-E5-1, HB-E5p-1, HB-E5p-2, HB-E5-2)

Prises retenues (CALCUL, `pièces/volet_B/echelles.txt`), échelle médiane éq. 4K : HB-E5-1 0,474, HB-E5-2 0,480 (fenêtre [0,44 ; 0,52] ; dans [0,47 ; 0,51] : « répétition
de la prise E5 de G » permise), HB-E5p-1 0,942, HB-E5p-2 0,947 ([0,88 ; 1,04]). 4 prises retenues, 1 742 images, 0 perdue.

### 6.1 QB1 (MESURE, `fast-decode` de H, Windows ; c8:0 perdus = blocs c8:0 non décodés ÷ affichés)

| Prise | verdict (égaliseur) | c8:0 perdus | sans égaliseur | binaire de G | fichier |
|---|---|---|---|---|---|
| HB-E5-1 (64 cm) | INCOMPLETE, 0 / 2 chunks | 535 / 1 089 (49,1 %) | INCOMPLETE (55,6 %) | INCOMPLETE (49,1 %) | non |
| HB-E5-2 (64 cm) | INCOMPLETE, 0 / 2 chunks | 447 / 1 086 (41,2 %) | INCOMPLETE (47,6 %) | INCOMPLETE (41,2 %) | non |
| HB-E5p-1 (32 cm) | PASS en 53,13 s | 212 / 1 086 (19,5 %) | PASS (21,8 %) | PASS (19,5 %) | 9,6 Kio/s |
| HB-E5p-2 (32 cm) | PASS en 45,20 s | 95 / 1 086 (8,7 %) | PASS (9,4 %) | PASS (8,7 %) | 11,3 Kio/s |

Temps : de la première image utile au fichier complet ; débit utile de fichier publié par l'outil. Le binaire
de G donne les mêmes statuts, blocs c8:0 et temps que celui de H. Critère QB1 : 2 prises sur 2 INCOMPLETE.

### 6.2 Admission type par type (`admission_par_type.py <d> --plateforme-verdict oui`, `pièces/volet_B/*/admission.*`)

Point 1 (chaîne attestée) tenu sur les 4 prises (codes de `ff1-run` : 6, 6, 0, 6, admis par la règle).
Types c2:3, c2:2, c4:3 : refusés par (a) (R/GMI 2,7 à 32), (b) et (c) (100 % perdus), partout. Type c8:0 :
(a) tenu partout (R/GMI 0,34 à 0,35) ; refusé par (b) et (c) sur HB-E5-1 (49,1 % ; borne 0,491), HB-E5-2
(41,2 % ; 0,415) et HB-E5p-1 (19,5 % ; 0,175) ; par (c) seule sur HB-E5p-2 (8,75 % ≤ 10 % ; borne 0,089 > 0,02,
80 perdus sur 1 071 blocs vus sur 4 marqueurs). **Aucun type admis.**

### 6.3 Variantes de diagnostic : QB2, QB2b, QB3, QB4 (DIAGNOSTIC ; `pièces/volet_B_diagnostic/`)

Commandes figées du registre (`c_prise.sh` `9a1dc6bd…`, `c_prise_purete.sh` `98dfee28…`, `r_prise.sh`
`60b136b5…`), une prise à la fois ; critères appliqués par `b_criteres.py` (`criteres/criteres.txt`). Blocs
c8:0 perdus ; rp = rangées propres ; c2:2, c2:3, c4:3 : 100 % perdus partout ; seuil 0,95 sauf « 0,70 ».

| Prise | « sans » | « forme (ii) gardée » | « ref » (pureté) | « 0,70 » | `ff1-run` à 0,70 |
|---|---|---|---|---|---|
| HB-E5-1 | INCOMPLETE, 535 / 1 089, rp 0,467 | PASS, 128 (11,8 %), rp 0,635 | INCOMPLETE, 535 | PASS, 0, rp 0,942 | code 0, 0 charge fausse |
| HB-E5-2 | INCOMPLETE, 447 / 1 086, rp 0,418 | PASS, 81 (7,5 %), rp 0,553 | INCOMPLETE, 447 | PASS, 0, rp 0,834 | code 0, 0 charge fausse |
| HB-E5p-1 | PASS, 212 / 1 086, rp 0,636 | PASS, 77, rp 0,724 | PASS, 212 | PASS, 0, rp 0,888 | code 0, 0 charge fausse |
| HB-E5p-2 | PASS, 95 / 1 086, rp 0,652 | PASS, 57, rp 0,699 | PASS, 95 | PASS, 0, rp 0,822 | code 0, 0 charge fausse |

« sans » redonne exactement le verdict du produit ; « ref » égale « sans ». CRC faux 0 ; SHA-256 attendu à
chaque PASS. `ff1-run` à 0,70 : 0 bloc en désaccord, 0 état incohérent, `fast-decode` identique sur 1 160,
1 160, 1 159, 1 159 états. États en baisse : aucun à 0,70 ; « gardée » : 0 à 2 états c8:0 (0 à 6 blocs).

- QB2 : « répliqué sur 2 prises ». QB2b : « répliqué sur 2 prises », recevable (charges_fausses 0,
  blocs_reel_desaccord 0, crc_faux 0 ; aucune prise sans objet, non recevable ni non jugeable). Jugées
  séparément, SANS classement (registre) : les nombres sont juxtaposés, aucun ne départage les variantes.
- QB4 : « non répété » : rp « sans » E5p − E5 = 0,170 (HB-E5p-1 − HB-E5-1) et 0,234 (HB-E5p-2 − HB-E5-2),
  seuil 0,20 atteint dans la seconde paire seulement. QB3 : sans objet (M = 32 omise, NOT RUN).

### 6.4 « RÉFÉRENCE PARTIELLEMENT INCOHÉRENTE » (DIAGNOSTIC ; `volet_B_diagnostic/point4/` et `compact/`)

`ff1-run` : 14 états incohérents sur 1 059 (HB-E5-1), 14 sur 1 098 (HB-E5-2), 1 sur 1 138 (HB-E5p-2), 0 sur
HB-E5p-1 ; mêmes listes par la chaîne de diagnostic à 0,95, aucun à 0,80 ni à 0,70. Les 29 états sont de types
illisibles (c4:3 17, c2:3 7, c2:2 5 ; aucun c8:0), vus par 1 ou 2 observations de 0,25 à 2,75 % de rangées
propres (1 400 à 15 400 cellules), sans pilote lu sauf un, sans bloc décodé, des images 91 à 1 730.
HYPOTHÈSE, non conclue : artefact de la règle du rejeu sur des observations minuscules de types illisibles,
plutôt que régénération fautive, journal tronqué ou émissions mêlées ; même profil dans GC-E5 de G (14 états).
Aucun effet sur QB1, sur l'admission (code 6 admis ; (b) et (c) lues dans `types.csv` du verdict ; GMI de
c8:0 intacte) ni sur QB2b (lue à 0,70, sans état incohérent).

## 7. Prédictions du registre

| Id | Énoncé (abrégé) | Mesuré | Jugement |
|---|---|---|---|
| P-A1 | R : médiane de Q dans [15 ; 32] s | 16,54 s | tenue |
| P-A2 | combinaison de M tenue à la mise en route et dans ≥ 3 essais sur 4 | tenue partout, 0 dégradé | tenue |
| P-A3 | « aucune différence établie » ; M / R dans [0,77 ; 1,25] | verdict tel quel ; 0,944 | tenue |
| P-A4 | CPU : M au moins 0,8 cœur de plus que R | médianes 3,03 contre 2,09 (+0,94) ; écarts extrêmes entre essais +0,35 à +1,16 | tenue sur les médianes (statistique non fixée au registre) |
| P-A5 | S : médiane dans [26 ; 40] s ; S / P dans [1,0 ; 2,0] | bloc secondaire omis | non jugeable |
| P-A6 | aucun redémarrage ; au plus un dégradé | 0 et 0 | tenue |
| P-A7 | thermique ≤ 2 au départ après ≤ 90 s | 0 partout, attente ≤ 1 s | tenue |
| P-B1 | GC-E5 M = 20 : INCOMPLETE partout ; c8:0 perdus > 30 % | 2 / 2 ; 49,1 % et 41,2 % | tenue |
| P-B2 | GC-E5 : « sans » INCOMPLETE, « gardée » PASS ; c8:0 « gardée » ≤ 25 % | 2 / 2 ; 11,8 % et 7,5 % | tenue |
| P-B2b | GC-E5 : « ref » INCOMPLETE, « 0,70 » PASS ; c8:0 à 0,70 ≤ 5 % ; 0 charge fausse, 0 CRC faux | 2 / 2 ; 0 % ; 0 ; 0 | tenue |
| P-B3 | GC-E5p : PASS ; c8:0 non admis par (c) ; rp « sans » dans [0,65 ; 0,85] | PASS 2 / 2 ; (c) refuse 2 / 2 (0,175 ; 0,089) ; rp 0,636 et 0,652 | démentie (0,636 hors de la plage) |
| P-B4 | GC-E5p, « gardée » : 0 bloc c8:0 perdu | 77 et 57 | démentie |
| P-B4b | GC-E5p, « 0,70 » : 0 bloc c8:0 perdu | 0 et 0 | tenue |
| P-B5, P-B6 | M = 32 | émission omise | non jugeable |
| P-B7 | QB4 : écart ≥ 0,20 dans chaque paire | 0,170 et 0,234 | démentie |
| P-B8 | rangées plus proches de c ± 1 que de c ≤ 0,1 % à chaque seuil | E5 : 0,066 à 1,488 % ; HB-E5p-2 à 0,70 : 0,158 % | démentie |

P-B8 (recompté sur `r_prise/decompte.csv`, seuils 0,95 / 0,80 / 0,70) : HB-E5-1 0,129 / 0,632 / 1,488 %,
HB-E5-2 0,066 / 0,391 / 0,896 %, HB-E5p-1 0,024 / 0,009 / 0,010 %, HB-E5p-2 0,016 / 0,009 / 0,158 % ; toutes
dans c2:2, c2:3, c4:3 ; c8:0 : 0. P-A4 : statistique non fixée au registre ; limite écrite, non tranchée.

## 8. Ce qui ne peut pas être conclu

- Aucune généralisation (téléphone, distance, écran, signal, fichier) ; aucun avantage « multicapteur » en
  général (trio, téléobjectif, sélection adaptative non essayés), ni portée, mouvement, endurance, énergie.
- Ni absence d'effet : un écart de moins de 35 % avait moins de 80 % de chances d'être vu (§ 5.2) ; ni la
  cause d'un écart entre essais, ni la part du second capteur au-delà des symboles exclusifs ; ni gain hors ligne.
- Ni la comparaison S contre P, ni M = 32 (non faites) ; ni la cause physique de l'échec à double distance
  (H1 à H4 non séparées) ; aucun effet sur le verdict de G.
- Variantes : une variante de diagnostic n'est pas le produit (aucune admission, réservée au propriétaire) ;
  aucun classement entre QB2 et QB2b ; une prise par condition et par séance ; coût du seuil 0,70 sur les
  types denses de près non mesurable dans H ; cause des états incohérents : hypothèse seulement (§ 6.4).

Suites : lot séparé pour que la simulation rejoue les contrôles d'avant la mise en route sur une copie du
projet aux décisions mécaniques ouvertes. Toute suite donnée aux variantes de diagnostic revient au propriétaire.
