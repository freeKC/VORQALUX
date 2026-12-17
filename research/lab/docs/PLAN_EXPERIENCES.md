# VORQALUX Optical Lab : plan d'expériences de la séance 1

Ce plan fixe les questions de la première séance de mesures physiques du labo, dans l'ordre, et la
campagne qui répond à chacune. La marche à suivre pas à pas est dans `PROCEDURE.md`.

> État au 2026-12-02 : **rien de physique n'a encore été mesuré par le labo.** Les campagnes et
> les outils de ce plan ont été répétés **en simulation** (`vqlab simulate`, canal `vq-sim`) :
> chaque chiffre de simulation est étiqueté SIMULATION. Les prédictions sont des CALCULS à partir
> du modèle de `RESONANCE.md`, avec des paramètres SUPPOSÉS indiqués à chaque fois.

Nature des chiffres : **MESURÉ** (matériel réel, commande citée), **SIMULATION** (`vq-sim`),
**CALCULÉ** (formule ou énumération exacte d'un modèle), **SUPPOSÉ** (paramètre non mesuré).

## 0. Principes communs

- **Sans canal de retour.** Chaque image porte son identité (en-têtes, règles temporelles) ;
  l'analyse recalcule la vérité terrain depuis le seul fichier de campagne. Le pilotage par adb et
  le journal de `lab-tx` sont un banc de mesure, jamais une entrée du protocole.
- **Fichiers.** Campagnes : `research/lab/campaigns/seance1/*.json`, générées (déterministe) par
  `research/lab/tools/seance1/gen_campaigns.py`, qui écrit aussi le plan des étapes `plan.tsv`
  (`--check` vérifie qu'ils sont à jour). Enchaînement : `research/lab/tools/lab-run.sh --step <étape>`.
  Critères de validité : `research/lab/tools/seance1/check_run.py`. Prédictions de la question (c) :
  `research/lab/tools/seance1/predict_temps.py`. Bilan (e) : `research/lab/tools/seance1/bilan.py`.
- **Prise de vue.** Téléphone en **paysage** (règles temporelles verticales, FORMAT.md §4.2),
  **sur un support fixe** (les paires 4K / 1080p doivent être filmées de la même position),
  caméra arrière principale, NR, accentuation, correction de distorsion, OIS et stabilisation
  **désactivées** (défauts de l'application), pose et ISO **manuels** confirmés
  (`settings_confirmed`), mise au point verrouillée puis **fixée** en dioptries après le réglage.
- **Pose de séance : 8 ms**, ISO déduit de l'exposition automatique à l'étape de réglage puis
  figé. Raison (CALCULÉ, RESONANCE.md §2.2 avec τ = 2 ms SUPPOSÉ) : à 15 états/s et 30 i/s, toute
  rangée a au moins une pose propre quelle que soit la phase tant que E ≤ T_s − T_c − τ = 31,3 ms ;
  8 ms laisse la marge pour τ et pour un état entier lu dans une seule image (E + R_zone, §(c)).
  Les étapes de la question (c) font varier la pose (4, 8, 12 ms) à pose × ISO constant.
- **Cadence d'états « sûre »** des questions (a), (b), (d) : tenue 8 à 120 Hz (15,00 états/s) et
  tenue 5 à 74,97 Hz (14,99 états/s) : deux images par état à 30 i/s, jamais f_états ≥ f_caméra
  (RESONANCE.md §5.2) ; la photométrie prend 12 et 8 (≈ 10 états/s, trois images par état).
- **Écrans.** A : 3200 × 2000 à 120 Hz (ordonnancé à 120,00 Hz) ; B : 1920 × 1080 à 74,973 Hz,
  ordonnancé par `lab-tx` à **74,97 Hz** (fréquence exacte arrondie au centième, écrite dans les
  en-têtes, EMETTEUR.md §4) : les campagnes B portent `refresh_hz = 74,97` et l'analyse reçoit
  toujours `--screen` et `--refresh` explicites.

### 0.1 Géométrie attendue (CALCULÉ, cadrage SUPPOSÉ à 90 % de la dimension limitante)

L'écran A (16:10) est limité par la hauteur de l'image 16:9, l'écran B par la largeur.

| Écran, capture | px capteur par px écran | cellule 1 / 2 / 3 / 4 / 8 px | bande de règle (≥ 1,5 exigé) | module M (en-têtes) |
|---|---|---|---|---|
| A, 1920 × 1080 | 0,49 | 0,49 / 0,97 / 1,46 / 1,94 / 3,9 | 13 px → 6,3 | 20 px → 9,7 |
| A, 3840 × 2160 | 0,97 | 0,97 / 1,94 / 2,9 / 3,9 / 7,8 | 13 px → 12,6 | 20 px → 19 |
| B, 1920 × 1080 | 0,90 | 0,9 / 1,8 / 2,7 / 3,6 / 7,2 | 6 px → 5,4 | 10 px → 9 |
| B, 3840 × 2160 | 1,80 | 1,8 / 3,6 / 5,4 / 7,2 / 14,4 | 6 px → 10,8 | 10 px → 18 |

Zones de données : A 2 800 × 1 600 px (4,48 Mpx), B 1 720 × 880 px (1,51 Mpx). L'échelle réelle
est mesurée à chaque étape (`frames.csv` → `scale`, résumé dans `check.txt`).

### 0.2 Budget (CALCULÉ : images × octets par image ; `plan.tsv`)

Une étape = une rafale d'un tour de campagne + 1 s (la rafale commence n'importe où dans la
boucle), images = ⌈secondes × cadence⌉ + 2 (règle de budget de l'application,
CAPTURE_ANDROID.md §5). 1920 × 1080 : 1,98 Mio par image (2,97 avec chroma) ; 3840 × 2160 :
7,91 Mio.

| Priorité | Étapes | Une rafale par étape | Palier de la séance 1 (`repetitions_s1`) | Cible 80 % (`repetitions`) | Capture cumulée (une / séance 1 / cible) |
|---|---|---|---|---|---|
| 1 (cœur, écran A) | A-reglage, A-a1, A-a2, A-b1, A-b2, A-c1, A-c3, A-d1, A-d3, A-m1, A-m5, A-m3, A-m6, A-m7 | 16,69 Gio | 46 rafales, 47,64 Gio | 105 rafales, 106,92 Gio | 159 s / 555 s / 1 287 s |
| 2 (écran A, si temps et disque) | A-c2, A-c4, A-c5, A-d2, A-d4, A-d5, A-d6, A-m2, A-m4 | 11,51 Gio | 11 rafales, 12,95 Gio | 13 rafales, 18,73 Gio | 109 s / 134 s / 158 s |
| 3 (écran B, et A-d7) | A-d7, B-reglage, B-a1, B-b1, B-b2, B-c1, B-c3, B-d1, B-d2, B-d3, B-m1, B-m5, B-m3, B-m6, B-m7, B-m2, B-m4 | 22,37 Gio | 51 rafales, 54,76 Gio | 112 rafales, 119,82 Gio | 196 s / 617 s / 1 374 s |

Répétitions de la campagne dédiée (MODULATIONS.md §6.1, **amendement 5** : puissance de 80 % dans
le cas le moins favorable, + 20 % de marge ; écran B repris de A par analogie, B n'a pas été
simulé) :

| Étape | Résolution | Cible 80 % | Palier séance 1 | Puissance au palier (paire d'origine, modèle tout ou rien, CALCUL) |
|---|---|---|---|---|
| A-m1 | ÷1 | 8 | 8 | 0,92 (P1 devant en simulation) |
| A-m5 | ÷1,5 | 33 | 3 | 0,08 |
| A-m3 | ÷2 | 32 | 3 | 0,08 |
| A-m6 | ÷3 | 22 | 22 | 0,96 (témoin devant en simulation) |
| A-m7 | ÷4 | 1 | 1 | 0 (écart hors d'atteinte ; complétude de R) |
| A-m2 (inverse ÷1) | - | 3 | 1 | contrôle de dérive (dérive forte seulement) |
| A-m4 (inverse ÷2) | - | 3 | 3 | idem |

Cible : 96 rafales directes (95,6 Gio), palier : 37 (36,3 Gio), plus l'ordre inverse (4 rafales,
5,1 Gio au palier). L'amendement 3 annonçait 3 / 15 / 11 / 14 rafales (51 dans le texte, en fait
43) : c'étaient des seuils à ≈ 50 % de puissance, et le « palier minimal » de 3 rafales par taille
ne décidait pas ÷1 (puissance 0,45).
(Le 2026-12-02, avant l'ajout des témoins `binary_mix` et des étapes A-d5 à A-d7 : 11,18, 6,12 et
12,97 Gio pour une rafale par étape ; le 2026-12-03 avant la campagne dédiée : 12,96, 6,43 et
13,18 Gio ; avant l'amendement 5 : 16,51, 11,69 et 22,19 Gio.)

**Ni le palier (47,6 Gio en priorité 1) ni la cible ne tiennent sur D:** (≈ 37 Gio libres le
2026-12-03 à 6 h 40, 31 à 35 Gio entre 7 h 30 et 8 h, `df -h /d`) **si les jeux sont gardés sur
D: jusqu'à la fin**, et le verdict à codes souples exige `vqlab codes` sur chaque rafale (≈ 6 à
9 min par rafale en local, SIMULATION, PROCEDURE.md §8.2). Mode de traitement (PROCEDURE.md §0) :

- **(B), PAR DÉFAUT** (décision du 2026-12-03, directive de rejeu) : jeux bruts CONSERVÉS sur la
  machine de calcul (ai1). `lab-run.sh --offload` décharge chaque étape juste après son analyse
  locale et son contrôle, l'émetteur arrêté (copie, taille et SHA-256 vérifiés des deux côtés,
  `offload.json`, puis seulement suppression locale du brut) ; `vqlab codes` tourne sur la machine
  de calcul (`research/lab/tools/remote/vqremote.sh codes`) après coup ou en parallèle de la séance.
  Chiffres du mode B (2026-12-03) :

  | Grandeur | Valeur | Nature |
  |---|---|---|
  | Débit de déchargement (fichier aléatoire de 2,89 Gio, `vqremote.sh offload`) | 77 à 123 Mio/s pour la copie (trois passages ; `scp` seul : 149 Mio/s) ; 41,7 s de bout en bout (empreinte locale 4,1 s, copie 29,7 s, vérifications ≈ 5 s) | TEST |
  | Rapatriement (`fetch-raw`, même fichier) | 24,9 à 37,3 s (≈ 80 à 120 Mio/s), SHA-256 identique à l'original | TEST |
  | Déchargement d'une rafale 4K (2,89 Gio) | ≈ 40 à 55 s | CALCUL d'après le TEST |
  | Déchargement de la série du palier (41 rafales A-m*, 41,4 Gio) | ≈ 12 à 16 min au total (copie 5,7 à 9,2 min + empreintes et vérifications ≈ 2 min + ≈ 6 s de connexions par rafale) | CALCUL |
  | Déchargement du palier de la priorité 1 (46 rafales, 47,6 Gio) | ≈ 14 à 18 min | CALCUL |
  | Série du palier, mode B (capture, analyse locale sans codes, déchargement) | ≈ 1 h 40 à 2 h 50 | CALCUL (capture : CALCUL ; analyse : SIMULATION §8.2 ; déchargement : TEST) |
  | Espace local occupé au plus, à un instant donné | une rafale (≤ 2,98 Gio) + rapports (≈ 8 Mio par étape, < 0,5 Gio pour la séance) ; `lab-run.sh` exige en plus 2 Gio de marge : ≈ 5 Gio libres suffisent tant que les déchargements réussissent | CALCUL |
  | Espace distant | 47,6 Gio (palier priorité 1), 60,6 Gio (1 + 2), 106,9 Gio (cible) ; ≈ 300 Go libres sur la machine de calcul le 2026-12-03 | CALCUL |
  | `vqlab codes` sur la machine de calcul, 2 fils en `nice 19` (machine occupée par un autre test) | 54 min 27 s pour une rafale 720p (A-m6), soit ≈ 37 h pour les 41 rafales du palier | TEST sur données SIMULÉES ; total : CALCUL |
  | `vqlab codes` sur la machine de calcul libre (8 fils, 11 h 18 → 11 h 38) | 19 min 40 s pour la même rafale A-m6 (résultats identiques à ceux sur 2 fils), soit ≈ 13 h 30 pour les 41 rafales du palier : plusieurs nuits, ou en parallèle des séances suivantes | TEST sur données SIMULÉES ; total : CALCUL |

- (A) **sur décision explicite seulement** : `lab-run.sh --codes --drop-raw` pendant la séance :
  codes juste après l'analyse, puis DESTRUCTION du `luma.raw` (une seule rafale sur le disque à
  la fois ; rejeu d'autres décodeurs impossible ; + 6 à 9 min par rafale, la série du palier passe
  de ≈ 1 h 30–2 h 30 à ≈ 5 h 30–8 h 40).
- (C) inchangé : libérer au moins 15 Gio de plus sur D: et lancer les codes en local après la
  séance (≈ 4 à 6 h pour le palier).

- **Téléphone** (≈ 30 Gio libres, plafond de l'application 8 Gio par défaut) : une seule rafale
  y réside à la fois (≤ 2,98 Gio), supprimée après rapatriement vérifié (`lab-run.sh`). Une
  rafale 4K de 377 images (2,91 Gio) dépasse la réserve de tampons (≤ 1,5 Gio) : elle exige
  ≈ 237 Mio/s d'écriture soutenue (7,91 Mio × 30 i/s), à vérifier par `BENCH` avant la séance
  (PROCEDURE.md §1) ; sinon, raccourcir les étapes 4K (`--frames`).
- **PC** : tout est conservé pour le rejeu ; en mode B sur la machine de calcul (brut) et sur le PC
  (rapports, `offload.json`, codes rapatriés). **D: n'avait que 14 Go libres** le 2026-12-02 à
  21 h 18 (`df -h /d`) : en mode B, une rafale + 2 Gio de marge suffisent à chaque étape ; en mode
  C, libérer de la place avant la séance (PROCEDURE.md §0).
- **Durée** (SIMULATION pour l'analyse, CALCULÉ pour la capture) : une étape 1080p ≈ 1 à 3 min
  (≈ 30 s de plein écran et de capture, rapatriement, analyse 4 à 60 s), une étape 4K ≈ 3 à 6 min
  (analyse 33 à 128 s en répétition, rapatriement USB non mesuré) : PROCEDURE.md §8 ; `vqlab
  codes` ajoute 6 à 9 min par rafale en local (§8.2, dates des fichiers de la répétition simulée).
  Série multi-récepteurs : palier (41 rafales avec l'ordre inverse) ≈ 1 h 25 à 2 h 30 sans codes
  ni déchargement, ≈ 1 h 40 à 2 h 50 en mode B (déchargement compris, codes sur la machine de
  calcul hors séance), ≈ 5 h 30 à 8 h 40 en mode A (`--codes`) ; cible (102 rafales) ≈ 3 h à
  5 h 40 sans codes (+ ≈ 30 à 40 min de déchargement en mode B, CALCUL), 13 à 21 h avec :
  plusieurs séances. L'utilisateur n'a à tenir l'immobilité que pendant les captures.

## 1. Questions, dans l'ordre

### (a) Photométrie : `photometrie_ecranA.json`, `photometrie_ecranB.json`

**Questions.** Courbe de transfert code émis → valeur caméra ; bruit par niveau ; nombre de
niveaux discernables ; uniformité (vignettage, reflets) ; réponse des canaux R, V, B ; effet du
HDR actif ou inactif sur l'écran A.

**Campagne** (tenue 12 à 120 Hz / 8 à 74,97 Hz, ≈ 10 états/s, tour 10,1 s / 10,8 s) :
aplats de 33 codes sRGB équidistants (courbe fine) et de 17 luminances linéaires (bruit par
niveau), aplats de 9 niveaux en R, V, B seuls, PAM-4/8/16 en cellules de 8 px et PAM-16 en
16 px (matrices de confusion : preuve directe des niveaux discernables, sans interférence entre
cellules à 16 px).

**Étapes.** A-reglage (2 s : verrouillage, cadrage, ISO de séance), A-a1 (HDR tel qu'il est,
actif le 2026-12-02), A-a2 (HDR inactif, **mêmes** pose, ISO et mise au point : seul l'écran
change), B-a1. Capture 1920 × 1080 **avec chroma**.

**Lecture.** `report.json` → `calibration` des aplats (`mean`, `noise_std`,
`temporal_std_of_bin_means`, `uniformity_min_over_max`, `bin_means`), `ramp.csv`,
`transfer.csv`, `confusion.csv`, `conditions.csv` → `discernible_levels`, `mi_bits` des PAM
(METRIQUES.md §4, §6).

**Décisions.** (1) Écrêtage : Y caméra du blanc < 250 (sinon ISO ÷ 2 et refaire). (2) État HDR
retenu pour la suite de la séance : celui qui donne le plus d'information à `pam16-c16` (à
égalité, le plus de niveaux discernables sur `aplats-17-lin`) : le choix est noté dans le
rapport ; les étapes suivantes gardent ce réglage. (3) Nombre de niveaux à essayer ensuite : la
plus grande puissance de deux L telle que la matrice de confusion de PAM-L en 16 px soit
diagonale à mieux que 10⁻³ ; N discernables (formule à 3 σ) en est une estimation, la confusion
la preuve.

**Ce que (a) ne dit pas.** Le comportement à petite cellule (interférences : question (b)) ;
la luminance absolue (pas de photomètre) ; la stabilité thermique au-delà de la séance.

### (b) Densité : `densite_ecranA.json`, `densite_ecranB.json`

**Questions.** Taux d'erreur et information par cellule en fonction de la taille de cellule, pour
le binaire dense et le PAM-4/8/16 non codés, sur les écrans A et B, en capture 1920 × 1080 et
3840 × 2160 ; réponse en contraste (damiers, mire) selon la taille de cellule et le nombre de
pixels capteur par cellule ; cartes d'erreur.

**Campagne** (tenue 8 / 5, 15 états/s, tour 11,5 s / 11,8 s) : aplats de 9 niveaux, échelon
temporel en tenue 2 (bandes de mélange : lecture de l'obturateur dans CE mode de capture), damiers
1, 2, 3, 4, 6, 8 px, mire de fréquences, binaire 1, 2, 3, 4, 6, 8 px, PAM-4 2, 3, 4, 6, 8 px,
PAM-8 3, 4, 6, 8 px, PAM-16 4, 6, 8 px, 6 états par condition de données (sur l'écran A, de
0,41 million de symboles affichés par tour pour les cellules de 8 px à 26,5 millions pour le
binaire 1 px).

**Étapes.** A-b1 (3840 × 2160) puis A-b2 (1920 × 1080) **sans bouger le téléphone** ; B-b1, B-b2.
`lab-run.sh` rejoue aussi A-b1 réduit ÷ 2 (`vqlab multires --factors 2`).

**Lecture.** `conditions.csv` : `ser`, `ber`, `mi_bits` (information par cellule = `mi_bits` ×
symboles par cellule), `information_bit_s`, `brut_affiche_bit_s`, `brut_recu_correct_bit_s` ;
`error_map.csv` ; `calibration` des damiers (`contrast_mean`, `threshold_error_rate_blind` et
`_oracle`) et de la mire (contraste par orientation et largeur) ; `frames.csv` → `scale`.

**Décisions.** (1) Densité utile de chaque famille : la taille de cellule qui maximise
`information_bit_s` (borne de capacité sans code), et la plus petite taille où `ber` < 10⁻² (au-delà,
un RS en décision dure ne suffit plus en moyenne : RS(255,191) corrige 12,5 % d'octets faux, soit
≈ 1,6 % de bits faux indépendants). (2) Gain de la capture 4K : rapport des `information_bit_s`
4K / 1080p au meilleur point. (3) Validité du rejeu réduit : `multires/x2` de A-b1 comparé à
A-b2 (information et SER par condition, ± 10 % exigés, MODULATIONS.md §5) : tant que l'écart
dépasse 10 %, les rejeux réduits restent « non validés ».

### (c) Temps : `temps_ecranA.json`, `temps_ecranB.json`

**Questions.** Cadences d'états exploitables à 30 et 60 i/s selon la pose ; temps de lecture de
l'obturateur déroulant mesuré par les règles temporelles (et comparé au `rolling_shutter_skew_ns`
rapporté par Camera2) ; temps de réponse de la dalle ; vérification des prédictions de
`RESONANCE.md` (§2.2, §5) ; absence de pertes périodiques dues à une résonance capture /
affichage / émetteur.

**Campagne A** (tour 9,9 s) : échelons de 16 px en tenues 1, 2, 4 (120, 60, 30 états/s), puis
binaire 6 px (résolu sans erreur spatiale en 1080p : 2,9 px capteur par cellule) en tenues 2, 3,
4, 5, 6, 8, 12 (60 à 10 états/s), 1,2 s chacune. **Campagne B** (tour 8,1 s) : échelons tenues
1, 2, binaire 4 px en tenues 2, 3, 4, 5, 6, 8 (37,5 à 9,4 états/s).

**Étapes.** Sur l'écran A, le rapport 120 Hz / 30 i/s est rationnel : la phase est figée et une
rafale ne voit qu'une phase. Les étapes A-c1 à A-c4 imposent donc une **durée d'image désaccordée**
(`frame_duration_ns`, mode manuel) qui balaye toutes les phases : 34,0 ms (29,41 i/s, glissement
de 0,67 ms par image) et 16,9 ms (59,17 i/s, 0,23 ms par image). A-c5 filme à 30,00 i/s nominal
(phase figée, cas d'usage réel) pour la comparer à la moyenne sur la phase. L'écran B (74,97 Hz)
balaye la phase de lui-même : B-c1, B-c3 à 30 et 60 i/s nominaux.

| Étape | Cadence | Pose | Priorité |
|---|---|---|---|
| A-c1 | 29,41 i/s (34,0 ms) | 4 ms | 1 |
| A-c3 | 59,17 i/s (16,9 ms) | 4 ms | 1 |
| A-c2 | 29,41 i/s | 12 ms | 2 |
| A-c4 | 59,17 i/s | 8 ms | 2 |
| A-c5 | 30,00 i/s nominal | 4 ms | 2 |
| B-c1, B-c3 | 30 et 60 i/s nominaux | 4 ms | 3 |

L'ISO de chaque étape est ajusté pour conserver pose × ISO (luminance caméra constante).

**Lecture.** `conditions.csv` : `fraction_states_clean` (états dont une même image contient
≥ 99 % des symboles), `clean_row_fraction`, `brut_recu_correct_bit_s` (bits justes par seconde
même quand aucun état n'est entier dans une image) ; `step_rows.csv` des échelons (pureté et
valeur mesurée par rangée et ligne capteur : pente des bandes de mélange = lecture de
l'obturateur ; forme de la transition = réponse de la dalle) ; `frames.csv` (horodatages, états
vus : série des pertes, périodicités) ; `tx_log.jsonl` / `tx_bilan.json` de `lab-tx`
(présentations en retard, états prolongés, compteurs DXGI) ; puis
`predict_temps.py <étape>` qui écrit `predict_temps.csv` (mesuré contre prédit).

**Prédictions à vérifier** (CALCULÉ par `predict_temps.py --plan <étape> --tau-ms 0,2`, modèle de
RESONANCE.md §2.2 ; SUPPOSÉS : skew 6,54 ms sur toute l'image 1080p, valeur rapportée par
Camera2 à l'essai 2, échelle 0,486, τ ∈ {0 ; 2} ms, balayage de la dalle ignoré). « Rangée » :
part des poses propres d'une rangée (pureté ≥ 0,95) ; « état » : part des états dont une même
image lit toute la zone de données proprement (pose effective E + R_zone, R_zone = 4,71 ms).

| Condition (A) | états/s | A-c1 rangée | A-c1 état | A-c3 rangée | A-c3 état | A-c2 (12 ms) état | A-c4 (8 ms) état |
|---|---|---|---|---|---|---|---|
| bin-c6-h2 | 60 | 0,784 / 0,747 | 0,234 / 0,175 | 0,784 / 0,743 | 0,469 / 0,349 | 0 / 0 | 0,236 / 0,116 |
| bin-c6-h3 | 40 | 0,856 / 0,831 | 0,479 / 0,420 | 0,860 / 0,828 | 0,965 / 0,846 | 0,244 / 0,185 | 0,729 / 0,610 |
| bin-c6-h4 | 30 | 0,892 / 0,874 | 0,724 / 0,665 | 0,892 / 0,872 | 1 / 1 | 0,489 / 0,430 | 1 / 1 |
| bin-c6-h5 | 24 | 0,912 / 0,896 | 0,971 / 0,912 | 0,915 / 0,898 | 1 / 1 | 0,736 / 0,677 | 1 / 1 |
| bin-c6-h6 | 20 | 0,928 / 0,916 | 1 / 1 | 0,929 / 0,913 | 1 / 1 | 0,979 / 0,920 | 1 / 1 |
| bin-c6-h8 | 15 | 0,946 / 0,937 | 1 / 1 | 0,946 / 0,935 | 1 / 1 | 1 / 1 | 1 / 1 |
| bin-c6-h12 | 10 | 0,964 / 0,958 | 1 / 1 | 0,964 / 0,957 | 1 / 1 | 1 / 1 | 1 / 1 |

(valeurs « τ = 0 / τ = 2 ms »). Écran B (échelle 0,9 SUPPOSÉE) : à 30 i/s, état entier
0,534 / 0,476 à 37,5 états/s, 0,935 / 0,876 à 25 états/s, 1 à partir de 18,7 états/s ; à 60 i/s,
1 / 0,952 dès 37,5 états/s.

Validation de l'outil (SIMULATION) : sur un canal `vq-sim` contrôlé (canal `typical` sans temps de
réponse, sans rotation ni perte d'image, lecture 20 ms ; jeu
`D:/dev/VORQALUX/work/lab/seance1_repetition/sim_ctrl/A-c1`), mesuré contre prédit à τ = 0 :
rangées 0,799 / 0,800 (60 états/s), 0,859 / 0,880 (40), 0,878 / 0,900 (30), 0,912 / 0,912 (24),
0,934 / 0,960 (20) ; états entiers 0 / 0, 0,227 / 0,206, 0,472 / 0,451, 0,690 / 0,707,
0,917 / 0,941, 1 / 1. Sur le canal `typical` (temps de réponse de 3 ms modélisé par `vq-sim`,
rotation 2°, pertes), les rangées propres mesurées tombent bien sous le modèle à rampe linéaire
τ = 3 ms (0,37 contre 0,72 à 60 états/s, 0,80 contre 0,93 à 15 états/s) : une réponse non
linéaire (traîne) contamine au-delà de τ. **Conséquence pour la séance** : mesurer la forme de la
transition sur `step_rows.csv` avant d'ajuster τ ; un τ « linéaire » ajusté sur les seules
fractions serait faux.

**Décisions.** (1) f_états,max(30 i/s) et f_états,max(60 i/s) : plus grande cadence dont
`fraction_states_clean` ≥ 0,99 à la pose retenue (lecture en une image) ; et plus grande cadence
dont `brut_recu_correct_bit_s` croît encore (lecture par rangées sur plusieurs images, que
l'analyse ne combine pas encore). (2) Modèle : écart |mesuré − prédit| ≤ 0,05 → modèle validé
(τ, R_zone retenus) ; sinon, chercher la cause (balayage de la dalle, rotation, réponse non
linéaire) avant toute conclusion. (3) Résonance : A-c5 (phase figée) contre A-c1 (moyenne sur la
phase) : un écart supérieur à 0,05 sur une condition dit qu'une phase défavorable existe à cette
cadence ; les pertes dans `frames.csv` doivent être apériodiques une fois la règle E ≤ T_s − T_c − τ
respectée ; toute prolongation d'état par `lab-tx` est confrontée aux sauts vus par la caméra
(RESONANCE.md RZ-3). Aucun mécanisme de réparation n'est envisagé avant cette vérification.

### (d) Modulations : `modulations_ecran{A,B}.json` et `_inverse` ; verdict multi-récepteurs : `multirecepteurs_ecran{A,B}.json` et `_inverse`

**Questions.** P1 Haar récursif contre binaire dense contre PAM classique, sur le même matériel,
le même jeu de captures, les mêmes cellules et la même cadence ; débit utile final ; compatibilité
avec plusieurs résolutions de réception : une émission P1 sert-elle mieux plusieurs résolutions
simultanées qu'un **simple multiplexage spatial** de cellules binaires de tailles différentes
(témoin `binary_mix`, MODULATIONS.md §1.5) ? Le labo doit pouvoir montrer que les ondelettes
perdent.

**Campagne** (tenue 8 / 5, 15 états/s, 6 états par condition, tour 11,8 s, 28 conditions de
données) : aplats ; non codées `bin-c1`, `bin-c2`, `bin-c4`, `pam4-c2`, `pam4-c4`, `pam8-c4`,
`p0-c2`, `p1d2-c1` (défaut et « forts »), `p1d2-c2`, `p1d3-c1` (défaut et « fins »), témoins
`mix248-prop`, `mix1248-prop` ; codées RS(255,191) + CRC32C `bin-c2/c3/c4/c8-rs`,
`pam4-c4-rs`, `p0-c2-rs`, `p1d2-c1/c2-rs`, `p1d3-c1-rs`, `p1d3-c1-fins-rs`, `mix248-prop-rs`,
`mix248-equi-rs`, `mix1248-prop-rs`, `mix248-prop-b-rs` (témoin aux niveaux de la couche B de
P1, codes 149 / 218 : paire à excursion appariée de l'amendement 2 de MODULATIONS.md §6.1, qui a
pris la place de `mix248-equi` non codée le 2026-12-03) : les meilleurs points de chaque famille en simulation
(MODULATIONS.md §8.6) et les témoins appariés à `p1d2-c2` (cellules de 2, 4, 8 px) et à
`p1d3-c1` (1, 2, 4, 8 px), de même granule de 8 px donc de mêmes pilotes, avec des parts de
surface fixées AVANT tout résultat (« prop » : mêmes rapports de bits entre classes que P1 ;
« equi » : même nombre de bits par classe ; MODULATIONS.md §6.1). Budget : une rafale 4K d'un
tour + 1 s doit rester sous 3 Gio (386 images, 2,98 Gio) et le tour sous 13 s, ce qui borne la
campagne à 28 conditions de 0,4 s ; pour faire place aux six conditions témoins, ont été retirées
les cinq conditions les moins informatives d'après les simulations du 2026-12-02 : `pam4-c2-rs`
(0 bloc vérifié aux six résolutions simulées), `p0-c1-rs` (dominée partout sauf une égalité en
4K ; P0 n'est qu'une référence), `pam4-c3` (entre `pam4-c2` et `pam4-c4`), `bin-c3` et `p0-c1`
non codées (l'information du binaire 3 px est mesurée par `bin-c3-rs` ; P0 reste à 2 px, codé et
non codé). Règles d'équité de MODULATIONS.md §6 et §6.1 respectées par construction : même zone,
même tenue, même treillis de pilotes, même code, mêmes options d'analyse ; l'ordre inverse sépare
une dérive lente de la modulation.

**Étapes de la campagne générale.** Même position du téléphone pour toutes les étapes (d) (ne
pas y toucher) : A-d1 (3840 × 2160, ÷1) et A-d3 (1920 × 1080, ÷2) en priorité 1 ; A-d5
(2560 × 1440, ÷1,5), A-d6 (1280 × 720, ÷3), A-d2 et A-d4 (ordre inverse, 4K et 1080p) en
priorité 2 ; A-d7 (960 × 540, ÷4) en priorité 3 ; B-d1, B-d2, B-d3. Volumes (CALCULÉ,
`plan.tsv`) : 2,98 / 1,33 / 0,75 / 0,33 / 0,19 Gio. **Reclassement du 2026-12-03** (amendement 3
de MODULATIONS.md §6.1) : A-d5, A-d6 (1 → 2) et A-d7 (2 → 3) n'avaient été ajoutées que pour le
verdict multi-récepteurs, que la campagne dédiée ci-dessous sert avec 19 états par condition au
lieu de 6 ; elles restent pour la lecture par famille (PAM, P0, `bin-c2/c3-rs` aux tailles ÷1,5,
÷3, ÷4). `lab-run.sh` rejoue par défaut A-d1 et A-d3 réduits ÷1,5 et ÷2, et A-d2 ÷2 (recalage du
rejeu contre A-d3/A-d4) : ces rejeux de **remplacement** d'une taille non annoncée sont publiés
mais **exclus de tout verdict** (non validés sur `utile_final`, MODULATIONS.md §5, §8.3 et §6.1
« Sources ») ; le verdict de la campagne générale (`--etapes d`) exige lui aussi un point direct à
chaque résolution de R (amendement 5) : sans A-d5, A-d6, A-d7, ses paires sortent « incomplet ».

**Verdict multi-récepteurs : campagne dédiée `multirecepteurs_ecranA.json` (et `_inverse`).**
Les seules émissions des paires de MODULATIONS.md §6.1 et leurs références (`p1d2-c2-rs`,
`mix248-prop-rs`, `mix248-equi-rs`, `mix248-prop-b-rs`, `p1d3-c1-rs`, `p1d3-c1-fins-rs`,
`mix1248-prop-rs`, `bin-c4-rs`, `bin-c8-rs`), paramètres identiques à `modulations_ecranA.json`,
**19 états par condition** (tour 11,4 s, rafale 4K 374 images, 2,89 Gio). Raison (amendement 3) :
avec l'intervalle conservateur par états, 6 états ne rendent significatif presque aucun écart
simulé ; la puissance vient du nombre d'états, donc des **répétitions** de chaque étape
(`lab-run.sh --step A-m5 --rep N`, N = 1, 2, …), cumulées par `multirecepteurs.py` (chaque état
de chaque répétition est une grappe).

| Étape | Capture | Rôle | Priorité | Rafales : palier séance 1 / cible 80 % | Volume par rafale ; palier / cible |
|---|---|---|---|---|---|
| A-m1 | 3840 × 2160 | ÷1 | 1 | 8 / 8 | 2,89 ; 23,12 / 23,12 Gio |
| A-m5 | 2560 × 1440 | ÷1,5 | 1 | 3 / 33 | 1,28 ; 3,84 / 42,24 Gio |
| A-m3 | 1920 × 1080 | ÷2 | 1 | 3 / 32 | 0,72 ; 2,16 / 23,04 Gio |
| A-m6 | 1280 × 720 | ÷3 | 1 | 22 / 22 | 0,32 ; 7,04 / 7,04 Gio |
| A-m7 | 960 × 540 | ÷4 (exigée sauf si `probe.json` n'annonce pas 960 × 540) | 1 | 1 / 1 | 0,18 Gio |
| A-m2 | 3840 × 2160, ordre inverse | dérive à ÷1 | 2 | 1 / 3 | 2,89 ; 2,89 / 8,67 Gio |
| A-m4 | 1920 × 1080, ordre inverse | dérive à ÷2 | 2 | 3 / 3 | 0,72 ; 2,16 / 2,16 Gio |

Chaque répétition N ≥ 2 filme la variante `repetitions/multirecepteurs_ecranA_rNN.json` (mêmes
conditions, autre graine : autres données affichées ; `lab-run.sh --rep N` la choisit). Puissance
(CALCUL, MODULATIONS.md §6.1, amendement 5, à partir des fractions SIMULÉES des §8.7 et §8.8,
paire d'origine `p1d2-c2-rs` / `mix248-prop-rs`) : la **cible** donne ≥ 80 % de chances, dans le
cas le moins favorable, que l'écart simulé soit significatif à chaque résolution ÷1 à ÷3 ; elle
ne tient pas dans une séance (96 rafales directes, 95,6 Gio). Le **palier de la séance 1** vise
les deux résolutions qui suffisent à établir le compromis simulé (P1 devant à ÷1, puissance 0,92 ;
témoin devant à ÷3, 0,96) et ne fait que 3 rafales à ÷1,5 et ÷2 (puissance 0,08 : ces écarts ne
seront pas tranchés) et 1 à ÷4 (exigée pour la complétude). Les paires D3 (`p1d3-c1-rs`,
`p1d3-c1-fins-rs`) exigeraient 64 à 117 rafales par résolution (`p1d3-c1-fins-rs` : 18 à ÷1) :
leur verdict restera « non tranché : puissance insuffisante » sauf écart physique bien plus grand
que simulé. **Ordre** : enchaîner des TOURS de répétitions (A-m1, A-m5, A-m3, A-m6, A-m7, puis
A-m1 r2, A-m5 r2, A-m3 r2, A-m6 r2, …) plutôt que toutes les répétitions d'une taille à la suite,
pour qu'une dérive lente pèse également sur toutes les tailles ; A-m7 s'arrête à 1, A-m5 et A-m3 à
3, A-m1 à 8, A-m6 continue seule jusqu'à 22 ; A-m2 et A-m4 au milieu de la série. **Durée**
(CALCULÉ, SIMULATION pour l'analyse et les codes) : ≈ 1 min 30 à 3 min par rafale 1080p / 720p /
1440p / 540p (capture, rapatriement, analyse), 4 à 6 min en 4K, + 6 à 9 min de `vqlab codes` par
rafale ; palier (41 rafales avec l'ordre inverse) : ≈ 1 h 25 à 2 h 30 sans codes, ≈ 5 h 30 à
8 h 40 avec `--codes`, ≈ 1 h 40 à 2 h 50 en mode B (déchargement vérifié vers la machine de
calcul compris, codes sur la machine de calcul). Mode de traitement des jeux : §0.2 ; mode B par
défaut, mode A (brut détruit) sur décision explicite seulement. Une taille refusée par l'application, sautée ou entièrement
en ÉCHEC : **toutes les paires sortent « incomplet »** (amendement 5), sauf si `probe.json`
n'annonce pas cette taille (elle sort alors de R, mention dans le verdict) ; le rejeu ÷1,5 ou ÷2
de la première répétition de A-m1 / A-m3 est publié, hors verdict.

**Lecture.** `conditions.csv` (`utile_final_octet_s`, `blocks_unique_verified`,
`verified_fraction_ci95_*` par blocs et `verified_fraction_cluster_ci95_*`, `state_clusters`,
`n_eff` par grappes d'états, `information_bit_s`, `nouveaux`, `doublons`), `stages.csv` (par
étage Haar et par classe de témoin : SER, gain, RSB ; même échelle en pixels écran : E1 de
`p1d2-c2` et classe `4px` de `mix248-*` ; contrôle du témoin contre le binaire simple de même
taille, `bin-c2`, `bin-c4`, `bin-c8-rs`), `multires/multires.csv`. Puis :

```sh
python -I -X utf8 research/lab/tools/seance1/multirecepteurs.py $VQLAB_SESSION    # → bilan/multirecepteurs.md et .csv
```

qui lit les étapes de la campagne dédiée A-m1, A-m5, A-m3, A-m6, A-m7 et toutes leurs
répétitions (à défaut, celles de la campagne générale A-d1, A-d5, A-d3, A-d6, A-d7 ; `--etapes
m,d` cumule les deux), les rejeux de remplacement (publiés, hors verdict) et l'ordre inverse
A-m2, A-m4 (A-d2, A-d4 ; contrôle de dérive, à ÷1 et ÷2 seulement), tabule `utile_final` cumulé
avec son intervalle **conservateur par états** (amendement 3 ; celui de Kish de l'amendement 1 est
publié à côté, signalé non conservateur), calcule la frontière prudente et écrit le verdict de
chaque variante P1 contre ses témoins appariés (« suspendu » si une émission dérive d'un ordre à
l'autre, « incomplet » si un point manque ou si une résolution de R n'a pas de capture directe
valide, « dominée par un binaire simple », « non tranché » qualifié de « compromis établi » ou de
« puissance insuffisante » ; dominance seulement si l'émission dominée n'est devant en valeur
nulle part et hors saturation, amendement 5 ; la paire `p1d2-c2-rs` / `mix248-prop-b-rs` à part),
avec, pour chaque écart non significatif, le nombre d'états qui le rendrait significatif si les
fractions observées se maintenaient. Si `<étape>/codes/` existe (`vqlab codes`), il rend aussi le
**verdict à codes souples** (amendement 4 : meilleur code par classe, choisi sur une moitié des
états et évalué sur l'autre), à côté du verdict RS dur et sans le remplacer. **Lecture attendue** :
en simulation (MODULATIONS.md §8.8 version 2, 2 rafales à ÷1 et ÷2, 1 ailleurs), les huit
verdicts (quatre paires, RS dur et codes souples) sont « non tranché » ; seuls écarts de paire
établis : `p1d2-c2-rs` devant `mix248-equi-rs` à ÷1 (RS dur et codes souples) et
`p1d3-c1-fins-rs` devant `mix1248-prop-rs` à ÷1 (codes souples). Au palier de la séance 1, si le
matériel se comportait comme la simulation, on attendrait « non tranché : compromis établi » pour
les paires D2 (P1 devant à ÷1, témoin devant à ÷3 ; probabilité ≈ 0,88 pour la paire d'origine)
et « non tranché : puissance insuffisante » pour les paires D3 ; « non tranché » ne dit jamais
« égalité ». Rejeux sur les mêmes données, à faire
après la séance (aucune capture nouvelle) :

```sh
vqlab analyze <jeu> --campaign … --out analyse_dd --decoder 'bin-c2-rs=binary_dd' --decoder 'pam4-c4-rs=pam_dd' …   # seuils adaptés (règle 5)
vqlab analyze <jeu> --campaign … --out analyse_s1 --decoder 'p1d3-c1-rs=haar_p1_s1' \
      --decoder 'mix1248-prop-rs=binary_mix_s1'                                                      # récepteurs « échelles ≥ 4 px »
```

**Décisions.** (1) Au meilleur point de chaque famille, à chaque résolution : `information_bit_s`
et `utile_final` avec intervalles de Wilson ; conclusion seulement à intervalles disjoints
(`bilan.py` l'écrit). (2) Multirésolution : règle de MODULATIONS.md §6.1, écrite avant tout
résultat : vecteur des `utile_final` aux résolutions ÷1, ÷1,5, ÷2, ÷3, ÷4 d'UNE émission,
dominance seulement à intervalles disjoints ; verdict « P1 sert mieux plusieurs résolutions que
le multiplexage » seulement si la variante P1 domine chacun de ses témoins appariés et n'est
dominée par aucune émission ; « le multiplexage suffit » si un témoin apparié ou un binaire simple
la domine ; sinon « non tranché » (compromis publié). Intervalle **conservateur par états**,
répétitions cumulées (amendement 3 ; celui de Kish de l'amendement 1 n'est plus qu'une
information) ; verdicts des paires d'origine valables à excursion inégale seulement, paire à
excursion de B à part (amendement 2) ; verdict à codes souples au meilleur code par classe, en
complément (amendement 4). Les asymétries restantes (placement des blocs, niveaux de pilotes,
échantillonnage, seuil de B) sont chiffrées à côté. (3) Intervalles direct et inverse d'une même
émission disjoints : dérive pendant la séance, la comparaison de cette paire est suspendue ; ce
contrôle n'existe qu'à ÷1 (A-m2, A-d2) et ÷2 (A-m4, A-d4).

**Répétition en SIMULATION** (2026-12-03, `lab-run.sh --simulate --drop-raw`, canal `typical`) :
campagne générale, MODULATIONS.md §8.7 et PROCEDURE.md §8.1 ; campagne dédiée avec répétitions
et codes souples, MODULATIONS.md §8.8 et PROCEDURE.md §8.2.

### (e) Bilan : `bilan.py` sur le dossier de séance

**Questions.** Quel débit utile est atteignable sur ce matériel, et quels choix faire pour viser
100 Kio/s, puis 500 Kio/s, puis 1 Mio/s ?

**Arithmétique des objectifs** (CALCULÉ). Avec RS(255,191) et 4 octets de CRC par bloc, un bloc
de 255 octets porte 187 octets utiles : `utile_final` ≤ 0,733 × `brut_affiche` × fraction de blocs
vérifiés. Débit affiché nécessaire à fraction vérifiée 1 : 136 Kio/s pour 100 Kio/s, 682 Kio/s pour
500 Kio/s, 1 397 Kio/s pour 1 Mio/s. Sur l'écran A à 15 états/s (`vqlab validate`) : binaire 6 px
223,5 Kio/s affichés, 4 px 504,7, 3 px 896,2, 2 px 2 018,7 ; PAM-4 4 px 1 009,5, 3 px 1 792,4 ;
PAM-8 4 px 1 514,2. Donc, **si le canal le permet** : 100 Kio/s dès le binaire 6 px ; 500 Kio/s
avec le binaire 3 px (≥ 76 % de blocs vérifiés) ou le PAM-4 4 px (≥ 68 %) ; 1 Mio/s avec le
binaire 2 px (≥ 69 %), le PAM-4 3 px (≥ 78 %), le PAM-8 4 px (≥ 92 %), ou à 30 états/s (caméra
60 i/s, question (c)) le binaire 3 px ou le PAM-4 4 px. L'écran B (1,51 Mpx de données) exige
trois fois plus de densité ou de cadence que l'écran A pour le même débit.

**Méthode.** `bilan.py` rassemble toutes les étapes (`bilan/conditions.csv`, `bilan/bilan.md`) :
meilleure information (borne de capacité, sans code) et meilleur `utile_final` par étape et par
résolution, meilleur point de chaque famille, objectifs atteints ou non. Le rapport de séance
ajoute :
1. la **capacité mesurée** : max sur (cellule, niveaux) de l'information par état × cadence
   exploitable de (c) ; si elle est inférieure à 1,4 fois un objectif, cet objectif n'est pas
   atteignable sur ce matériel sans changer de mode de capture, de cadence ou d'écran ;
2. l'**écart de code** : `information_bit_s` contre `8 × utile_final` du même point ; un écart
   supérieur à 30 % justifie un décodage souple (LLR par étage déjà disponibles, LDPC,
   DOSSIER §4.4) avant de juger une modulation sur `utile_final` ;
3. le **choix du prochain profil** : (taille de cellule, niveaux, modulation, cadence d'états,
   pose, code) qui atteint l'objectif suivant avec la plus grande marge, et la campagne qui le
   vérifiera sur un transfert soutenu (séance 2) ;
4. ce qui reste hors mesure : décodage en temps réel sur le téléphone (l'analyse du labo est
   faite sur le PC), combinaison souple de plusieurs captures d'un état, tenue à la main, distance,
   endurance thermique.

Les objectifs au-delà de 1 Mio/s ne seront fixés qu'à partir de ces résultats.

## 2. Ordre de la séance

1. Préparation sans l'utilisateur (PROCEDURE.md §0) puis avec le téléphone branché (§1) :
   `PROBE`, `BENCH`, `lab-tx displays`, auto-test plein écran.
2. Écran A : A-reglage → A-a1 → (HDR inactif) A-a2 → choix du HDR → A-b1 → A-b2 → A-d1 → A-d3
   → tours de répétitions de la campagne dédiée au palier de la séance 1 (A-m1 → A-m5 → A-m3 →
   A-m6 → A-m7, puis `--rep 2`, `--rep 3`… : A-m7 s'arrête à 1, A-m5 et A-m3 à 3, A-m1 à 8, A-m6
   à 22 ; [A-m2 ×1 et A-m4 ×3] au milieu de la série) → [A-d5 → A-d6 → A-d2 → A-d4] → A-c1 → A-c3
   → [A-c2 → A-c4 → A-c5] → [A-d7]. La paire 4K / 1080p de (b) et toute la série (d) sont
   enchaînées sans toucher au téléphone ; (c) vient en dernier, peu sensible à la position. Si le
   temps ou le disque manquent : couper d'abord A-m6 au-delà de 18 rafales et A-m1 au-delà de 6
   (puissance ≈ 0,81 chacune), jamais une taille entière (sans elle, « incomplet »).
3. Écran B (si branché) : B-reglage → B-a1 → B-b1 → B-b2 → B-d1 → B-d3 → [B-d2] → [B-m*, mêmes
   tours de répétitions] → B-c1 → B-c3.
4. Après la séance : `bilan.py`, `predict_temps.py` sur chaque étape (c), `vqlab codes` sur les
   étapes A-m* conservées (s'il n'a pas été lancé par `--codes`), `multirecepteurs.py`, rejeux de
   décodeurs (d), rapport.

## 3. Limites connues de ce plan

- Un seul téléphone : la réception « simultanée » à plusieurs résolutions est approchée par des
  captures successives de la même émission (4K, 1440p, 1080p, 720p, et 540p si annoncé), de la
  même position, et à défaut par le rejeu réduit (non validé sur matériel tant que (b) ne l'a pas
  recalé). Des captures successives ne voient pas exactement le même instant : l'ordre inverse
  et la stabilité des aplats d'une étape à l'autre le contrôlent.
- Le témoin `binary_mix` n'est apparié qu'aux variantes P1 de granule 8 px (`p1d2-c2`,
  `p1d3-c1`) et seulement avec deux familles de parts : un verdict « non tranché » ou « P1 sert
  mieux » ne vaut que contre ces témoins-là (MODULATIONS.md §6.1).
- 4K à 60 i/s n'est pas prévu (non annoncé à ce jour ; `PROBE` le dira) ; l'écriture soutenue en
  4K à 30 i/s n'est pas encore mesurée (`BENCH`).
- L'analyse démodule chaque observation seule : la lecture d'un état par rangées réparties sur
  plusieurs images n'est pas comptée dans `fraction_states_clean` ni dans `utile_final`.
- `vq-sim` ne simule que la luminance : les conditions couleur n'ont été répétées que sur Y.
- Six états par condition dans les campagnes générales : intervalles larges pour toutes les
  conditions codées dès qu'on compte les états et non les blocs (amendement 3) ; la campagne
  dédiée en a 19 par rafale, et ses répétitions N ≥ 2 filment des variantes à graine distincte
  (amendement 5) : un échec dû au contenu affiché n'est plus répété à l'identique.
- Puissance (CALCUL sur des fractions SIMULÉES, amendement 5) : le palier de la séance 1 ne peut
  établir, au mieux, que le compromis des paires P1 D2 (÷1 contre ÷3) ; ÷1,5 et ÷2 ne seront pas
  tranchés (puissance 0,08) ; la cible à 80 % exige plusieurs séances ; les paires P1 D3 exigent
  64 à 117 rafales par résolution.
- Disque et durée : le palier ne tient sur D: que si les `luma.raw` sont déchargés (mode B, défaut,
  §0.2 : brut gardé sur la machine de calcul, rejouable) ou supprimés après analyse et codes (mode
  A, sur décision explicite). Le mode B dépend de la machine de calcul et du réseau : machine
  injoignable → le brut reste en local et D: limite la séance à ≈ 9 rafales 4K de plus.

## 4. Séance A du profil rapide (ADR 0012)

Source : `docs/adr/0012-profil-rapide-binaire-dense-ldpc.md`, section « Prochaine séance physique
(séance A) » et lots L2 / L5. Mires du labo seulement (aucune trame FF1, aucun fichier) ; la
séance doit tenir en **≤ 10 minutes de présence de l'utilisateur**, captures d'abord, rapatriement
et analyse ensuite (procédure : `PROCEDURE.md`, lot outils). Rien ici n'est encore mesuré.

### 4.1 Questions posées

1. **R0 : rapport des champs.** À position fixe, la capture 3840 × 2160 couvre-t-elle toute la
   largeur du capteur (lecture mise à l'échelle) ou n'en est-elle qu'un recadrage ? Lecture :
   rapport des échelles `scale` (pixels capteur par pixel d'écran, `frames.csv`) de A-r0b sur
   A-r0a : ≈ 1,000 → 3840 × 2160 est un recadrage (4080 × 3060 n'apporte que du champ) ;
   ≈ 1,0625 (= 4080 / 3840) → 3840 × 2160 est la largeur entière réduite (4080 × 3060 apporte
   6 % de pixels par cellule à position égale). Dans les deux cas, 4080 × 3060 (4:3) permet de
   rapprocher le téléphone jusqu'à ce que la LARGEUR de l'écran 16:10 remplisse 92-93 % de
   l'image, **les 4 marqueurs dans l'image** : 0,93 × 4080 / 3200 ≈ 1,19 pixel capteur par pixel
   d'écran contre 0,92 en A-d1 (+29 %, CALCUL ; l'écran A est limité par la hauteur en 16:9).
   À 95 % (borne haute de l'ADR), le coin bas-droit de l'écran sort du capteur dès 2° de rotation
   et 6° de lacet (SIMULATION, §4.4) : les cellules de ce coin sont perdues et un marqueur
   manque. Vérification : aperçu de l'application au cadrage, puis avertissement « verrouillée(s)
   sur 3 marqueurs » de `vqlab analyze` (colonne `markers` de `frames.csv` ≠ 15).
2. **R1 : réglage S, rendement 1/2, tenue 6, repli 3 px** (3840 × 2160, cadrage de A-d1) :
   - `bin-c2-h8` (255 états) : borne basse conservatrice par états du réglage S (LDPC aligné
     (18720, 6240), 1/3) **en aveugle** ≥ 500 Kio/s (critère L2) ; BLER aveugle au rendement 1/2
     (16576) et au rendement intermédiaire (18088, 4/7) avec intervalles sur ≥ 100 états ;
     validation sur données neuves de l'étalonnage gelé par L1 ; couverture des cellules.
   - `bin-c2-h6` (160 états, 20 états/s à 120 Hz, 19,3 à 115,8 Hz) : couverture (cellules
     observées), états jamais vus, pertes de blocs à la tenue 6 (paramètre de D2, réglage R-t6).
   - `bin-c3-h8` (45 états) : repli robuste 3 px.
   - Émetteur : états prolongés au repos (correction du 2026-12-03, EMETTEUR.md §7 bis), HDR
     vérifié coupé (`displays.json`).
3. **R2 (4080 × 3060 cadré en largeur)** : information par cellule et BLER du binaire 2 px tenue 8
   (270 états) à ≈ 1,2 pixel capteur par pixel d'écran, point manquant entre 1,85 et 2,77 pixels
   capteur par cellule (`gmi.csv` de A-d1) ; levier « pixels capteur par cellule » du palier
   1 Mio/s (ADR 0012, « Débits visés », ligne « Piste »).

### 4.2 Campagnes et étapes (volumes CALCULÉS, `plan.tsv`)

Campagnes générées par `gen_campaigns.py` (graines enregistrées : 2026120516 et 2026120517),
données PRBS **non codées**, pilotes au pas 8 : tous les codes s'évaluent ensuite en coset par
`vqlab codes` (longueurs libres tant que n est divisible par le dénominateur). Écran A ordonnancé
à 120,00 Hz ; nombres d'états FIXÉS par la campagne (`⌈durée × 120 / tenue⌉`), durées réelles
allongées si l'écran perd des rafraîchissements.

`seance1/profil_rapide_ecranA.json` (`s1-profil-rapide-ecranA`, étiquette 0C026AF0) :

| # | Condition | Cellule | Tenue | États | Durée à 120 Hz | à 115,8 Hz | ADR (à 115,8 Hz) |
|---|---|---|---|---|---|---|---|
| 0 | `aplats-9` (9 luminances linéaires, 16 px) | 16 | 8 | 15 | 1,0 s | 1,04 s | 1 s |
| 1 | `bin-c2-h8` | 2 | 8 | **255** | 17,0 s | 17,6 s | 17 s, ≈ 247 états |
| 2 | `bin-c2-h6` | 2 | 6 | **160** | 8,0 s | 8,3 s | 8 s, ≈ 155 états |
| 3 | `bin-c3-h8` | 3 | 8 | **45** | 3,0 s | 3,1 s | 3 s, ≈ 44 états |
| | tour | | | 475 | **29,0 s** | 30,05 s | 29 s |

`seance1/profil_rapide_ecranA_4080.json` (`s1-profil-rapide-ecranA-4080`, étiquette 3C0F2E80) :
`aplats-9` 15 états puis `bin-c2-h8` **270 états** (18,0 s à 120 Hz, ≈ 261 à 115,8 Hz comme
l'ADR) ; tour de 19,0 s (19,7 s à 115,8 Hz).

Le format et l'émetteur acceptent tout tel quel : deux tenues de la même modulation dans une
campagne (étiquettes distinctes, tenue par condition, comme `temps_ecranA.json`), nombre d'états
par condition et durée du tour libres. Seul écart à la lettre de l'ADR : les nombres d'états sont
fixés à 120 Hz (255 / 160 / 45 au lieu de ≈ 247 / 155 / 44 à 115,8 Hz), l'intention (17, 8 et
3 s d'émission) est inchangée. Pour R2, **variante de campagne** plutôt que sous-plage
`--from aplats-9 --to bin-c2-h8` de R1 : le plan porte seul la bonne émission (aucune option à
retenir en séance ; `plan.tsv` n'a pas de colonne de sous-plage), l'analyse et `check_run.py`
voient un tour complet (une sous-plage marque le tour « partiel »), 18 s de binaire au lieu de
17, et l'étiquette distincte rend « étrangère » une capture analysée avec la mauvaise campagne.

| Étape | Capture | Campagne | Rafale | Images | Volume (Gio) | Contenu filmé |
|---|---|---|---|---|---|---|
| A-r0a | 3840 × 2160, 30 i/s | `profil_rapide_ecranA` | 1,0 s | 32 | 0,25 | téléphone immobile ; ≈ 15 états, n'importe où dans le tour |
| A-r0b | 4080 × 3060, 30 i/s | `profil_rapide_ecranA` | 1,0 s | 32 | 0,37 | même position que A-r0a |
| A-r1 | 3840 × 2160, 30 i/s | `profil_rapide_ecranA` | 31,0 s | 932 | **7,20** | un tour entier (29,0 s ; 30,05 s à 115,8 Hz) + ≈ 1 s |
| A-r2 | 4080 × 3060, 30 i/s | `profil_rapide_ecranA_4080` | 20,0 s | 602 | **7,00** | un tour entier (19,0 s ; 19,7 s à 115,8 Hz) + 0,3 à 1 s |
| | | | | 1 598 | **14,82** | |

(3840 × 2160 : 7,91 Mio par image ; 4080 × 3060 : 11,91 Mio par image ; images = ⌈s × 30⌉ + 2.)
Chaque rafale tient sous le plafond de 8 Gio de l'application (`gen_campaigns.py` le vérifie).
Les quatre ensemble (14,82 Gio = 15 174 Mio) le dépassent : capturer tout avant de rapatrier
exige de relever le plafond (commande CONFIG, `cap_mib` ≥ 15 200 ; `lab-run.sh --reserve-for`
le calcule depuis `plan.tsv`) et ≥ 16,9 Gio libres sur le téléphone (réserve de 2 Gio de
l'application). Rapatriement (CALCUL) : 15 174 Mio à 14 Mio/s (PC au repos) ≈ 18 min, à
4,5 Mio/s (PC chargé) ≈ 56 min, sans l'utilisateur. Sur D: : 14,8 Gio de bruts (35 Go libres
au 2026-12-03 au matin, 27 en fin de journée) : déchargement vers la machine de calcul de
préférence.

Rafales et cadence réelle (relecture du 2026-12-03) : les nombres d'états étant fixés à 120 Hz,
le tour de R1 dure 30,05 s si l'émetteur perd encore 3,5 % des rafraîchissements (115,8 Hz,
séance 1). Une rafale de 30 s n'aurait laissé que 0,02 s de jointure, moins qu'un état de
tenue 8 (69 ms) : A-r1 est portée à **31 s** (+0,23 Gio). R2 garde les 20 s de l'ADR (tour de
19,7 s à 115,8 Hz, jointure de 0,3 s, plus de 4 états). `gen_campaigns.py` vérifie désormais
que chaque rafale d'un tour couvre le tour à 115,8 Hz plus 0,2 s. La rafale commence n'importe
où dans la boucle : aucune synchronisation n'est requise.

### 4.3 Lecture attendue et ce que chaque rafale décidera (ADR 0012)

| Rafale | Mesure | Décision de l'ADR |
|---|---|---|
| R0 | rapport des `scale` A-r0b / A-r0a | D6 : 4080 × 3060 reste hors de l'application produit tant que la séance A ne l'a pas justifié ; R0 dit si l'investissement apporte du champ ou des pixels |
| R1, `bin-c2-h8` | borne basse par états du réglage S en aveugle ; BLER 1/2 et 4/7 sur 255 états | D7 : S (1/3) défaut si borne basse ≥ 500 ; réglage R (1/2) proposé seulement si ≤ 3 % de blocs perdus en aveugle sur ≥ 100 états ; D4 : rendement intermédiaire ; D3 : critère GMI aveugle ≥ 0,97 × GMI oracle sur données neuves ; 568 Kio/s établis par la borne basse si ≥ 29 états sans échec (CALCUL de l'ADR) |
| R1, `bin-c2-h6` | couverture et pertes de blocs sur 160 états, états jamais vus | D2 : tenue 6 (R-t6, 19,3 états/s) retenue ou non ; délai de clôture de 150 ms |
| R1, `bin-c3-h8` | blocs et information du 3 px | D1 : repli 3 px |
| R1, journal `lab-tx` | états prolongés sur 31 s, PC au repos, HDR coupé (conditions du critère : sous charge, 2 à 7 % resteraient même si la correction agit, EMETTEUR.md §7 bis) | L2 / L5 : ≤ 2 % d'états prolongés (EMETTEUR.md §9) |
| R2 | information par cellule observée, BLER à 1/2, px capteur par cellule | D7 / L9 : levier 4080 × 3060 pour le palier 1 Mio/s |

Analyse après la séance, sans l'utilisateur (le téléphone simplement branché pour le
rapatriement) : `vqlab analyze` puis `vqlab codes --conds bin-c2-h8,bin-c2-h6,bin-c3-h8
--interleave etat`, une passe par longueur (`--lengths 18720 --rates 1/3`, `--lengths 16576
--rates 1/2`, `--lengths 18088 --rates 4/7`, `--lengths 16128 --rates 1/3,1/2`), à faire sur la
machine de calcul ; puis l'étalonnage aveugle gelé de L1 (`crates/fast/labreplay`).

### 4.4 Répétition SIMULÉE (2026-12-03, `vqlab simulate`, canal `typical` de `vq-sim`)

SIMULATION seulement, quelques secondes par rafale (`--frames` réduit), `luma.raw` supprimé
ensuite ; dossiers `D:/dev/VORQALUX/work/lab/phase4-campagne/sim/` (script `repet_sim.sh`).
Canal `typical` modifié : occupation 0,85 (R1) ou 0,93 (R2, cadrage en largeur), lecture de
l'obturateur 6,54 ms (MESURÉE en 3840 × 2160) ou 9,27 ms en 4080 × 3060 (SUPPOSÉE : × 3060 /
2160), pose 8 ms, 30 i/s ; avec et sans pertes d'images (le téléphone de la séance 1 n'en a
perdu aucune).

| Répétition | Capture | Images | Échelle médiane | `bin-c2-h8` affichés / vus / propres | `bin-c2-h6` affichés / vus / propres |
|---|---|---|---|---|---|
| R1 sans perte | 3840 × 2160, rafraîchissements 1920 → (4 s) | 122 / 122 identifiées | 0,914 | 30 / 30 / 30 | 41 / 41 / 41 |
| R1 avec pertes (5 images perdues) | idem | 122 / 122 | 0,914 | 30 / 30 / 30 | 45 / 42 / 40 |
| R2 sans perte | 4080 × 3060, depuis le début (3 s) | 92 / 92 | 1,181 | 31 / 31 / 31 (aplats 15 / 15) | - |
| R2 avec pertes (5 images perdues) | idem | 92 / 92 | 1,181 | 34 / 33 / 30 | - |

Nombres d'états affichés conformes au CALCUL (2,0 s de tenue 8 = 30 états ; 2,03 s de tenue 6 =
41 ; 2,25 s = 45). À la tenue 6, une image perdue peut faire perdre un état entier (≈ 1,5 image
par état) : 3 états jamais vus pour 5 images perdues, aucun à la tenue 8 dans la même
répétition.

**Cadrage à 95 % : défaut de l'analyse corrigé (relecture du 2026-12-03).** La première version
affirmait que 4080 × 3060 passait « sans modification » ; ce n'était vrai qu'à 93 %, seule
occupation essayée. À 95 % (canal `typical`, rotation 2°, lacet 6°), le marqueur bas-droit sort
du capteur 4:3 (`markers` = 11 dans `frames.csv` : masque des marqueurs 0, 1 et 3) ; la
détection permissive, lancée quand un marqueur manque, prend alors parfois un motif de données
pour lui, et l'analyse acceptait ce faux recalage (résidu de 65 à 185 px capteur, échelle 0,85
à 0,94 au lieu de 1,206). Les rangées de cette image, lues au hasard, ajoutaient des états, des
visites et des tours fictifs. SIMULATION, 60 images depuis le début de R2
(`D:/dev/VORQALUX/work/lab/phase4-campagne/corr/sim/`, script `corr/sim_corr.sh`) :

| Occupation, graine | Avant : `aplats-9` affichés / vus / propres ; `bin-c2-h8` (tours) | Après : idem | Avertissements après |
|---|---|---|---|
| 0,95, graine 7 | 30 / 19 / 15 ; 59 / 54 / 14 (3 tours) | 15 / 15 / 15 ; 15 / 15 / 15 (1 tour) | 1 image recalée en écartant un faux marqueur ; 60 images sur 3 marqueurs |
| 0,95, graine 1 | 45 / 29 / 15 ; 94 / 89 / 14 (5 tours) | 15 / 15 / 15 ; 15 / 15 / 15 (1 tour) | 2 images recalées en écartant un faux marqueur ; 60 sur 3 marqueurs |
| 0,93, graine 7 (témoin) | 15 / 15 / 15 ; 15 / 15 / 15 | 15 / 15 / 15 ; 15 / 15 / 15 | aucun |

Correction (`frontend.rs`, `Locator::locate_checked`) : le résidu de l'homographie sur les coins
des marqueurs, ramené en pixels d'écran, est borné à 12 px (`MAX_FIT_RMS_SCREEN_PX` ; vraies
captures de la séance 1 : ≤ 6,7 px écran, faux recalages : ≥ 70). Au-delà, avec 4 marqueurs,
chacun est écarté tour à tour et le meilleur ajustement sur 3 est retenu s'il est cohérent
(note « faux marqueur … écarté ») ; sinon l'image est écartée (note « recalage rejeté »).
`vqlab analyze` dit combien d'images sont dans chaque cas et combien sont verrouillées sur
3 marqueurs seulement. TESTS : `one_misplaced_marker_is_dropped`,
`two_misplaced_markers_reject_the_frame` (`frontend.rs`, image synthétique),
`sensor_4080x3060_at_95_percent_width_keeps_exact_state_counts` (simulation : comptes EXACTS à
95 %, et le cas de la relecture reproduit tel quel : vraie campagne de R2, graine 7,
rafraîchissement 200, où 3 images sur 6 verrouillaient à faux) ; le test à 93 % exige
désormais des comptes exacts (3 et 4 états, un tour). Non-régression sur données réelles : la
réanalyse de la vraie capture A-d1 (séance 1) avec la correction donne `conditions.csv` et
`frames.csv` identiques octet pour octet (aucune image n'y dépasse le seuil). Deux images des
captures A-d1-r3 et A-d8 (résidus 63 et 54 px, sans en-tête lisible) seraient désormais
écartées ; leurs bruts sont sur la machine de calcul, non réanalysés ici.

**Ce que la simulation NE dit PAS** : le canal `typical` est un modèle générique (flou gaussien,
bruit, gamma 2,2, réponse de dalle de 3 ms, rotation et perspective fixes), pas l'optique du
Galaxy S24+ ni la dalle de l'écran A. Ses taux d'erreur (10,6 % de BER en 3840 × 2160, 2,2 % en
4080 × 3060) ne prédisent rien des taux réels (8,5 % mesurés pour `bin-c2-rs` en A-d1) ; le gain
de 4080 × 3060 y vient du seul rééchantillonnage géométrique. Ni la réponse temporelle réelle de
la dalle (temps de réponse, balayage, HDR) qui décide de la tenue 6, ni la netteté de l'objectif
à courte distance (mise au point rapprochée, distorsion, champ de netteté sur toute la largeur),
ni le moiré, ni la réduction de bruit du capteur en 4080 × 3060, ni les états prolongés de
l'émetteur ne sont simulés. Seule la chaîne logicielle (format, tailles, identification,
comptage des états) est vérifiée.
