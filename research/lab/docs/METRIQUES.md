# VORQALUX Optical Lab : métriques

Définitions exactes des grandeurs produites par `vqlab analyze` (code :
`research/lab/crates/vq-lab-core/src/analyze.rs`, `metrics.rs`), avec ce que chacune NE dit PAS. Les mêmes
noms sont employés dans le code, les CSV, le JSON et les rapports. Un résultat obtenu sur un jeu
produit par `vqlab simulate` est une **simulation** ; seul un jeu filmé sur l'écran réel est une
mesure physique.

## 1. Unités d'observation

- **Image** : une ligne de `frames.jsonl`.
- **Observation** : un état (condition, indice d'état) vu dans une image. Sous obturateur
  déroulant, une image peut contenir plusieurs observations (une par état présent).
- **Rangée propre** : rangée de cellules dont la rangée d'écran est attribuée au même état par
  les règles temporelles avec une pureté ≥ `--purity` (FORMAT.md §4.2). Seules les cellules des
  rangées propres sont démodulées ; les autres sont **rejetées**, jamais comptées en erreur. La
  pureté est la somme des contaminations des bits de transition, mesurées contre une amplitude de
  référence tirée de bits **purs** (jamais de la seule image) : une pose plus longue qu'un état ne
  produit aucune rangée propre (test `exposure_longer_than_a_state_yields_no_clean_row`, canal
  idéal, tenue 2 à 120 Hz, pose 20 ms). Exception : les échelons temporels (`temporal_step`) sont
  aussi mesurés sur leurs rangées mélangées, qui sont l'objet de leur mesure (§6).
- **Symbole observé** : symbole de données dont la cellule a été échantillonnée dans une rangée
  propre (`Decision.valid`). Les pilotes ne sont jamais des symboles de données.
- **Visite** : suite d'observations consécutives d'une même condition dont l'indice d'état ne
  recule pas de plus de 2. Les états d'une image sont traités dans l'ordre **temporel** (positions
  croissantes sur le cycle de campagne) : une image à cheval sur deux conditions clôt la visite de
  la première avant d'ouvrir celle de la seconde (test `boundary_frame_does_not_open_spurious_visits`).
  **États affichés** `N_aff = Σ_visites (dernier − premier + 1)` ; `tours` = nombre de visites.
- **Occurrence d'affichage** : couple (visite, état). Les tours d'une campagne affichent des
  données identiques : toutes les grandeurs « par état » ci-dessous (meilleure observation, état
  propre, bloc unique) sont tenues **par occurrence**, pour que filmer 1 ou 3 tours donne les
  mêmes débits (test `one_tour_equals_three_tours_on_ideal_channel`).
- **Durée** `T = N_aff / e`, avec `e = f_écran / tenue` états par seconde (cadence lue dans les
  en-têtes ou la campagne) : `duration_nominal_s`. C'est la base de temps de tous les débits d'une
  condition : le temps d'affichage de la condition pendant la capture, pas le temps mur de la
  capture. Avec `--txlog <journal lab-tx>`, `T` est multiplié par le rapport
  `Σ refreshes_est / Σ hold` des lignes `state` de la condition (états prolongés par l'émetteur,
  gel de l'auto-test exclu) : `duration_s`, `tx_refresh_ratio`, `tx_prolonged_states`. Le journal
  et la capture n'ayant pas d'horloge commune (aucun canal de retour), c'est une correction
  **statistique** (taux de prolongation de toute l'émission). **L'état coupé par l'arrêt de
  l'émission** (`--seconds`, Échap) **est exclu** du rapport comme de `tx_prolonged_states` :
  drapeau `truncated` des journaux récents (EMETTEUR.md §7), ou, pour les journaux antérieurs,
  dernière ligne `state` dont `presents < hold` (l'émetteur ne quitte jamais un état avant sa
  tenue, seul l'arrêt peut le couper). Correction du 2026-12-03 (relecture de la séance 1) : cet
  état, jamais filmé, entrait dans le rapport de sa condition avec une durée raccourcie ; sur
  A-d1, `pam8-c4` (3 présentations sur 8 pour son dernier état) recevait 0,985 au lieu de 1,023 et
  ses débits étaient gonflés de 3,9 % (TEST `txlog_excludes_the_state_cut_by_the_end_of_emission`,
  rejeu sur une copie du journal réel : EMETTEUR.md §7).
- **Durée observée** `duration_obs_s = Σ_visites (horodatage de la dernière image − horodatage de
  la première + période image)`, période = médiane des intervalles entre images, pertes déclarées
  déduites. `duration_suspect` = écart à `T` nominal supérieur à `1,5 période × visites + 5 % T` :
  états prolongés, pertes d'images ou visites mal comptées (avertissement dans `summary.txt`).

## 2. Les six débits (par condition)

| Nom | Formule | Unité |
|---|---|---|
| `brut_affiche_bit_s` | `S × b × e` où `S` = symboles de données par état, `b` = bits par symbole | bit/s |
| `brut_recu_correct_bit_s` | `Σ_occurrences C_best(visite, état) / T` | bit/s |
| `information_bit_s` | `I_MM × Σ_occurrences V_best(visite, état) / T` | bit/s |
| `corrige_octet_s` | `blocs (visite, état, bloc) à CRC valide (vérifiés + faux positifs), chacun une fois × (k − 4) / T` | octet/s |
| `corrige_avec_doublons_octet_s` | même chose, chaque capture comptée (doublons compris) : mesure le suréchantillonnage de la caméra (images/s ÷ états/s), pas le canal | octet/s |
| `nouveaux`, `doublons` (+ `_par_s` = ÷ `T`) | codé : blocs (visite, état, bloc) vérifiés pour la première fois / vérifiés de nouveau ; non codé : occurrences (visite, état) observées pour la première fois / observations supplémentaires | nombre |
| `utile_final_octet_s` | `blocs (visite, état, bloc) uniques vérifiés × (k − 4) / T` | octet/s |

Hiérarchie garantie : `brut_affiche ≥ brut_recu_correct ≥ 8 × corrige ≥ 8 × utile_final` (test
`one_tour_equals_three_tours_on_ideal_channel`). `utile_final` compte les blocs uniques **par
tour** : chaque tour est traité comme une émission de données nouvelles (en vrai transfert, un
tour répété n'apporte que des doublons). `coded.unique_verified_capture` donne en plus les blocs
(état, bloc) distincts sur toute la capture, et `coded.blocks_displayed`,
`coded.verified_fraction_ci95` l'effectif et l'intervalle de Wilson à 95 % de la fraction
`unique_verified / blocks_displayed` : un écart d'`utile_final` entre conditions n'est significatif
que si ces intervalles sont disjoints.

- **Meilleure observation d'un état** : celle qui a le plus de symboles observés (`V_best`),
  choisie SANS la vérité terrain ; `C_best` = bits corrects de cette observation (décision dure,
  avant tout code, `b − popcount(émis ⊕ décidé)` par symbole).
- **Bloc vérifié** : RS(n, k) décodé, CRC32C d'identité valide (FORMAT.md §6) ET charge
  identique octet pour octet à la vérité terrain recalculée. **Faux positif** : RS et CRC valides
  mais charge différente ; il doit rester nul, il est compté à part et inclus dans `corrige`
  (c'est ce qu'un récepteur réel aurait accepté).
- En mode non codé, `corrige` et `utile_final` sont sans objet (`null`).

### 2.1 Intervalles de la fraction de blocs vérifiés (mode codé)

Une **grappe** est un état distinct de la condition (ses visites confondues : elles montrent la même
image) : `k_i` blocs (visite, état, bloc) uniques vérifiés sur `n_i` blocs affichés. Trois
intervalles à 95 % de la fraction `p = Σk / Σn` (= `blocks_unique_verified / blocks_displayed`)
sont publiés ; on les convertit en débit en les multipliant par le débit à fraction 1,
`blocks_displayed × (k − 4) / T`.

| Colonne (`conditions.csv`, `multires.csv`) | `report.json` → `coded` | Définition | Usage |
|---|---|---|---|
| `blocks_displayed`, `blocks_unique_verified` | `blocks_displayed`, `unique_verified` | `Σn`, `Σk` | - |
| `verified_fraction_ci95_lo`, `_hi` (`conditions.csv` seulement) | `verified_fraction_ci95` | Wilson sur `Σn` blocs supposés indépendants | trop étroit dès que les blocs d'un état sont corrélés ; pour mémoire |
| `state_clusters` | `state_clusters` | nombre `m` d'états distincts affichés | - |
| `n_eff` (`conditions.csv` seulement) | `n_eff` | effectif de Kish `p(1 − p) / V`, `V = m/(m − 1) · Σ(k_i − p·n_i)² / (Σn)²`, borné à `[m, Σn]` | - |
| `verified_fraction_cluster_ci95_lo`, `_hi` | `verified_fraction_cluster_ci95` | Wilson sur `n_eff` (MODULATIONS.md §6.1, amendement 1) | **non conservateur** : retombe sur `Σn` quand aucune hétérogénéité n'est observée (états tous à 0 ou à 1, ou résultat structurel) ; pour information |
| `m_eff` | `m_eff` | `(Σn)² / Σn²` (= `m` à blocs égaux par état) | - |
| `verified_fraction_states_ci95_lo`, `_hi` | `verified_fraction_states_ci95` | **conservateur par états** : Wilson sur `m_eff` (`analyze::states_wilson95`), comme si chaque état réussissait ou échouait en bloc ; valable quelle que soit la corrélation des blocs d'un état | **critère** de signification des verdicts multi-récepteurs (MODULATIONS.md §6.1, amendement 3) |
| - | `state_blocks` | `[état, k_i, n_i]` par état | cumul exact de plusieurs jeux (répétitions d'une étape) : l'intervalle par états ne dépend que de `Σk`, `Σn`, `Σn²` |

Les deux derniers intervalles coïncident quand les états sont en tout ou rien **et ne sont pas
tous du même côté** (ex. 3 états à 1 et 3 à 0 : [0,1876 ; 0,8124] dans les deux cas) ; quand ils
sont tous à 0 ou tous à 1, l'intervalle de Kish retombe sur les blocs (6 × 0/540 : [0 ; 0,0012],
`n_eff` 3 240) et celui par états reste large (6 états à 0 bloc : [0 ; 0,3903]). *(Correction du
2026-12-03, troisième relecture : la version précédente de cette phrase disait qu'ils coïncident
dès que chaque état est en tout ou rien.)* L'intervalle par états reste large tant que le nombre
d'états est petit, quel que soit le nombre de blocs. `summary.txt` affiche les trois.

**États comptés** (`states_displayed`, `state_clusters`, durée `T`) : pour chaque visite d'une
condition, du premier au dernier état **observé** de la visite. Un état intérieur jamais observé
est compté (grappe à 0 bloc vérifié) ; un état de **bord** de visite jamais capté (premier ou
dernier, perdu avec les images du début ou de la fin de la visite) ne l'est pas : il sort du
dénominateur, de la durée et des grappes. Effet de la position de la rafale et des pertes
d'images, en principe indépendant de l'émission ; il réduit `m_eff` d'une unité pour la condition
touchée (MODULATIONS.md §6.1, amendement 5).

### 2.2 Évaluation hors ligne des codes (`vqlab codes`)

Définitions et formules : CODES.md §2.7 ; liste des fichiers : CODES.md §3. Même base de temps `T`
que ci-dessus. Colonnes, après les colonnes de contexte d'`analyze` et `llr` :

- `gmi.csv` (par condition et classe) : `cond, label, modulation, decoder, data` (`prbs` / `rs`),
  `class`, `symbols_per_state, bits, occurrences, states_displayed, duration_s,
  symbols_observed, calib_split, ber_hard, mi_plugin_bits, mi_bits, mi_fine_plugin_bits,
  mi_fine_bits, bound_bits, gmi_gauss_bits, s_opt_gauss, gmi_opt_gauss_bits, gmi_hist_bits,
  s_opt_hist, gmi_opt_hist_bits, gmi_per_bit` (GMI de chaque bit), `gmi_bits` (celle des LLR
  utilisés), et les débits `brut_affiche_bit_s, information_bit_s, bound_bit_s, gmi_bit_s` ;
- `codes.csv` (par condition, classe, entrelacement, code) : `interleave, code, family, n_bits,
  k_bits, rate, blocks_displayed, blocks_lost, blocks_eval, blocks_decoded, ok_decoded,
  undetected, iter_mean, blocks_ok` (corrects estimés `ok × eval / décodés`), `bler`, les trois
  intervalles du taux d'erreur de bloc (`bler_ci_lo/hi` par grappes de Kish, `_indep` par blocs,
  `_states` conservateur par états), `clusters, n_eff, m_eff`, `utile_octet_s` et ses intervalles
  (`utile_ci_lo/hi_octet_s` par grappes, `utile_ci_lo/hi_states_octet_s` conservateur),
  `decode_mbit_s_per_thread` (indicatif) ;
- `codes_states.csv` (par condition, classe, entrelacement, code ET flux) : `observed` (0 = état
  affiché jamais observé, blocs perdus sans décodage), `visit, state_first, state_last` (une
  occurrence en `aucun` / `etat`, un groupe de K états en `suiteK` / `etatsK`), `blocks` (blocs du
  flux), `blocks_decoded` (échantillon des LDPC), `ok_decoded` ; les flux d'une ligne de
  `codes.csv` se resomment exactement en elle. Matière première de la validation croisée par
  moitiés d'états du verdict à codes souples (MODULATIONS.md §6.1, amendement 4) ;
- `best.csv` / `best.json` (par condition) : `information_octet_s, bound_octet_s, gmi_octet_s`,
  référence `rs191_dur_octet_s` et ses intervalles (`rs191_ci_lo/hi`, `rs191_ci_lo/hi_states`,
  `rs191_clusters`), meilleur code `best_code, best_interleave, best_octet_s` et ses intervalles
  (`best_ci_lo/hi`, `best_ci_lo/hi_states`, `best_clusters, best_n_eff, best_m_eff, best_bler`),
  somme des meilleurs codes par étage `best_per_class_octet_s` et leur liste `per_class`,
  `efficiency` (`util/I`) et `efficiency_bound` (`util/B`) ; `heldout.csv` (`--select-from`) :
  CODES.md §2.7, §6.5. Le « meilleur » est biaisé vers le haut (maximum de nombreuses
  évaluations) : seuls `heldout.csv` et la validation croisée de l'amendement 4 en sont exempts.

### 2.3 Verdict multi-récepteurs (`multirecepteurs.py`)

`multirecepteurs.csv` (RS dur) : par résolution et émission, `repetitions`, `utile_kio_s`,
`ic95_etats_bas/haut_kio_s` (conservateur par états, critère), `m_eff`, `etats`,
`ic95_kish_bas/haut_kio_s` et `n_eff_kish` (amendement 1, non conservateur), `ic95_blocs_*`,
`blocs_uniques`, `blocs_affiches`, `debit_fraction_1_kio_s`. `multirecepteurs_codes.csv` (codes
souples) : `classes`, `utile_kio_s`, `ic95_etats_*`, `m_eff`, `grappes`, `debit_fraction_1_kio_s`
(octets possibles avec les codes appliqués), `codes` (classe : pli évalué : entrelacement/code).
Débits en Kio/s cumulés sur les répétitions (somme des blocs ou des octets / somme des durées).
`multirecepteurs.md` donne en tête l'ensemble R des résolutions exigées (amendement 5 : les cinq,
moins les tailles que `probe.json` n'annonce pas) et, pour chaque paire, le verdict suivi de sa
qualification (« compromis établi », « puissance insuffisante en ÷x »), les résolutions à
« saturation » (fractions ≥ 0,99 toutes deux, écart dû au seul débit brut, règle 6) et les
dominations « non établies » (l'émission dominée est devant en valeur ailleurs) ; une émission
absente d'une des répétitions apparaît « ABSENT de la répétition N sur M » ; la couverture des
codes souples (préfixe de répétitions évaluées, émissions retirées pour `calib_split` ≠ `etats`).

Ce qu'ils ne disent pas :
- `brut_affiche` compte les bits des symboles de données, parité RS et remplissage compris, mais
  pas les pilotes ni les bandeaux ; ce n'est pas un débit utile.
- `brut_recu_correct` inclut les bits justes **par hasard** (un démodulateur aveugle sur un canal
  binaire nul atteint 50 % de `brut_affiche`) ; c'est `information` qui en tient compte.
- `information` est une estimation de l'information mutuelle par symbole pour la valeur souple
  de CE démodulateur, multipliée par le nombre de symboles observés : borne de ce qu'un code idéal
  pourrait extraire de ces observations, sans mémoire entre cellules, canaux et images, et non un
  débit atteint. Elle ignore les corrélations (bruit spatial, interférences entre cellules) qu'un
  meilleur démodulateur pourrait exploiter, et les doublons qu'un récepteur combinerait.
- `corrige` compte chaque bloc (visite, état, bloc) une fois ; `corrige_avec_doublons` est la
  sortie brute du décodeur ; seul `utile_final` mesure des octets uniques ET vérifiés. Aucun des deux n'inclut la queue de fin de transfert ni le temps
  d'acquisition : ce sont des débits soutenus pendant l'affichage de la condition.
- Le recalage `truth` (FORMAT.md §8.1) utilise la vérité terrain : les débits obtenus avec lui
  sont une **borne haute du canal**, jamais un résultat de récepteur. Le mode est écrit dans
  `report.json` (`align`), `summary.txt` et en tête de chaque ligne de `conditions.csv`,
  `stages.csv` et `multires.csv` (colonnes `campaign_tag, align, eq, purity, window, txlog`) : une
  ligne extraite ou concaténée garde son contexte.

## 3. Erreurs et confusion

- `ser = Σ erreurs symbole / Σ symboles observés`, `ber = Σ bits faux / Σ bits observés`, sur
  TOUTES les observations (doublons compris). En PAM, `bits faux = popcount(émis ⊕ décidé)` avec
  l'étiquetage de Gray (une confusion entre niveaux voisins = 1 bit).
- `confusion[émis][décidé]` : niveaux (PAM : `gray⁻¹(symbole)`), tous canaux confondus.
- `error_map` : SER par case d'une grille 16 × 10 de la zone de données (case de la cellule du
  symbole) ; `NaN` = case sans symbole observé. Révèle vignettage, reflets, défocalisation,
  bords de l'écran, défauts de recalage.
- Ne disent pas : quelles erreurs sont corrélées (rafales), ni la part due aux rangées rejetées
  (voir `clean_row_fraction`).

## 4. Photométrie

### 4.1 Courbe de transfert et bruit par niveau (`transfer.csv`)

Pour chaque canal observé `ch` et niveau `l` : `data_mean`, `data_std` = moyenne et écart-type
des valeurs caméra (codes 0..255, Y ou RVB) des cellules de données observées émises au niveau
`l` (PAM) ; `resid_std` = écart-type de `y − centroïde local du niveau l` (après égalisation,
§5.3 de FORMAT.md) ; `pilot_mean`, `pilot_std` = idem sur les pilotes. `data_std` mêle bruit,
non-uniformité spatiale et interférences entre cellules ; `resid_std` retire la partie lisse
(vignettage, reflets) mais pas les interférences.

### 4.2 Rampe (`ramp.csv`)

Moyenne et écart-type (sur les images) de Y au centre de chaque plage de la rampe : courbe de
transfert sur grandes plages, sans interférence entre cellules.

### 4.3 Niveaux discernables

`N = 1 + Σ_l (μ_{l+1} − μ_l) / (3 · (σ_l + σ_{l+1}))` sur les niveaux triés par moyenne, avec
`σ ≥ 0,25` code (plancher de quantification) : nombre de niveaux qu'on pourrait placer sur la même
plage en gardant 3 σ de marge de part et d'autre de chaque seuil, en interpolant courbe et bruit
entre les niveaux mesurés. Données PAM : `μ = data_mean`, `σ = resid_std` (canal 0) ; aplats :
moyenne et bruit résiduel (§6). Ne dit pas : le comportement à petite cellule (le bruit mesuré sur
grandes plages ignore les interférences) ; c'est une estimation, la matrice de confusion d'une
condition PAM-L est la preuve directe.

## 5. Information mutuelle

`X` = symbole émis (alphabet `2ᵇ`), `Y` = valeur souple du démodulateur (PAM : indice de niveau
continu), quantifiée en `clamp(16 · 2ᵇ, 64, 256)` cases sur la plage déclarée par la modulation
(PAM : `[−0,5 ; L − 0,5]`, valeurs extérieures dans les cases extrêmes). Estimateur plug-in
`Î = Σ p(x,y) log2(p(x,y) / (p(x)p(y)))` (`mi_plugin_bits`) et correction de Miller-Madow
(`mi_bits`, utilisée dans `information`) :
`Î_MM = Î − [(m_xy − 1) − (m_x − 1) − (m_y − 1)] / (2 N ln 2)`, `m` = cases non vides, bornée
à 0.

Biais et validation (tests `metrics::tests`) :
- canal sans bruit, L = 4 : 2,000 bits (écart < 0,001) ;
- canal binaire symétrique p = 0,1 (sortie dure) : capacité 1 − H₂(0,1) = 0,531 bit, écart < 0,01
  sur 200 000 symboles ;
- X et Y indépendants, 2 × 64 cases, N = 200 000 : le plug-in surestime d'environ
  `(m_x − 1)(m_y − 1) / (2 N ln 2)` = 2,3·10⁻⁴ bit, Miller-Madow ramène l'écart sous la moitié ;
- canal gaussien binaire (σ = 0,35) : écart < 0,01 bit à l'intégration numérique de référence,
  jamais au-dessus (la quantification ne peut que perdre de l'information).

L'information par **cellule** vaut `mi_bits × symboles par cellule` (3 en `rgb`).

## 6. Étalonnage (`report.json` → `calibration`)

Rapport de contraste : `(moyenne haute − moyenne basse) / (rampe(code haut) − rampe(code bas))`,
la rampe étant interpolée linéairement en code entre ses 17 paliers. Vaut 1 sans flou ni
interférence ; c'est une réponse en contraste à la fréquence de la mire (une MTF ne serait
obtenue qu'en linéarisant par la courbe de transfert, ce que ce rapport ne fait pas).

- `flat` (par palier) : `mean`, `std_total` (tous échantillons), `noise_std` (écart-type
  résiduel après retrait de la moyenne de chaque case 16 × 10 de l'image : bruit temporel et
  spatial fin), `uniformity_min_over_max` (min/max des moyennes de cases), `temporal_std_of_bin_means`
  (écart-type, d'une image à l'autre, des moyennes de cases), `bin_means` (carte de vignettage).
- `checker` : `contrast_mean`, `contrast_std` (sur les images) ; cellules mal classées (rangées
  propres) par un seuil global, deux variantes : `threshold_error_rate_oracle` (seuil au milieu
  des moyennes des classes haute et basse **séparées par la vérité terrain** : borne optimiste,
  inaccessible à un récepteur) et `threshold_error_rate_blind` (seuil des k-moyennes à deux classes
  sur les seules valeurs, comme le ferait un récepteur).
- `spatial_freq` : rapport de contraste par orientation et largeur de barre (cellules et pixels
  écran), mesuré sur les seules cellules centrales des barres.
- `temporal_step` : toutes les rangées attribuées à l'état, propres ou non (y compris dans une
  image sans aucune rangée propre) :
  `measured = (moyenne de la rangée − rampe(bas)) / (rampe(haut) − rampe(bas))`,
  `predicted = pureté` si l'état majoritaire est haut, `1 − pureté` sinon ;
  `mixed_row_fraction` (pureté < seuil), `mean_abs_measured_minus_predicted` (toutes rangées),
  `mean_abs_dev_pure_rows` (rangées pures). Un écart systématique révèle le temps de réponse de
  l'écran ou une non-linéarité ; `step_rows.csv` donne les points (image, rangée, ligne capteur,
  pureté, prédit, mesuré) pour tracer la réponse en fonction de la ligne capteur et de l'instant.
  **Garde-fou de pureté** : `summary.txt` affiche `mean_abs_dev_pure_rows` de chaque échelon et
  l'alerte au-delà de 0,10 (`output::STEP_GUARD`). Seuil grossier : la normalisation par la rampe
  (vignettage, voile) laisse ≈ 0,06 en simulation `typical` sans mélange ; une pureté surestimée
  (relecture : pose 20 ms sur des états de 16,7 ms) donnait 0,24.

## 7. Couverture et identification

- `frames_locked / frames_analyzed` : taux de verrouillage (≥ 3 marqueurs, homographie
  COHÉRENTE). Depuis le 2026-12-03 (relecture « 4080 × 3060 à 95 % ») : le résidu RMS de
  l'homographie sur les coins des marqueurs, ramené en pixels d'écran (`rms_px / scale`), doit
  rester ≤ 12 (`MAX_FIT_RMS_SCREEN_PX` ; vraies captures de la séance 1 ≤ 6,7, faux recalages
  ≥ 70). Au-delà, avec 4 marqueurs, le meilleur sous-ensemble cohérent de 3 est retenu (faux
  marqueur écarté, note « faux marqueur … écarté ») ; sinon l'image n'est PAS verrouillée (note
  « recalage rejeté ») : un faux recalage lit ses rangées au hasard et ajoutait des états, des
  visites et des tours fictifs aux comptes de la condition. `summary.txt` et `report.json` →
  `warnings` donnent le nombre d'images de chaque cas et celui des images verrouillées sur
  3 marqueurs seulement (un marqueur hors champ : cadrage à revoir).
- `frames_identified` : images ayant au moins un état propre (ou un échelon temporel attribué).
- Référence d'identité tirée de l'image précédente (en-têtes illisibles) : seulement si l'écart
  attendu, `Δt × e` par les horodatages (e = états/s le plus élevé de la condition et de la
  suivante), reste ≤ 16 positions ; la position de référence est alors prédite (`p + Δt·e`).
  Sans horodatage : au plus 3 rangs d'images, pertes déclarées (`dropped_before`) comprises.
- `fraction_states_clean = states_clean / states_displayed`, une occurrence (visite, état) étant
  **captée proprement** si une seule observation contient ≥ 99 % de ses symboles (étalonnage :
  toutes ses rangées propres). Mesure directe des pertes par résonance caméra / écran (un état
  jamais capté proprement est un état que la cadence de capture ne permet pas de lire en une
  image) ; indépendante du nombre de tours filmés. `states_unique_seen` : états distincts vus,
  tours confondus.
- Consigne de prise de vue : `exposure_ns` (min, médiane, max) et `iso` (min, max) effectifs des
  images de chaque condition (`conditions.csv`). Une image dont la pose s'écarte de plus de 2 % ou
  l'ISO de la consigne manuelle de `meta.json` est signalée (avertissement), et écartée avec
  `--exclude-off-target`. Les anomalies du jeu (données en excès, `meta.json` `incomplete` ou
  `settings_confirmed: false`, `stats.json` en échec) sont recopiées dans `report.json` →
  `warnings` et en tête de `summary.txt`.
- `clean_row_fraction` : rangées propres / rangées attribuées aux états de la condition.
- `frames.csv` : par image, horodatage, pose, ISO, pertes déclarées, marqueurs (`markers` :
  MASQUE des marqueurs retenus, bit `id` ; 15 = les quatre, 11 = 0, 1 et 3), résidu (`rms_px`,
  pixels capteur), échelle (pixels caméra par pixel écran), en-têtes, fraction de rangées propres, états vus avec leurs
  cellules valides : matière première de l'étude de résonance (cadence capture / affichage).
- `align_score`, `align_shift_px` : corrélation médiane et décalage médian (pixels écran) du
  recalage fin.

## 8. Ce que le labo ne mesure pas (encore)

Énergie, température, charge CPU du récepteur ; temps de fin de transfert d'un fichier (le labo
mesure des débits soutenus) ; robustesse au bougé au-delà de ce que contiennent les captures ;
gain d'un combinaison souple de plusieurs captures d'un même état (chaque observation est démodulée
seule).
