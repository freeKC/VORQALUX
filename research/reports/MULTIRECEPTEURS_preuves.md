# Récepteurs multiples et modulation fractale : état des preuves et rejeux (questions Q1 et Q2)

Date : 2026-12-05. Piste B du lot « trois questions ». **Version corrigée après deux relectures
adverses** (constats et suites au §10). Pièces : `research/reports/data/multirecepteurs/`
(scripts, CSV, textes ; commandes au §9). Dossier de travail hors dépôt :
`D:/dev/VORQALUX/work/q123/multirx/`.

Étiquettes : **MESURE** (écran réel filmé par le téléphone réel), **REJEU** (recalcul hors ligne
sur une capture réelle ; « REJEU NON VALIDÉ » quand la capture est dégradée numériquement pour
émuler un capteur moins défini, MODULATIONS.md §5), **TEST**, **SIMULATION**, **CALCUL**,
**NOT RUN**. Aucune durée de calcul n'est publiée comme résultat.

Q1 : un même signal optique peut-il alimenter simultanément plusieurs récepteurs à des débits très
différents, chacun reconstruisant intégralement le même fichier ?
Q2 : la modulation fractale (Haar récursif) et spatio-temporelle apporte-t-elle un avantage mesurable
face aux meilleures modulations conventionnelles, à matériel identique ?

## Résumé

1. **Q1 : non démontré.** La propriété du code fontaine (tout récepteur qui reçoit assez de
   symboles reconstruit le fichier) est établie en SIMULATION, y compris pour un récepteur vierge
   arrivé en cours d'émission (T08 : 120 transferts sur 120 ; FF1 : 30 décalages sur 30). Sur
   matériel, seule la **reprise** d'un récepteur interrompu sur une émission qui a continué sans
   lui est mesurée (1 transfert P0). Des signaux à couches existent (P0 à voies B / H / V / D, Haar
   P1, témoins mixtes du labo) mais n'ont été filmés qu'à **une** définition. Deux récepteurs réels
   sur une même émission : **jamais tenté** (NOT RUN).
2. **Le profil rapide actuel (FF1, une couche, code 3) alimente entièrement un récepteur jusqu'à
   ÷1,35, partiellement à 2560 × 1440, plus du tout à 1920 × 1080** (REJEU NON VALIDÉ de F-r3, flou
   ajouté nul) : fichier reconstruit jusqu'à ÷1,35 (0,71 pixel capteur par pixel d'écran), 39 % des
   blocs et aucun chunk complet à ÷1,5, 0 bloc à ÷2. Un flou ajouté de 0,8 px suffit à ne plus
   rien décoder, même sans réduction : la position réelle de la falaise reste à mesurer. Le levier
   n'est pas seulement l'absence de couches : au rejeu en coset des codes FF1, à flou ajouté
   nul, les codes 0 à 2 (rendements 1/3 à 4/7) passent sans perte à ÷1,5 et le code 0 (1/3) sans
   perte à ÷2, là où le code 3 affiché perd 61 % puis 100 % des blocs ; à flou ajouté 0,8 px, tous
   les codes perdent tout dès ÷1,5 (§4.2). La falaise tient d'abord au rendement fixe ; sa position
   dépend du flou réel.
3. **Q2 : non démontré.** La règle du §6.1, appliquée telle qu'elle est écrite, rend « incomplet »
   (aucune capture directe hors ÷1). La lecture manuelle sur rejeux (pas un verdict) ne trouve
   aucun écart significatif (6 états par condition), et **l'ordre des émissions dépend du flou
   supposé** du rejeu : à σ 0,8, des émissions à couches (P1, P0) sont devant le meilleur binaire
   en valeur à ÷2 et ÷3 en codes souples (÷3 : 31,3 contre 10,9 Kio/s) ; à σ 0, un binaire simple
   est devant à chaque définition (÷3 : 311,8 contre 241,0). L'information (explication, pas
   critère) place le meilleur binaire devant toute émission à couches à chaque définition, aux deux
   flous.
4. **Théorie (CALCUL, modèle « même fichier » étalonné sur les étages mesurés, comptage corrigé)** :
   sous contrainte d'amplitude crête, les couches de Haar n'apportent **rien** (0,0 % sur une grille
   de 1 000 parts) sur le meilleur schéma conventionnel, aux rapports de définition 1,5 à 4, dans
   les deux étalonnages et **aussi** dans le régime idéalisé où le faible ne voit rien sous 8 px.
   Ce qui sert le faible dans ce modèle, c'est d'abord un codage adapté à chaque récepteur, puis
   des niveaux d'amplitude supplémentaires (superposition hiérarchique, conventionnelle), pas les
   ondelettes. La première version annonçait « jusqu'à +58 % » dans ce régime : c'était un artefact
   de comptage, retiré (§10).
5. **Pour trancher** : d'abord une séance de calage (F-r3 filmée directement à quatre définitions,
   ≈ 31 Gio, rapatriée par paires) ; pour Q1, deux réceptions de la même émission dont les
   définitions diffèrent d'au moins × 2, avec deux issues écrites d'avance (un appareil en
   séquence, ou deux récepteurs physiques simultanés : seule la seconde répond « oui » à Q1) ; pour
   Q2, la règle écrite exige des captures directes à quatre définitions et un nombre de rafales que
   6 états par condition ne permettent pas d'estimer (de 1 à « non borné » selon l'écart réel, §3.6) :
   il faut choisir avant la séance entre la règle actuelle (plusieurs séances) et une nouvelle
   règle enregistrée (§7).

## 1. État des preuves pour Q1

Trois niveaux sont à distinguer.

| Niveau | Affirmation | Preuve existante | Étiquette | Effectif | Ce qui manque |
|---|---|---|---|---|---|
| (i) code fontaine | Tout récepteur qui reçoit assez de symboles reconstruit le fichier, quels que soient son point d'arrivée et ses pertes | `T08_logical.md` : 20 décalages de départ × 3 conditions de pertes (10 %, 30 %, rafales) × (B, B+H+V+D), SHA-256 identique 20 / 20 dans les six cas | SIMULATION logique | 120 transferts | rien pour la propriété logique |
| (i) | Idem pour FF1 (quota ε, rattrapage) | `FF1_L4_transport.md` : 30 décalages d'une même rafale rejouée sur 30, arrivée en cours de passage, pertes 0 à 15 % | SIMULATION sur motif REJOUÉ, TEST | 30 décalages, une rafale | des pertes au-delà de ε : la durée croît (ρ = 0 par défaut), aucune mesure |
| (i) | Un récepteur interrompu reprend et finit sur une émission qui a continué sans lui | `M3_physique_essai2.md` : arrêt forcé à 43,8 %, relance, « Repris du disque : 1,75 Mio », SHA-256 identique | MESURE | 1 transfert P0, 1 récepteur | l'arrivée tardive d'un récepteur **vierge** n'est établie qu'en SIMULATION (lignes précédentes) |
| (ii) couches | Un signal à couches où un récepteur peu défini ne lit que les couches grossières | P0 : voies B / H / V / D (B = moyenne de macro-cellule, H / V / D = détails de Haar) ; `t05_optical.rs` et `M2_synthetic.md` : B seule reconstruit le fichier quand les détails sont illisibles (960 × 540, σ = 1,5 : 4 paquets de détail valides sur toute la session) | SIMULATION | 6 cas | aucune mesure physique d'un récepteur qui ne lit que B |
| (ii) | Idem, mesure par voie sur matériel | essai M3 n° 2 : échec par capture B 1,2 % contre H / V / D 3,5 à 6,8 % (§5) | MESURE, 1 récepteur, 1 résolution ; **échelle et cadence confondues** (B à 10 états/s, détails à 20) | 2 traces, ≈ 370 s | un second récepteur ; une comparaison à cadence égale ; la voie B seule n'a jamais été la seule lue |
| (ii) | Haar P1 du labo : étages lus séparément | A-d1 à ÷1 : B à 8 px 10,6 dB, E1 à 4 px −0,6 dB, E2 à 2 px −19,7 dB (`p1d2-c2-rs`) | MESURE, 1 résolution, 6 états | 1 rafale | toute autre résolution filmée (A-d3, A-d5, A-d6 : NOT RUN) |
| (ii) | Haar et témoins `binary_mix` à quatre résolutions | §3 : rejeu ÷1,5, ÷2, ÷3 de A-d1, à deux flous ajoutés (0,8 et 0 px) | REJEU NON VALIDÉ | 6 états par condition | validation du rejeu sur matériel (§5 de MODULATIONS.md) ; captures directes |
| (ii) | Le profil rapide FF1 (une seule couche) ne sert plus un récepteur sous une certaine définition | §4 (falaise ; pertes par code) | REJEU NON VALIDÉ | 600 et 300 images de F-r3 | capture directe à 2560 × 1440 et 1920 × 1080 |
| (iii) démonstration | Deux récepteurs réels différents, même émission, même fichier reconstruit, débits différents | aucune | **NOT RUN** | 0 | tout : un seul téléphone a jamais filmé, jamais deux captures de la même émission à deux définitions, aucun signal à couches dans le produit (FF1 a une seule couche) |

Lecture : (i) est établi en simulation ; sur matériel, seule la reprise d'un récepteur interrompu
l'est. (ii) existe sous trois formes (P0 à voies, P1 du labo, témoins mixtes) mais n'a été filmé
qu'à une seule définition. (iii) n'a jamais été tenté. **Q1 : non démontré.**

## 2. État des preuves pour Q2

| Affirmation | Preuve existante | Étiquette | Effectif | Ce qui manque |
|---|---|---|---|---|
| Pour UN récepteur, Haar fait mieux que le binaire dense ou le PAM | A-d1 (`LAB_seance1_premier_contact.md` §4–5) : en valeur, le binaire au meilleur pas (3 px en RS dur, 2 px en codes souples) devance toutes les variantes P1 et tous les témoins ; information mesurée : binaire 2 px 1 246,8 Kio/s, PAM8 4 px 870,7, P1 « forts » 870,5, P0 697,9 | MESURE (RS dur), REJEU (codes souples) | 1 rafale, 6 états | rien n'appuie l'affirmation ; l'avance du binaire n'est significative (amendement 3) qu'en RS dur contre `mix248-equi-rs` et en codes souples contre `p1d2-c2-rs` et les quatre témoins, pas contre P1 à 1 px ni P0 |
| Idem | `MODULATIONS.md` (en-tête, renvoi au §8.6) : « elles perdent en information pour quatre récepteurs sur six, gagnent pour un et font jeu égal pour le dernier » | SIMULATION | - | - |
| Haar sert mieux plusieurs résolutions qu'un multiplexage de cellules (§6.1) | `MODULATIONS.md` §8.8 : 8 verdicts « non tranché » (4 paires × RS dur et codes souples) | SIMULATION | 19 à 38 états | captures directes à chaque résolution |
| Idem, sur matériel | §6.1 appliqué tel qu'il est écrit à A-d1 : « incomplet » (aucune capture directe à ÷1,5, ÷2, ÷3) ; lecture manuelle sur rejeux : §3.6 | MESURE à ÷1, REJEU NON VALIDÉ ailleurs | 6 états | des captures directes ; effectifs : 8 / 33 / 32 / 22 rafales de ÷1 à ÷3 selon l'amendement 5 (CALCUL sur fractions **SIMULÉES**, marge de 20 % comprise) ; les fractions observées ici ne bornent pas l'effectif (§3.6) |
| Avantage « spatio-temporel » (couches à cadences différentes) | P0 émet B à 10 états/s et H / V / D à 20 états/s ; aucune comparaison avec une émission à cadence unique de même débit brut ; `M3_prediction_physique.md` : la cadence lente divise le débit par 2 sans gain de couverture | SIMULATION | - | **NOT RUN** sur matériel |
| Tous les records de débit | `FF1_seanceB.md` : 978 à 1 990 Kio/s utiles, binaire dense 2 px + LDPC + RaptorQ, sans ondelettes | MESURE (décodage hors ligne) | 4 rafales | - |

**Q2 : non démontré.** Aucune mesure n'appuie un avantage de Haar ; les comparaisons à un récepteur
le placent derrière le binaire dense, sans que l'écart soit toujours significatif.

## 3. Rejeu multirésolution de la rafale réelle A-d1

### 3.1 Ce qui avait déjà été fait

Le plan de la séance 1 prévoyait `--multires 1.5,2` pour A-d1 (`run.json`), mais l'étape a été
analysée à la main (`analyze: false`) : **aucun rejeu multirésolution d'une capture réelle n'existait**
(seuls des rejeux de simulations, `MODULATIONS.md` §8.3–8.4). Les codes souples de A-d1 à ÷1 existent
(`A-d1/codes`, validation croisée dans `corrections/cv_codes.txt`).

### 3.2 Réglages

Binaire `vqlab` **figé de la séance** (commit `1f871d2`, `seance1-20261203/bin/vqlab.exe`), campagne
figée `modulations_ecranA.json`, mêmes options que l'analyse d'origine (recalage `pilots`,
égalisation locale, pureté 0,95, fenêtre 0, journal de l'émetteur), courbe de tons estimée sur les
rampes (`--tone ramp`), facteurs 1, 1,5, 2, 3, bruit 1 code. **Deux flous ajoutés** aux facteurs
1,5 à 3 : σ = 0,8 px de sortie (réglage par défaut du §5, ajusté en simulation : premier passage) et
σ = 0 (intégration surfacique seule : ajouté après relecture). Le point ÷1 n'est **jamais** flouté
(jeu d'origine). Ce flou ajouté s'applique **par-dessus** le flou réel de l'optique, déjà présent
dans la capture : σ 0,8 est donc pessimiste pour les cellules fines ; au §4, ce même flou suffit à
lui seul à effacer, sans réduction, un signal de cellules de 2 px qui passe intégralement sans lui.
Les deux réglages encadrent un capteur moins défini dont le flou réel est inconnu ; aucun n'est
validé. 960 × 540 (÷4) n'est pas offert par le téléphone (`probe.json`) : hors de R.
Contrôles : le point ÷1 redonne `conditions.csv` de la séance **à l'identique** (0 écart sur 1 943
cellules) ; les jeux réduits écrits pour les codes souples redonnent l'analyse de `multires` à
l'identique (0 écart à ÷1,5, σ 0,8). Images identifiées : 348 / 386 à ÷1, ÷1,5, ÷2 ; 345 (σ 0,8)
ou 348 (σ 0) à ÷3. Échelle : 0,922 / 0,615 / 0,461 / 0,307 pixel capteur par pixel d'écran.

**Limites (valent pour chaque chiffre de ce §3)** : 6 états par condition et une visite (≈ 0,4 s) ;
÷1,5, ÷2, ÷3 sont des **rejeux dégradés non validés** : avec le réglage σ 0,8, le §5 de
MODULATIONS.md a mesuré jusqu'à +19 % d'écart à ÷2 entre rejeu et simulation directe ; aucun des
deux réglages n'est validé sur matériel, ni sur l'information ni sur `utile_final` ; HDR actif ;
phase caméra / écran non maîtrisée (§6 du rapport de séance).

### 3.3 Information par émission (Kio/s)

÷1 = MESURE ; ÷1,5, ÷2, ÷3 = REJEU NON VALIDÉ, **σ 0,8 / σ 0** (6 états). Pièces :
`multires_information.csv` (σ 0,8), `multires_information_s0.csv` (σ 0).

| Émission | ÷1 | ÷1,5 | ÷2 | ÷3 |
|---|---|---|---|---|
| `p1d2-c2-rs` | 309,5 | 172,2 / 262,9 | 141,9 / 242,1 | 67,1 / 178,9 |
| `mix248-prop-rs` | 238,8 | 167,6 / 219,1 | 136,8 / 207,5 | 59,5 / 154,5 |
| `mix248-equi-rs` | 172,2 | 143,6 / 165,8 | 128,6 / 161,6 | 85,7 / 139,3 |
| `mix248-prop-b-rs` | 249,3 | 174,3 / 238,2 | 138,0 / 225,2 | 66,1 / 169,5 |
| `p1d3-c1-rs` | 268,5 | 154,6 / 220,4 | 129,8 / 207,5 | 46,6 / 149,7 |
| `p1d3-c1-fins-rs` | 390,4 | 264,3 / 360,5 | 201,8 / 341,8 | 77,8 / 248,5 |
| `mix1248-prop-rs` | 227,5 | 163,3 / 217,4 | 131,1 / 205,3 | 75,1 / 152,9 |
| `bin-c2-rs` | 1 246,8 | 466,5 / 903,6 | 299,9 / 715,4 | 85,9 / 336,2 |
| `bin-c3-rs` | 751,9 | 471,7 / 696,5 | 318,6 / 634,9 | 126,2 / 386,8 |
| `bin-c4-rs` | 471,1 | 425,9 / 461,4 | 329,2 / 460,5 | 124,2 / 376,7 |
| `bin-c8-rs` | 118,5 | 116,7 / 113,1 | 109,5 / 115,0 | 35,2 / 115,8 |
| `pam4-c4-rs` | 711,2 | 428,9 / 625,0 | 311,6 / 581,4 | 110,1 / 392,7 |
| `p0-c2-rs` | 697,9 | 370,4 / 545,4 | 274,9 / 487,2 | 97,3 / 340,6 |
| `p1d2-c1-rs` | 616,9 | 346,2 / 494,7 | 264,4 / 454,2 | 115,4 / 315,8 |

Lecture (valeurs ponctuelles, sans intervalle : l'information se lit comme explication, jamais
comme critère, §6.1) :

- À chaque définition et aux deux flous, le meilleur binaire simple (`bin-c2-rs` à `bin-c4-rs`)
  porte plus d'information que toute émission à couches (÷2 : 329,2 contre au plus 274,9 à σ 0,8 ;
  715,4 contre au plus 487,2 à σ 0 ; ÷3 à σ 0,8, l'écart le plus faible : 126,2 contre 115,4).
- Le flou supposé change tout pour les cellules fines : à ÷3, `bin-c2-rs` porte 85,9 Kio/s à σ 0,8
  et 336,2 à σ 0 ; la couche B de P1 garde 0,78 bit par symbole à σ 0,8, 0,99 à σ 0.
- Paire par paire (σ 0,8 ; σ 0) : `p1d2-c2-rs` devant `mix248-prop-rs` à toutes les définitions
  aux deux flous ; devant `mix248-equi-rs` de ÷1 à ÷2, derrière à ÷3 à σ 0,8, devant à σ 0 ;
  derrière `mix248-prop-b-rs` à ÷1,5 à σ 0,8 seulement (172,2 contre 174,3), devant ailleurs ;
  `p1d3-c1-rs` derrière `mix1248-prop-rs` à ÷1,5 et ÷2 à σ 0,8 (154,6 contre 163,3 ; 129,8 contre
  131,1) et à ÷3 aux deux flous, devant ailleurs ; `p1d3-c1-fins-rs` devant `mix1248-prop-rs`
  partout. Aucun intervalle n'accompagne ces écarts.

Information par symbole (bit) des classes de la paire d'origine, σ 0,8 / σ 0 (RSB à ÷1 entre
parenthèses ; toutes les classes et émissions : pièces CSV) :

| Émission | classe | ÷1 | ÷1,5 | ÷2 | ÷3 |
|---|---|---|---|---|---|
| `p1d2-c2-rs` | B (8 px, ± 0,2) | 0,999 (10,6 dB) | 0,975 / 0,998 | 0,938 / 0,998 | 0,780 / 0,988 |
| `p1d2-c2-rs` | E1 (4 px) | 0,486 (−0,6 dB) | 0,188 / 0,421 | 0,105 / 0,364 | 0,031 / 0,190 |
| `p1d2-c2-rs` | E2 (2 px) | 0,015 (−19,7 dB) | 0,002 / 0,008 | 0,001 / 0,006 | 0,000 / 0,002 |
| `mix248-prop-rs` | 8 px (± 0,5) | 1,000 (18,3 dB) | 1,000 / 1,000 | 1,000 / 1,000 | 0,987 / 0,994 |
| `mix248-prop-rs` | 4 px | 0,811 (2,0 dB) | 0,618 / 0,793 | 0,477 / 0,763 | 0,239 / 0,562 |
| `mix248-prop-rs` | 2 px | 0,155 (−9,6 dB) | 0,076 / 0,140 | 0,052 / 0,123 | 0,022 / 0,070 |
| `mix248-equi-rs` | 8 px (± 0,5) | 1,000 (16,8 dB) | 1,000 / 1,000 | 1,000 / 1,000 | 0,982 / 1,000 |
| `mix248-equi-rs` | 4 px | 0,744 (1,0 dB) | 0,521 / 0,720 | 0,373 / 0,681 | 0,173 / 0,500 |
| `mix248-equi-rs` | 2 px | 0,133 (−10,2 dB) | 0,063 / 0,119 | 0,041 / 0,106 | 0,017 / 0,064 |

Lecture : à σ 0,8, l'étage E1 de P1 perd 61 % de son information dès ÷1,5 ; à σ 0, 13 %. La chute
« dès ÷1,5 » publiée dans la première version tenait donc pour l'essentiel au flou supposé.

### 3.4 Débit utile par récepteur émulé, RS(255,191) dur (amendement 3)

`utile_final` en Kio/s, **σ 0,8 / σ 0** hors ÷1, m_eff = 6 partout ; intervalles conservateurs par
états et blocs vérifiés : `lecture_rejeu.md` (σ 0,8), `lecture_rejeu_s0.md` (σ 0).

| Émission | ÷1 (MESURE) | ÷1,5 | ÷2 | ÷3 |
|---|---|---|---|---|
| `p1d2-c2-rs` | 81,4 | 64,8 / 73,3 | 51,0 / 74,2 | 0,0 / 77,8 |
| `mix248-prop-rs` | 30,6 | 30,2 / 28,5 | 30,2 / 28,5 | 8,9 / 28,5 |
| `mix248-equi-rs` | 65,3 | 62,2 / 63,1 | 57,0 / 62,7 | 0,0 / 62,7 |
| `mix248-prop-b-rs` | 68,2 | 33,6 / 59,8 | 34,5 / 39,0 | 21,7 / 33,6 |
| `p1d3-c1-rs` | 76,7 | 55,7 / 67,1 | 41,6 / 69,7 | 0,0 / 64,4 |
| `p1d3-c1-fins-rs` | 0,0 | 0,0 / 0,0 | 0,0 / 0,0 | 0,0 / 0,0 |
| `mix1248-prop-rs` | 26,6 | 26,1 / 26,6 | 26,1 / 26,1 | 17,7 / 25,7 |
| `bin-c3-rs` | 359,8 | 0,0 / 0,0 | 0,0 / 0,0 | 0,0 / 0,0 |
| `bin-c4-rs` | 342,7 | 0,0 / **302,4** | 0,0 / **210,7** | 0,0 / 0,0 |
| `bin-c8-rs` | 82,3 | 80,1 / 76,6 | 73,9 / 78,4 | 0,0 / 79,2 |
| `p0-c2-rs` | 292,8 | 0,0 / 212,1 | 0,0 / 135,4 | 0,0 / 0,0 |
| `p1d2-c1-rs` | 242,4 | 0,0 / 176,6 | 0,0 / 65,3 | 0,0 / 0,0 |

(`bin-c2-rs` et `pam4-c4-rs` : 0 bloc à toutes les définitions et aux deux flous.) Lecture : à
σ 0,8, les binaires de 3 et 4 px ne livrent plus rien dès ÷1,5 et seules les couches B de P1 et
les témoins livrent encore ; **à σ 0, cette lecture ne tient plus** : `bin-c4-rs` livre 302,4 et
210,7 Kio/s à ÷1,5 et ÷2, `p0-c2-rs` 212,1 et 135,4, et à ÷3 `bin-c8-rs` (79,2) fait jeu égal avec
`p1d2-c2-rs` (77,8). La première version concluait sur le seul σ 0,8 : conclusion retirée. Aucun
écart n'est significatif (intervalles par états, 6 états).

### 3.5 Débit utile à codes souples, meilleur code par classe en validation croisée (amendement 4)

Somme sur les classes du meilleur couple (code, entrelacement ∈ {aucun, état}) choisi sur une
moitié des états et évalué sur l'autre (octets d'information k/8 par bloc correct, CRC non déduit),
intervalle conservateur par états ; `vqlab codes` du binaire figé sur chaque jeu réduit
(`--interleave aucun,etat --batch 3`, codes par défaut, LLR gaussiens étalonnés sur les bits
connus de l'autre parité : rejeu à **bits connus**, CODES.md §7). ÷1 : codes de la séance
(`A-d1/codes`). Valeurs **σ 0,8 / σ 0** hors ÷1 ; intervalles dans `lecture_rejeu*.md`, pièces
`lecture_rejeu_codes.csv` et `lecture_rejeu_codes_s0.csv`.

| Émission | ÷1 (REJEU de la mesure) [IC par états] | ÷1,5 | ÷2 | ÷3 |
|---|---|---|---|---|
| `p1d2-c2-rs` | 187,1 [53,4 ; 400,1] | 73,5 / 159,9 | 80,5 / 108,8 | 31,3 / 84,3 |
| `mix248-prop-rs` | 102,0 [32,8 ; 193,3] | 83,3 / 103,1 | 69,7 / 97,8 | 14,9 / 78,4 |
| `mix248-equi-rs` | 119,1 [61,2 ; 141,3] | 98,5 / 116,9 | 62,0 / 109,6 | 38,8 / 99,8 |
| `mix248-prop-b-rs` | 109,3 [35,7 ; 204,1] | 87,1 / 105,0 | 78,6 / 130,4 | 21,3 / 72,8 |
| `p1d3-c1-rs` | 158,4 [16,0 ; 955,6] | 69,4 / 118,6 | 79,1 / 94,8 | 16,5 / 79,1 |
| `p1d3-c1-fins-rs` | 218,7 [27,8 ; 1 047,8] | 150,0 / 158,4 | 105,7 / 139,3 | 6,9 / 130,8 |
| `mix1248-prop-rs` | 84,1 [12,4 ; 347,8] | 66,0 / 81,4 | 61,1 / 77,6 | 23,9 / 66,6 |
| `bin-c2-rs` | 945,0 [559,9 ; 972,4] | 0,0 / **537,7** | 0,0 / **386,6** | 0,0 / 0,0 |
| `bin-c3-rs` | 528,0 [286,9 ; 591,8] | 226,4 / 535,5 | 95,7 / 259,8 | 0,0 / 212,7 |
| `bin-c4-rs` | 405,7 [247,3 ; 405,7] | 243,4 / 325,7 | 140,8 / 349,6 | 10,9 / **311,8** |
| `bin-c8-rs` | 101,4 [61,8 ; 101,4] | 101,4 / 91,3 | 62,8 / 93,0 | 9,0 / 101,4 |
| `p0-c2-rs` | 401,6 [155,4 ; 632,9] | 224,4 / 361,5 | 154,4 / 361,5 | 9,9 / 241,0 |
| `p1d2-c1-rs` | 318,4 [51,4 ; 1 202,6] | 241,0 / 276,4 | 160,7 / 320,5 | 9,6 / 241,0 |

Lecture : le code est choisi **par définition** (borne haute de ce qu'une émission unique
offrirait, amendement 4). Meilleur débit en valeur à chaque définition : à σ 0,8, ÷1 `bin-c2-rs`
945,0 ; ÷1,5 `bin-c4-rs` 243,4 (`p1d2-c1-rs` 241,0) ; ÷2 `p1d2-c1-rs` 160,7, `p0-c2-rs` 154,4,
`bin-c4-rs` 140,8 ; ÷3 `mix248-equi-rs` 38,8, `p1d2-c2-rs` 31,3. **À σ 0, un binaire simple est
devant à chaque définition** : ÷1,5 `bin-c2-rs` 537,7 ; ÷2 `bin-c2-rs` 386,6 (`p0-c2-rs` 361,5) ;
÷3 `bin-c4-rs` 311,8 (`p1d2-c1-rs` et `p0-c2-rs` 241,0). Le binaire de 2 px, muet dès ÷1,5 à σ 0,8,
livre encore 386,6 Kio/s à ÷2 à σ 0. L'avance en valeur des émissions à couches à ÷2 et ÷3, vue à
σ 0,8, n'est donc pas robuste au flou supposé. Écarts entre P1 et le meilleur binaire non
significatifs aux deux flous (intervalle par états) ; à σ 0 seulement, trois témoins mixtes
(`mix248-prop-rs`, `mix248-equi-rs`, `mix248-prop-b-rs`) sont dominés à intervalles disjoints par
`bin-c3-rs` et `bin-c4-rs` (lecture manuelle sur rejeu, pas un verdict), aucune émission P1 ne
l'est.

### 3.6 Règle du §6.1 appliquée telle qu'elle est écrite, lecture manuelle et effectifs

Appliquée **telle qu'elle est écrite** (amendement 5 : R = {÷1, ÷1,5, ÷2, ÷3}, ÷4 n'étant pas
offert par le téléphone ; un rejeu ne remplace jamais un point direct) : il n'existe de point direct
qu'à ÷1, donc **les quatre paires sortent « incomplet », en RS dur comme en codes souples**
(`verdict_regle.md`). C'est le seul verdict que permettent les données.

Lecture manuelle, **pas un verdict** (R réduit déclaré par `--resolutions`, rejeux traités comme des
points directs ; `lecture_rejeu.md` et `lecture_rejeu_s0.md`, avec une note de tête qui rétablit la
nature de chaque point, l'outil les étiquetant tous « direct ») :

| Flou ajouté | RS dur (4 paires) | codes souples (4 paires) | Écart significatif P1 / témoin apparié |
|---|---|---|---|
| σ 0,8 | « non tranché - puissance insuffisante » × 4 | « non tranché - puissance insuffisante » × 4 | aucun |
| σ 0 | « non tranché - puissance insuffisante » × 4 | « non tranché - puissance insuffisante » × 4 | aucun |

En valeur, P1 devance ses témoins à ÷1 (codes souples : 187,1 contre 102,0 à 119,1 pour
`p1d2-c2-rs` ; 218,7 contre 84,1 pour `p1d3-c1-fins-rs`). Ailleurs, l'ordre dépend du flou : à
σ 0,8, les témoins devancent P1 D2 à ÷1,5 en codes souples et à ÷3 en RS dur, P1 D2 devance
`mix248-prop-rs` et `mix248-prop-b-rs` à ÷3 en codes souples, pas `mix248-equi-rs` ; à σ 0,
`p1d2-c2-rs` devance ses trois témoins à toutes les définitions en RS dur, et en codes souples
sauf `mix248-equi-rs` à ÷2 et ÷3 (109,6 et 99,8 contre 108,8 et 84,3) et `mix248-prop-b-rs` à ÷2
(130,4). Aucun ordre ne tient d'un flou à l'autre.

Effectifs (CALCUL, `puissance.py` → `puissance.csv` pour σ 0,8, `puissance_s0.csv` pour σ 0 ;
méthode de l'amendement 5 : 80 % de puissance, cas le moins favorable des modèles « tout ou rien »
et « structurel », rafales de 19 états comptées 18, **marge de 20 % comprise** ; modèle B par
rééchantillonnage NOT RUN, 6 états ne formant pas une distribution). Trois colonnes par
définition : effectif si les fractions observées étaient vraies ; effectif « optimiste » si l'écart
réel était le plus grand compatible avec les intervalles de Wilson sur 6 états ; l'autre bout de la
fourchette **n'est pas borné**, car à toutes les cases les intervalles sur 6 états se recouvrent
(un écart nul est plausible). Paire d'origine `p1d2-c2-rs` / `mix248-prop-rs` :

| Code | Flou | ÷1 | ÷1,5 | ÷2 | ÷3 |
|---|---|---|---|---|---|
| RS dur | σ 0,8 | P1 : 33 ; opt. 1 | P1 : 59 ; opt. 1 | P1 : 146 ; opt. 1 | témoin : 84 ; opt. 3 |
| RS dur | σ 0 | P1 : 33 ; opt. 1 | P1 : 38 ; opt. 1 | P1 : 36 ; opt. 1 | P1 : 33 ; opt. 1 |
| codes souples | σ 0,8 | P1 : 10 ; opt. 1 | témoin : 416 ; opt. 2 | P1 : 323 ; opt. 1 | P1 : 46 ; opt. 1 |
| codes souples | σ 0 | P1 : 10 ; opt. 1 | P1 : 18 ; opt. 1 | P1 : 422 ; opt. 1 | P1 : > 400 ; opt. 1 |

(« P1 » ou « témoin » : émission devant en valeur ; « opt. » : effectif optimiste ; autre bout de
la fourchette non borné partout ; toutes les paires dans les deux CSV.)

Lecture : ces nombres ne dimensionnent rien de façon fiable ; selon l'écart réel, de 1 rafale à
aucune limite ; ils changent d'un ordre de grandeur avec le flou supposé. La première version en
tirait « ÷1 : 10 rafales atteignent 80 % » : phrase retirée. Le seul dimensionnement écrit avant
les résultats reste celui de l'amendement 5 (fractions simulées : 8 / 33 / 32 / 22 rafales).

## 4. Falaise du profil FF1 à une couche

### 4.1 Décodage par le récepteur du produit

Rafale réelle F-r3 (séance B : code 3, rendement 2/3, tenue 6 soit 20 états/s, `f30m.bin` de
30 Mio, 3840 × 2160, cadrage 0,964 pixel capteur par pixel d'écran, cellules de 2 px). Sous-ensemble
des **600 premières images** (le fichier y est complet à l'image ≈ 528), réduit par `vqlab
downscale` (intégration surfacique en lumière linéaire, **courbe de tons supposée sRGB** (la
courbe réelle de la caméra, HDR actif, ne l'est pas ; le rejeu de A-d1 emploie la courbe estimée
sur les rampes), flou gaussien σ en pixels de sortie, bruit 1 code, graine 1) puis décodé par le
récepteur du produit (`vorqalux fast-decode`, commit `ac188e0`, `--expect-sha256`). Référence : le
même sous-ensemble sans réduction (`--frames 0..600` sur le brut). Script `falaise_ff1.sh`, résumé
`falaise_ff1_tableau.py` → `falaise_ff1.csv`. **REJEU NON VALIDÉ** : aucune capture directe en
2560 × 1440 ni en 1920 × 1080 n'existe pour le caler ; le flou d'un vrai mode de capture moins défini
(mise à l'échelle du traitement d'image du téléphone) est inconnu. Le sous-ensemble a été lu par un
lien physique vers le brut (aucune écriture ; lien supprimé) ; le script recommande désormais une
copie (§10).

| Variante | px capteur par px écran | px capteur par cellule | Images verrouillées / bandeau lu / états identifiés | Blocs décodés / affichés | Fichier | Débit utile (Kio/s) |
|---|---|---|---|---|---|---|
| référence (aucune réduction) | 0,964 | 1,93 | 600 / 600 / 400 | 23 600 / 23 600 | **reconstruit**, SHA-256 identique | 1 745,4 |
| ÷1, σ 0,8 (flou seul) | 0,964 | 1,93 | 600 / 600 / 400 | **0** / 23 600 | rien reçu | - |
| ÷1,05 à ÷2, σ 0,8 (réglage par défaut du §5) | 0,918 à 0,482 | 1,84 à 0,96 | 600 / 600 / 400 | **0** / 23 600 | rien reçu | - |
| ÷1,1, σ 0,4 | 0,876 | 1,75 | 600 / 600 / 400 | 23 600 / 23 600 | reconstruit | 1 745,4 |
| ÷1,25, σ 0,4 | 0,771 | 1,54 | 600 / 600 / 400 | 23 598 / 23 600 | reconstruit | 1 735,6 |
| ÷1,1, σ 0 | 0,876 | 1,75 | 600 / 600 / 400 | 23 600 / 23 600 | reconstruit | 1 745,4 |
| ÷1,25, σ 0 | 0,771 | 1,54 | 600 / 600 / 400 | 23 599 / 23 600 | reconstruit | 1 735,6 |
| ÷1,35, σ 0 | 0,714 | 1,43 | 600 / 600 / 400 | 23 597 / 23 600 | reconstruit | 1 735,6 |
| **÷1,5, σ 0** (2560 × 1440) | 0,643 | 1,29 | 600 / 600 / 400 | **9 275** / 23 600 (39,3 %) | **0 / 120 chunks** | - |
| ÷2, σ 0 (1920 × 1080) | 0,482 | 0,96 | 600 / 600 / 400 | **0** / 23 600 | rien reçu | - |

Lecture :

1. **La falaise est franche** : entre ÷1,35 (tout décodé) et ÷2 (rien), avec un seul point
   intermédiaire à ÷1,5 où chaque état perd une partie de ses blocs (aucun état entier, aucun état
   vide : 39,3 % des blocs en moyenne). Avec un flou supplémentaire de 0,8 px de sortie, **même la
   capture non réduite ne livre plus aucun bloc** : le profil actuel n'a presque pas de marge au
   flou. La position exacte de la falaise dépend donc du flou réel d'un mode de capture moins
   défini, que seule une capture directe donnera.
2. **Ce qui survit** : à toutes les variantes, y compris ÷2 avec flou, les 600 images sont
   verrouillées, les bandeaux lus et les 400 états identifiés. La synchronisation (marqueurs,
   bandeau produit de 20 octets, règles) tient jusqu'à 0,48 pixel capteur par pixel d'écran ; seules
   les cellules de données de 2 px disparaissent (constat, pas une conception).
3. **Réception partielle à ÷1,5** : 39 % des blocs passent. Le carrousel continu apportant des
   réparations neuves à chaque passage (ADR 0012, D5), un tel récepteur pourrait reconstruire le
   fichier en plusieurs passages, de l'ordre de 575 Kio/s utiles (CALCUL par la règle D5, §4.2
   point 2) : **NOT RUN** ; la rafale ne contient que ≈ 1,8 passage (621 états pour 352 par
   passage). C'est en principe un second récepteur à débit plus faible sur la même émission à une
   couche ; la première version de ce point (≈ 2,3 passages, ≈ 690 Kio/s de symboles neufs, sans la
   marge de 3 σ de D5) est remplacée par le calcul D5.

### 4.2 Pertes de blocs par code FF1 au rejeu (levier « codage », ajouté après relecture)

Même sous-ensemble réduit, **300 premières images** (200 états), copiées puis supprimées ;
rejeu en coset des sept codes FF1 par `ff1-labreplay ff1-run` (binaire figé de la séance B,
étalonnage figé a-hist64x2-w8, `--codes ff1`), débits NET par `net_rates.py table` (CALCUL,
convention de `FF1_seanceB.md` : NET(10 %) publié seulement si ε = 10 % couvre les pertes par la
règle D5). Script `falaise_ff1_codes.sh` (option `SIGMA`), résumé `falaise_ff1_codes_tableau.py`
→ `falaise_ff1_codes.csv`. ÷1 = REJEU ; ÷1,5 et ÷2 = **REJEU NON VALIDÉ** (courbe sRGB supposée).
Le code 3 est celui que F-r3 affichait ; les autres sont rejoués « comme si » l'état les portait.

Pertes de blocs (% des blocs affichés) :

| Code (rendement) | ÷1 | ÷1,5, σ 0 | ÷2, σ 0 | ÷1,5, σ 0,8 | ÷2, σ 0,8 | NET(10 %) si toute l'émission était à ce code, ÷1 (Kio/s) |
|---|---|---|---|---|---|---|
| 0 (1/3) | 0,000 | **0,000** | **0,000** | 100 | 100 | 784,8 |
| 1 (1/2) | 0,000 | 0,008 | 96,856 | 100 | 100 | 1 193,1 |
| 2 (4/7) | 0,000 | 0,008 | 100 | 100 | 100 | 1 356,4 |
| **3 (2/3, affiché)** | 0,000 | **60,763** | 100 | 100 | 100 | 1 601,3 |
| 4 (3/4) | 0,182 | 100 | 100 | 100 | 100 | 1 791,9 |
| 5 (4/5) | 5,508 | 100 | 100 | 100 | 100 | non couvert |
| 6 (5/6) | 10,509 | 100 | 100 | 100 | 100 | non couvert |

Information par cellule (GMI des LLR, même étalonnage) : 0,869 (÷1), 0,704 (÷1,5, σ 0), 0,537
(÷2, σ 0), 0,335 (÷1,5, σ 0,8), 0,203 (÷2, σ 0,8). Contrôles : à ÷1,5, σ 0, le rejeu réel du code
affiché et le produit concordent bloc à bloc (4 632 blocs) ; le rejeu en coset en trouve 4 630
(2 blocs d'écart sur 2 états, code de retour 4 de `ff1-run`, sans effet sur la lecture) ; toutes
les autres variantes : « RÉFÉRENCE COHÉRENTE », code 0. Sur 300 images, le code 3 à ÷1,5 perd
60,8 % des blocs, contre 60,7 % (9 275 / 23 600 décodés) sur 600 images au §4.1.

Lecture :

1. **À flou ajouté nul, la falaise est d'abord une affaire de rendement** : la même modulation
   (binaire 2 px, même écran, même cadence) passe sans perte à ÷1,5 aux codes 0 à 2 et à ÷2 au
   code 0. Une émission FF1 à une seule couche, au code 0, servirait donc un récepteur 4K et un
   récepteur 1920 × 1080 avec le même débit (NET 784,8 Kio/s, CALCUL sur REJEU NON VALIDÉ) : au prix
   de la moitié du débit du code 3 pour le récepteur 4K.
2. **Avec le code 3 actuel**, un récepteur à ÷1,5 (σ 0) perd 60,8 % des blocs ; la règle D5
   demanderait alors ε = 206 % (`eps_d5_pct`), soit ≈ 2,8 passages du carrousel continu, pour un
   débit utile de l'ordre de 575 Kio/s (`net_eps_d5` 574,8 ; CALCUL, blocs perdus supposés
   indépendants) pendant que le récepteur 4K garde 1 601 à 1 751 Kio/s. Ce serait déjà deux
   récepteurs à des débits dans un rapport ≈ 3 sur la même émission, sans changer le produit :
   **NOT RUN** (la rafale ne contient que ≈ 1,8 passage ; aucune capture directe à 2560 × 1440).
3. **À flou ajouté 0,8 px, rien ne passe**, même au rendement 1/3 (information 0,335 bit par
   cellule à ÷1,5, sous le seuil du code 0) : si le vrai mode de capture moins défini floute autant,
   seul un pas de cellule plus grand (une couche grossière) servirait le récepteur faible. Les deux
   flous encadrent la réalité ; seule une capture directe (§7.1) dira lequel s'en approche.
4. Ces rejeux supposent que le récepteur faible reçoit des blocs complets d'un code qu'il peut
   décoder ; une émission réelle à plusieurs rendements (une part des blocs au code 0, le reste au
   code 3) n'existe pas dans le produit et n'a pas été rejouée (NOT RUN).

## 5. P0 comme signal à couches (essai M3 n° 2)

Traces physiques du récepteur (une ligne par seconde et par voie, compteurs cumulés) et bilan de
l'émetteur ; script `p0_voies.py`, sorties `p0_voies.csv`, `p0_voie_b_seule_calcul.txt`.
« Échec par capture » = tentatives RS + CRC sans paquet valide / tentatives ; c'est un taux **par
capture**, pas par paquet émis (addendum de l'essai : un état de B est photographié ≈ 3 fois, un
état de détail ≈ 1,5 fois).

| Trace | Voie | États/s | Émis (paquets/s) | Valides reçus (/s, recaptures comprises) | Échec par capture [IC 95 %] |
|---|---|---|---|---|---|
| avant l'arrêt (89,7 s, portrait) | B | 10 | 178,7 | 493,8 | 1,24 % [1,15 ; 1,35] |
| | H | 20 | 357,3 | 449,1 | 6,83 % [6,60 ; 7,07] |
| | V | 20 | 357,3 | 466,4 | 5,09 % [4,89 ; 5,30] |
| | D | 20 | 357,3 | 465,1 | 3,49 % [3,33 ; 3,67] |
| après la reprise (280,5 s, paysage, tenu à la main) | B | 10 | 178,7 | 416,7 | 9,14 % [8,98 ; 9,30] |
| | H | 20 | 357,3 | 357,2 | 17,47 % [17,26 ; 17,68] |
| | V | 20 | 357,3 | 373,3 | 16,22 % [16,02 ; 16,43] |
| | D | 20 | 357,3 | 358,0 | 16,32 % [16,11 ; 16,53] |

MESURE (compteurs des traces ; intervalles de Wilson par tentative, qui ignorent la corrélation
entre captures). Les voies de détail échouent 1,8 à 5,5 fois plus souvent que B par capture, **pour
un seul récepteur à une seule définition** (1920 × 1080 à 30 i/s, téléphone tenu à la main, HDR
actif ; `M3_physique_essai1.md`). **Échelle et cadence sont confondues** : B est émise à 10 états/s
et photographiée ≈ 3 fois par état, les détails à 20 états/s et ≈ 1,5 fois ; l'addendum de l'essai
attribue une part des échecs de détail à des paliers déterministes de pose (« 1/3 des captures de
détail »). Ces taux ne prouvent donc pas un comportement en couches spatiales. (La première version
publiait aussi des taux sur des « secondes stables » choisies sur la voie B elle-même : sélection
circulaire, colonne retirée.)

**Récepteur limité à la voie B (CALCUL sur trace réelle)**. Hypothèses : carrousel séquentiel de
l'émetteur 0.1.0 (chaque voie visite les blocs l'un après l'autre et émet les K = 1 025 sources et
ses R = 257 réparations propres) : **périmé** (ordonnancement par fenêtre conjointe, ADR 0010) ;
pertes par paquet émis indépendantes : **rejeté** par l'addendum de l'essai (« Un modèle à pertes
indépendantes est rejeté par les données ») ; 178,7 paquets/s sur B (bilan de l'émetteur), 8 paquets
par symbole de 256 octets, un créneau sur 16 pour le manifeste ; RaptorQ décodable avec K + 2
symboles.

| Grandeur | Valeur | Étiquette |
|---|---|---|
| symboles par seconde sur B | 22,33 | CALCUL |
| **plafond** : 4 Mio avec K symboles par bloc, sans perte (ne dépend que du débit émis sur B) | 783 s, soit **≤ 5,23 Kio/s** | CALCUL |
| durée d'une visite de bloc sur B (carrousel 0.1.0) | 61,2 s | CALCUL |
| perte par paquet ÉMIS tolérée pour finir un bloc en une visite ((K + 2) / (K + R) symboles) | 2,73 % | CALCUL, hypothèses rejetée et périmée |
| durée pour 4 Mio en 16 visites | 980 s, soit 4,18 Kio/s | CALCUL, hypothèses rejetée et périmée : ordre de grandeur pour l'émetteur de l'essai seulement |
| mesuré, B + H + V + D, même essai | 363 s, 11,3 Kio/s | MESURE |

Seul le plafond de 5,23 Kio/s vaut indépendamment de l'ordonnancement et du modèle de pertes. Les
pertes réelles sont corrélées (rangées de tuiles, captures redondantes) : l'addendum de l'essai
trouve ≈ 91 % de symboles complets pour ≈ 92 % de paquets valides, bien mieux que ce que donnerait
l'indépendance ; la durée sous indépendance est donc pessimiste, sans que l'écart soit chiffré.

**Test ou simulation d'un récepteur limité à certaines voies qui reconstruit le fichier** :
`apps/cli/tests/t05_optical.rs` (`t05_lane_b_alone_reconstructs_file`,
`t05_unreadable_details_b_still_finishes`, `t05_full_hd_four_chunks`), résultats dans
`M2_synthetic.md` : B seule, 960 × 540, 48 Kio, 48,52 s simulées ; B + H + V + D émis, flou σ = 1,5
(détails illisibles), 56,42 s ; 1080p, 807 Kio : B seule 231,10 s, B + H + V + D à σ = 2,5 231,20 s,
SHA-256 identiques (SIMULATION, canal `vq-sim` non calibré). `T08_logical.md` : voie B seule,
20 / 20 (SIMULATION logique). Sur matériel : **NOT RUN**.

## 6. Ce que la théorie permet d'attendre (CALCUL)

Script `theorie_couches.py`, sortie `theorie_couches.csv`. Question : pour un écran à amplitude
crête bornée vu par un récepteur fort et un récepteur faible (version passe-bas du fort), quels
couples (débit du faible, débit du fort) atteint-on par partage de surface (témoin `binary_mix`),
partage du temps, couches de Haar, superposition hiérarchique d'amplitudes (PAM-4 hiérarchique) ?

**Modèle de débit (écrit après relecture)** : « même fichier, chacun à son débit », celui de Q1.
Chaque récepteur reçoit l'information mutuelle de **son** canal sur l'émission entière ; le même
comptage s'applique aux quatre schémas. Cela suppose un **codage adapté à chaque récepteur**
(fontaine sans rendement fixe, ou redondance incrémentale) : FF1, à rendement LDPC fixe par bloc,
ne l'a pas (§4.2). La première version comptait au récepteur faible, pour la seule superposition,
I(b1;Y) au lieu de I(X;Y) : comptage incohérent qui fabriquait le seul gain non nul de Haar
(« +58 % »), retiré.

Hypothèses (toutes discutables) : H1 canal linéaire par échelle, RSB = amplitude² × γ1(échelle) ;
H2 γ1 du récepteur fort étalonné sur les étages de Haar **mesurés** à A-d1 (`stages.csv` : RSB
mesuré / amplitude nominale²) : 8 px 24,6 dB, 4 px 24,6 dB, 2 px 12,4 dB, 1 px −5,0 dB ; variante
étalonnée sur les étages de P0 à 4 et 2 px (22,1 et 19,1 dB) et sur l'étage E2 de `p1d2-c1-rs`
à 1 px (2,5 dB ; amplitude nominale 0,025, la première version employait 0,0125 à tort) ; H3
récepteur faible à ÷r : γ1_faible(p) = γ1_fort(p / r) ; H4 couches orthogonales, bruit indépendant
de l'amplitude (favorable à Haar et à la superposition, qui baissent l'amplitude de chaque
couche) ; H5 capacité à entrée binaire de chaque bit de Haar, information mutuelle de la
constellation entière pour la superposition (décodage à plusieurs étages : favorable au
conventionnel), sans perte de code ni pilote ; H6 1 bit par px² et par état = 8 075,7 Kio/s (zone
de la séance 1, 15 états/s). Dans ce modèle, partage de surface et partage du temps donnent la même
région (combinaisons convexes des mêmes points). Les débits sont des capacités, pas des débits
utiles.

Contrôle de l'étalonnage : prédit à pleine amplitude, le binaire 8 px donne 18,6 dB (mesuré
18,3 dB pour la classe 8 px des témoins), le binaire 2 px 6,4 dB contre ≈ 2,8 dB équivalents au
taux d'erreur mesuré (8,5 %), le binaire 4 px 18,6 dB contre ≈ 8,5 dB : le modèle **surestime** le
binaire réel aux petites cellules (échantillonnage en un point, non-linéarité).

Gain maximal des couches de Haar sur le meilleur schéma conventionnel (partage de surface ou de
temps, superposition), à débit du faible imposé, **sur une grille de 1 000 parts** du maximum du
faible :

| Régime | Débit max. du faible seul | Débit max. du fort seul | Gain de Haar sur le conventionnel |
|---|---|---|---|
| étalonnage principal, ÷1,5 / ÷2 / ÷3 / ÷4 | 730 / 468 / 182 / 117 Kio/s | 1 872 Kio/s | **0,0 %** partout |
| variante (P0 à 4 et 2 px, `p1d2-c1-rs` à 1 px), ÷1,5 / ÷2 / ÷3 / ÷4 | 1 512 / 829 / 378 / 207 Kio/s | 3 316 Kio/s | **0,0 %** partout |
| faible idéalisé « mur » : voit 8 px et plus comme le fort, rien en dessous | 250 Kio/s | 1 872 Kio/s | **0,0 %** partout |

Ce qui sépare les schémas conventionnels entre eux (colonne `gain_haar_sur_surface_pct`, aux parts
fixes ; Haar fait exactement comme la superposition) : la superposition hiérarchique dépasse le
seul partage binaire de surface ou de temps quand le faible demande une part importante de son
maximum, par exemple à ÷2 (principal), fort 1 665,0 contre 1 576,4 Kio/s (+5,6 %) pour un faible à
187 Kio/s et 1 164,8 contre 861,9 (+35,1 %) pour un faible à 374 Kio/s ; dans le régime « mur »,
1 223,2 contre 487,1 (+151 %) pour un faible à 100 Kio/s. Au-delà de ce que le binaire peut donner
au faible, seule la superposition l'atteint.

Lecture :

1. Sous contrainte d'amplitude crête, une émission de Haar est une somme de motifs binaires à
   plusieurs échelles dont chacun perd de l'amplitude (Δ + 3a1 + 3a2 ≤ 0,5). Avec un même comptage
   « même fichier » pour tous, elle ne sort jamais de la région atteinte par les binaires à une
   échelle, leurs mélanges et la superposition d'amplitudes à une échelle : gain **nul** dans tous
   les régimes testés, y compris le faible idéalisé en mur à 8 px.
2. Dans ce modèle, le récepteur faible est servi par deux leviers conventionnels : un codage
   adapté à son débit (sans lui, un rendement fixe crée la falaise du §4), puis des niveaux
   d'amplitude supplémentaires aux échelles qu'il voit (superposition). Le modèle surestime ces
   niveaux aux petites cellules (contrôle ci-dessus ; à A-d1, `pam4-c4-rs` ne livre aucun bloc en
   RS dur malgré 711 Kio/s d'information) : à vérifier sur matériel.
3. Robustesse : la relecture a refait le calcul avec le binaire et la superposition étalonnés sur
   les binaires mesurés, le faible lu directement sur le rejeu, et des macro-cellules de Haar de 4,
   8 et 16 px : 0,0 % dans tous les cas (TEST de relecture, fait avec l'ancien comptage, qui ne
   pouvait que favoriser Haar).
4. Ce calcul ignore l'interférence entre couches au-delà de celle déjà dans le bruit mesuré, les
   pilotes et le code ; il favorise Haar (H4) mais surestime aussi le binaire réel aux petites
   cellules : ni borne haute ni borne basse stricte, un ordre de grandeur.

## 7. Ce qu'il faut filmer pour trancher

Rien de ce paragraphe n'a été filmé. Tous les volumes et durées sont des CALCULS (durées : ordres de
grandeur tirés des débits de rapatriement mesurés) ; volumes sur la luminance seule (8 bits par pixel),
4K 30 i/s 0,232 Gio/s, 2560 × 1440 30 i/s 0,103 Gio/s, 1920 × 1080 60 i/s 0,116 Gio/s,
1280 × 720 60 i/s 0,052 Gio/s (F-r3 : 932 images, 7,2 Gio, 31 s, MESURE). Contraintes connues :
écriture du téléphone ralentie au-delà de ≈ 10 Go écrits coup sur coup (séance 1, §9) ;
rapatriement 11 à 22 Mio/s ; ≈ 25 Go libres sur le disque du PC (déchargement vers la machine de
calcul ou rejeu et suppression au fil de l'eau) ; un seul téléphone ; 960 × 540 non offert.

### 7.1 Étape 1 : caler la falaise et le rejeu (prérequis de Q1 et de Q2)

| Élément | Valeur |
|---|---|
| Émission | FF1 réglage de F-r3 (code 3, tenue 6, `f30m.bin`), carrousel continu, même session d'émetteur pour toutes les captures |
| Captures directes, même poste, sans toucher au support | 3840 × 2160 30 i/s, 2560 × 1440 30 i/s, 1920 × 1080 60 i/s, 1280 × 720 60 i/s ; 31 s chacune ; 2 rafales par définition, ordre 4K → 720p → 1440p → 1080p → 4K… pour voir une dérive |
| Volume | par série de quatre : 7,18 + 1,60 + 3,19 + 3,59 = 15,6 Gio (16,7 Go), donc **au-delà** des ≈ 10 Go écrits coup sur coup ; **rapatrier après chaque paire** : 4K + 720p (8,8 Gio, 9,4 Go) puis 1440p + 1080p (6,8 Gio, 7,3 Go) ; **31,1 Gio** pour deux séries |
| Durée de séance | ≈ 1 h 30 à 2 h (captures ≈ 10 min, quatre rapatriements ≈ 25 à 50 min au total, contrôles) |
| Mesures tirées | blocs décodés par définition (récepteur produit), position réelle de la falaise ; pertes par code au rejeu (`ff1-run`) à chaque définition ; rejeu ÷r de la 4K comparé à la capture directe de même taille : le σ et le bruit du rejeu à retenir, critère ± 10 % sur l'information ET sur les blocs (MODULATIONS.md §5) |

### 7.2 Q1 : démonstration à deux récepteurs

Le produit n'a pas de signal à couches (FF1) ou n'en a qu'un très lent (P0, ≈ 11 Kio/s). Trois
voies, à choisir par le lot de conception :

- **FF1 à une couche, plusieurs rendements ou redondance incrémentale** (ajoutée après relecture) :
  une part des blocs à un code plus robuste dans la même émission, ou un récepteur partiel qui
  cumule plusieurs passages du carrousel continu (§4.1 point 3, §4.2). Aucun changement de
  modulation ; à chiffrer d'abord en rejeu sur les captures directes du §7.1.
- **FF1 + une couche grossière** (à concevoir ; la théorie du §6 dit que la superposition ou le
  partage du temps ou de la surface suffit et que Haar n'y ajoute rien avec les RSB mesurés) :
  même protocole à 4K et 1080p.
- **P0 tel quel** (preuve de principe à bas débit) : une émission `--lanes bhvd` en boucle, reçue
  par l'application produit de près (toutes voies) puis à une distance ou une définition où les
  voies de détail tombent, sans redémarrer l'émetteur. Le récepteur limité à B plafonne à
  ≈ 5,2 Kio/s dans la configuration de l'essai M3 (§5) ; son débit réel avec l'émetteur actuel
  n'est pas calculé (NOT RUN).

Simultanéité : avec un seul téléphone, les deux réceptions sont **successives** sur la même
émission (le carrousel continu rend le signal stationnaire, mais ce n'est pas « simultané ») ; le
sondage annonce une caméra logique multiple (`LOGICAL_MULTI_CAMERA`, caméras physiques 2, 5, 6) dont
l'usage en flux concurrents n'a jamais été essayé (NOT RUN) ; sinon un second appareil.

**Critère écrit avant tout résultat** (corrigé après relecture : deux issues distinctes). Pour UNE
session d'émission (même étiquette de session, émetteur non redémarré), deux réceptions dont les
définitions diffèrent d'au moins × 2 en linéaire reconstruisent chacune le fichier avec le SHA-256
attendu, et le débit utile de fichier de la moins définie est au plus la moitié de celui de la plus
définie ; répété sur deux sessions. Issue **« démontré, un appareil en séquence »** : un même
téléphone, deux modes de capture (ou deux distances) l'un après l'autre ; c'est une preuve de
principe du signal, pas une réponse à Q1 (ni plusieurs récepteurs, ni simultané). Issue
**« démontré, deux récepteurs physiques simultanés »** : deux appareils (ou deux caméras physiques
en flux concurrents) filment la même émission en même temps, à des définitions ou des distances
différentes ; seule cette issue répond « oui » à Q1 telle qu'elle est posée. Sinon « non démontré ».
Volume FF1 : 2 sessions × (une 4K de 31 s + une 1080p de 2 à 3 passages, ≈ 90 s) ≈ 2 × (7,2 + 10,4)
≈ 35 Gio, à rapatrier capture par capture ; quelques Gio en P0 (réception sur le téléphone, rien à
rapatrier hors journaux).

### 7.3 Q2 : rafales longues de la campagne dédiée

| Élément | Valeur |
|---|---|
| Campagne | `seance1/multirecepteurs_ecranA.json` et variantes à graine distincte (`--rep N`, amendement 5), 9 émissions, 19 états par condition, rafale de 374 images |
| Volume par rafale | 4K 2,89 Gio ; 2560 × 1440 1,28 Gio ; 1080p60 1,44 Gio ; 720p60 0,64 Gio |
| Rafales pour 80 % de puissance (amendement 5, fractions SIMULÉES, marge comprise) | 8 / 33 / 32 / 22 de ÷1 à ÷3 ; **≈ 126 Gio** avec 1080p et 720p à 60 i/s (95,6 Gio annoncés par l'amendement à 30 i/s) : plusieurs séances |
| Rafales d'après les fractions OBSERVÉES ici | non bornées (§3.6) : 6 états par condition ne permettent pas de dimensionner |
| Palier de la séance 1 (8 / 3 / 3 / 22 rafales) | 45,4 Gio à 60 i/s ; ≈ 3 h de captures et de rapatriements (rapatriement seul : 35 à 70 min), plus les codes souples hors ligne sur la machine de calcul ; donne au moins des fractions sur 19 × N états, donc un dimensionnement |
| Critère | celui du §6.1, amendements 1 à 5, **inchangé** ; tout autre critère (par exemple information par classe, ou comparaison au seul ÷1) serait une nouvelle expérience à écrire avant de filmer |

Lecture : la règle écrite ne peut pas trancher Q2 en une séance à ÷1,5 et ÷2 d'après les fractions
simulées de l'amendement 5 ; les fractions observées ne disent pas mieux. Si Q2 doit être tranchée
à coût raisonnable, il faut décider AVANT la séance s'il s'agit de la règle actuelle (plusieurs
séances) ou d'une nouvelle règle enregistrée. Les captures directes du §7.1 sont un prérequis : sans
elles, les rejeux ne disent même pas quel flou retenir (§3).

## 8. Limites et NOT RUN

- **Une seule rafale physique par modulation, 6 états par condition** (A-d1) ; les intervalles par
  états sont larges et rien n'est significatif entre P1 et ses témoins.
- **Rejeux dégradés non validés** (§3, §4) : ÷1,5, ÷2, ÷3 de A-d1 et toutes les réductions de F-r3
  dépendent du flou et du bruit supposés ; l'ordre des émissions à A-d1 change entre σ 0 et σ 0,8
  et, pour FF1, le résultat passe du tout au rien entre σ 0 et σ 0,8 à la même définition. Aucune
  capture directe à une autre définition n'existe. Courbe de tons supposée sRGB pour F-r3.
- **Codes souples à bits connus** (LLR gaussiens étalonnés sur les bits de l'autre parité, succès
  d'un bloc jugé par oracle, code choisi par définition : borne haute d'une émission unique).
- **HDR actif** à la séance 1 ; phase caméra / écran non maîtrisée ; un quart des états prolongés à
  l'émission.
- **Théorie (§6)** : modèle linéaire, bruit indépendant de l'amplitude, couches orthogonales,
  capacités sans perte de code, codage adapté à chaque récepteur ; étalonné sur des étages mesurés
  une fois ; il surestime le binaire et le PAM réels aux petites cellules ; ordre de grandeur.
- **P0 (§5)** : taux par capture et non par paquet émis, échelle et cadence confondues ; la durée
  « voie B seule » repose sur une hypothèse rejetée et un ordonnancement périmé ; un récepteur
  réellement limité à la voie B n'a jamais été mis en œuvre.
- Durées de calcul non publiées (machine partagée).

NOT RUN : deux récepteurs sur une même émission (Q1, niveau iii) ; toute capture directe à
2560 × 1440, 1920 × 1080 ou 1280 × 720 d'une campagne de modulations ou d'une émission FF1 ;
validation du rejeu multirésolution sur matériel ; rafales longues (centaines d'états) ; ordre
inverse aux définitions réduites ; comparaison d'une modulation « spatio-temporelle » (couches à
cadences différentes) à une modulation à cadence unique sur matériel ; réception FF1 en plusieurs
passages d'un récepteur partiel (§4.1, point 3) ; émission FF1 à plusieurs rendements ; débit d'un
récepteur limité à la voie B avec l'émetteur P0 actuel (SIMULATION `vorqalux logical --lanes b`
possible, non faite) ; flux concurrents de la caméra logique multiple ; modèle B (rééchantillonnage)
du calcul de puissance ; `vqlab codes` à ÷4 (non offert par le téléphone).

## 9. Régénérer

Depuis la racine du dépôt (`source tools/env.sh`), binaires déjà construits (labo figé de la séance 1
pour A-d1, labo courant pour la réduction de F-r3, produit `ac188e0`, `ff1-labreplay` figé de la
séance B) :

```sh
P=research/reports/data/multirecepteurs
W=D:/dev/VORQALUX/work/q123/multirx
SD=D:/dev/VORQALUX/work/lab/seance1-20261203
PR=research/reports/data/lab_seance1_20261203/probe.json
# §3 : rejeu multirésolution de A-d1, flou ajouté 0,8 (défaut) puis 0 (sorties suffixées _s0)
RAYON_NUM_THREADS=8 bash $P/rejeu_multires_Ad1.sh $W/ad1
SIGMA=0 RAYON_NUM_THREADS=8 bash $P/rejeu_multires_Ad1.sh $W/ad1
for s in "" _s0; do for f in 1.5 2 3; do
  mkdir -p $W/ad1/pts$s/x$f/analyse; cp $W/ad1/mr$s/x$f/* $W/ad1/pts$s/x$f/analyse/; done; done
python -I -X utf8 $P/tableau_multires.py $W/ad1/mr/multires.csv                    # multires_information.csv
python -I -X utf8 $P/tableau_multires.py $W/ad1/mr_s0/multires.csv --suffix _s0    # multires_information_s0.csv
python -I -X utf8 research/lab/tools/seance1/multirecepteurs.py --point "÷1=$SD/A-d1/analyse" \
  --probe $PR --out $W/ad1/verdict_regle                                            # verdict_regle.md
for s in "" _s0; do
  python -I -X utf8 research/lab/tools/seance1/multirecepteurs.py --point "÷1=$SD/A-d1/analyse" \
    --point "÷1,5=$W/ad1/pts$s/x1.5/analyse" --point "÷2=$W/ad1/pts$s/x2/analyse" \
    --point "÷3=$W/ad1/pts$s/x3/analyse" --probe $PR \
    --nature "REJEU NON VALIDÉ (MODULATIONS.md §5)" --resolutions '÷1,÷1,5,÷2,÷3' \
    --out $W/ad1/lecture_rejeu$s
done
python -I -X utf8 $P/annoter_lecture.py $W/ad1/lecture_rejeu 0.8 ""                 # lecture_rejeu*.{md,csv}
python -I -X utf8 $P/annoter_lecture.py $W/ad1/lecture_rejeu_s0 0 _s0              # lecture_rejeu*_s0.{md,csv}
python -I -X utf8 $P/puissance.py $W/ad1/lecture_rejeu/multirecepteurs.csv \
  $W/ad1/lecture_rejeu/multirecepteurs_codes.csv                                    # puissance.csv
python -I -X utf8 $P/puissance.py $W/ad1/lecture_rejeu_s0/multirecepteurs.csv \
  $W/ad1/lecture_rejeu_s0/multirecepteurs_codes.csv --out $W/ad1/p_s0 && \
  cp $W/ad1/p_s0/puissance.csv $P/puissance_s0.csv                                  # puissance_s0.csv
# §4.1 : falaise FF1 (sous-ensemble src600 à COPIER d'abord, voir l'en-tête du script)
bash $P/falaise_ff1.sh $W/ff1 1.05 1.1 1.25 1.5 2 && SIGMA=0 bash $P/falaise_ff1.sh $W/ff1 1.1 1.25 1.35 1.5 2
SIGMA=0.4 bash $P/falaise_ff1.sh $W/ff1 1.1 1.25 && SIGMA=0.8 bash $P/falaise_ff1.sh $W/ff1 1
python -I -X utf8 $P/falaise_ff1_tableau.py $W/ff1                                 # falaise_ff1.csv
# §4.2 : pertes par code (copie de 300 images, supprimée à la fin)
bash $P/falaise_ff1_codes.sh $W/ff1 1.5 2 && SIGMA=0.8 bash $P/falaise_ff1_codes.sh $W/ff1 1.5 2
python -I -X utf8 $P/falaise_ff1_codes_tableau.py $W/ff1                           # falaise_ff1_codes.csv
# §5 et §6
python -I -X utf8 $P/p0_voies.py                                                    # p0_voies.csv
python -I -X utf8 $P/theorie_couches.py                                             # theorie_couches.csv
```

Contrôles faits : ÷1 du multires identique à l'analyse de séance (0 écart sur 1 943 cellules) ; jeu
réduit ÷1,5 identique au point ÷1,5 du multires (0 écart, σ 0,8) ; décodage de référence de F-r3 sur
600 images : 23 600 / 23 600 blocs, SHA-256 identique, 1 745,4 Kio/s (identique au décodage de
séance) ; rejeu en coset `ff1-run` sur 300 images sans réduction : « RÉFÉRENCE COHÉRENTE », produit et
rejeu identiques bloc à bloc, 11 800 / 11 800 blocs au code 3 ; `annoter_lecture.py` ne modifie
aucune colonne d'origine (deux colonnes ajoutées en fin de ligne).

## 10. Corrections après relecture

| Constat | Gravité | Suite donnée |
|---|---|---|
| R1-1 : comptage du débit du faible incohérent entre schémas (superposition : I(b1;Y) seul) | important | **Corrigé** : modèle « même fichier » écrit, I(X;Y) compté pour la superposition (`theorie_couches.py`). Gain de Haar 0,0 % partout, régime « mur » compris ; « +58 % » et « fort ramené à ≈ 520 Kio/s » retirés du Résumé et du §6 |
| R1-2 : « au plus +58 % » n'était que le maximum d'une grille de 9 parts | important | **Corrigé** : maximum pris sur une grille de 1 000 parts (ligne « max grille » de `theorie_couches.csv`) ; après la correction R1-1, il vaut 0,0 % partout |
| R1-3 : étalonnage « variante » : amplitude 0,0125 au lieu de 0,025 pour l'étage à 1 px ; libellé « étages de P0 » inexact | important | **Corrigé** : 0,025 (`stages.csv`), 1 px à 2,5 dB, source `p1d2-c1-rs` écrite ; nouveaux maxima 1 512 / 829 / 378 / 207 et 3 316 Kio/s ; gain toujours 0,0 % |
| R1-4 et R2-1 : rejeu A-d1 au seul flou σ 0,8 (aucun flou à ÷1), alors que ce flou efface à lui seul les cellules de 2 px de FF1 | important | **Refait** : rejeu complet à σ 0 (information, RS dur, codes souples, lecture manuelle, effectifs) publié à côté de σ 0,8 ; plusieurs lectures de la première version ne tenaient qu'à σ 0,8 et sont retirées (§3.3, §3.4, §3.5, §3.6) |
| R1-5 : une série de quatre définitions (15,6 Gio, 16,7 Go) dépasse les ≈ 10 Go écrits coup sur coup | important | **Corrigé** (§7.1) : rapatriement par paires, 4K + 720p (8,8 Gio) puis 1440p + 1080p (6,8 Gio) |
| R1-6 : lecture du §3.3 contredite par le tableau pour deux paires | mineur | **Corrigé** : lecture paire par paire, aux deux flous |
| R1-7 : Résumé point 3 appuyé sur l'information, que le §6.1 exclut ; phrase source tronquée au §2 | mineur | **Corrigé** : le Résumé s'appuie sur le débit utile (et dit que l'ordre dépend du flou) ; l'information est citée comme explication ; phrase entière de MODULATIONS.md au §2 |
| R1-8 : seuil K/(K+R) au lieu de (K+2)/(K+R) ; hypothèse d'indépendance rejetée par la source | mineur | **Corrigé** : 2,73 % ; hypothèse signalée comme rejetée (et pessimiste) au §5 et dans `p0_voie_b_seule_calcul.txt` |
| R1-9 : `lecture_rejeu.csv` étiquette ÷1 « REJEU NON VALIDÉ » et tous les points « direct » ; effectifs 8 / 33 / 32 / 22 sous une étiquette MESURE / REJEU | mineur | **Corrigé** : `annoter_lecture.py` ajoute `nature_point` et `sigma_ajoute_px` et une note de tête au `.md` (colonnes d'origine conservées) ; au §2, « CALCUL sur fractions SIMULÉES, marge comprise » |
| R2-2 : titre du Résumé point 2 (« n'alimente pas un récepteur moins défini ») contredit par ses chiffres | important | **Corrigé** : « entièrement jusqu'à ÷1,35, partiellement à 2560 × 1440, plus du tout à 1920 × 1080 » ; réponse transmise corrigée |
| R2-3 : levier « codage » (rendement plus bas, redondance incrémentale) oublié ; falaise mesurée au seul code 3 | important | **Fait** : rejeu `ff1-run` en coset des codes FF1 0 à 6 sur 300 images de F-r3 à ÷1, ÷1,5 et ÷2, flou ajouté 0 et 0,8 px (§4.2, `falaise_ff1_codes.csv`) : à σ 0, codes 0 à 2 sans perte à ÷1,5 et code 0 sans perte à ÷2 ; à σ 0,8, tout perdu ; le §6 dit que ses couples supposent un codage adapté ; voie « une couche, plusieurs rendements » ajoutée au §7.2 |
| R2-4 : « secondes stables » choisies sur la voie B (circulaire) ; échelle et cadence confondues | important | **Corrigé** : colonne et rapports « 14 à 45 fois » retirés ; « se comporte comme un signal à couches » remplacé par « échelle et cadence confondues » (§1, §5) |
| R2-5 : CALCUL « voie B seule » sur une hypothèse rejetée et un ordonnancement périmé, repris au §7.2 | important | **Corrigé** : hypothèses marquées rejetée / périmée ; seul le plafond ≤ 5,23 Kio/s (indépendant des deux) est repris au §7.2 ; recalcul avec l'émetteur actuel NOT RUN |
| R2-6 : la MESURE de l'essai M3 n° 2 est une reprise, pas l'arrivée d'un récepteur vierge | mineur | **Corrigé** (Résumé point 1, §1) |
| R2-7 : critère de Q1 « démontré » avec un seul téléphone en séquence | mineur | **Corrigé** (§7.2) : deux issues écrites d'avance ; seule « deux récepteurs physiques simultanés » répond « oui » à Q1 |
| R2-8 : puissance a posteriori sur 6 états, sans marge ni modèle B, convertie en recommandation | mineur | **Corrigé** : marge de 20 % appliquée, fourchette (bout optimiste calculé, autre bout non borné), phrase « ÷1 : 10 rafales atteignent 80 % » retirée ; modèle B NOT RUN (déclaré) |
| R2-9 : procédure de régénération par lien physique vers le brut ; courbe sRGB supposée non déclarée | mineur | **Corrigé** : `falaise_ff1.sh` recommande une copie et avertit ; `falaise_ff1_codes.sh` copie 300 images et les supprime ; courbe sRGB déclarée au §4.1 et au §8 |
