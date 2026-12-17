# ADR 0006 : Interprétations retenues là où DOSSIER et RECHERCHE sont muets ou ambigus (P0, P1)

Date : 2026-12-02 ; Statut : accepté

## Contexte

Le DOSSIER (§4, §5, §7.1) fixe P0 de façon normative, mais laisse plusieurs points ouverts :
niveaux de certains éléments graphiques, sens d'un décalage circulaire en P1, rendu d'une voie
inactive, affectation des paquets aux tuiles, cadences sur un écran qui n'est pas à 60 Hz, seuils
de décision. Chaque choix ci-dessous est un **choix d'implémentation**, pas une exigence du kit ;
il est documenté dans le code à l'endroit indiqué. Un changement de l'un d'eux qui modifie les
pixels émis exige une nouvelle version de profil (DOSSIER §14 « documenter toute modification
normative »).

## Décision

### P0 : géométrie et rendu (`crates/phy`)

| Point non précisé | Choix retenu | Où |
|---|---|---|
| Damier de l'anneau interne des tuiles : quelle parité de x+y (coordonnées locales de tuile, DOSSIER §4.1 « anneau interne (x/y=1 ou 30…) damier 0,25/0,75 selon parité x+y ») reçoit 0,25 | Pair → 0,25, impair → 0,75. Le code calcule la parité de `mx + my` en coordonnées **globales** de macro-cellule, ce qui donne le même damier que la parité locale `lx + ly` du DOSSIER puisque les origines de tuile sont paires (8 + 32k) : écart de formulation à la lettre du DOSSIER, sans écart d'image. | `profile.rs`, « Choix d'interprétation » |
| Niveaux des marqueurs ArUco | Noir = 0,0, blanc = 1,0 en lumière linéaire (contraste maximal pour la détection) ; anneau blanc d'une macro-cellule autour du carré 6 × 6. | `profile.rs` |
| Zones non décrites | Fond gris 0,5 (ni marqueur, ni étalon, ni tuile). | `profile.rs` |
| Ordre des sous-cellules d'une macro-cellule | `q = 2·ry + rx` : p00 haut-gauche, p01 haut-droit, p10 bas-gauche, p11 bas-droit (premier indice = ligne), ordre « quadrants 00, 01, 10, 11 » repris par P1. | `profile.rs`, `haar.rs` |
| Repère continu vs OpenCV | La sous-cellule (sx, sy) occupe [sx, sx+1) × [sy, sy+1) ; un bord continu e correspond à e − 0,5 dans les coordonnées de `cv2.aruco`. | `profile.rs` ; vérifié par `crates/phy/tests/oracle_p0.rs::marker_corners_match_opencv_detection` |
| Voie inactive | Coefficient nul sur les 784 positions **pilotes compris** (le récepteur reconnaît une voie éteinte à l'amplitude nulle de ses pilotes) ; pour B, « coefficient nul » = B = 0,5 (gris équidistant de 0,30 et 0,70, valeurs dans [0,335 ; 0,665]). | `modulator.rs` |
| Arithmétique Haar | Calculs normatifs en millièmes entiers (300, 700, ±55, ±25 exacts) ; le canvas `f32` n'en est qu'une projection. | `haar.rs` |
| Conversion sRGB | IEC 61966-2-1 en `f64`, quantification `floor(255·s + 0,5)`, une seule fois par sous-cellule, identique à l'oracle Python ; placement au plus proche voisin, facteur entier. | `srgb.rs` |

### P0 : décodage (`crates/phy/src/demod.rs`, `calib.rs`)

| Point ouvert (DOSSIER §4.4 « seuil à optimiser sur corpus ») | Valeur actuelle |
|---|---|
| Seuil d'effacement | `erasure_threshold = 0.3` ; au plus `max_erasures = 30` effacements à la première tentative (capacité 36). **Non calibrés sur matériel** (aucun corpus de captures réelles). |
| LUT | Interpolation affine par morceaux des étalons haut/bas (régression isotone si inversion), interpolation verticale entre les deux rangées ; repli sur une courbe sRGB normalisée par les marqueurs si aucun étalon n'est exploitable. |
| Mélange des voies | Modèle linéaire par tuile `y = M·x + c + K·z + bruit` (interférences des voisines), estimé sur les pilotes. |
| Repli de la voie B | Seuil et gain par bandes de lignes ancrés sur l'anneau en damier si B échoue alors que ses pilotes sont actifs (PWM, obturateur roulant). |

### P0 : ordonnancement et cadence (`crates/sched`, `apps/desktop`)

| Point non précisé | Choix retenu | Où |
|---|---|---|
| Affectation des paquets aux tuiles | Une voie due reçoit 18 paquets **consécutifs** de son flux, affectés aux tuiles 0..17 en ordre ligne-major. | `crates/sched/src/broadcast.rs` |
| Présentations manquées | La voie est mise à jour une seule fois ; l'état précédent a duré plus longtemps ; aucun paquet n'est sauté (DOSSIER §4.3). | `broadcast.rs` |
| Diffusion sans B | Interdite (`Broadcaster::new` l'exige) ; autorisée seulement en mode laboratoire explicite (`new_laboratory`). | `broadcast.rs` |
| Écran ≠ 60 Hz | Tenues entières **arrondies au plus proche** de fréquence/10 (B) et fréquence/20 (H, V, D), au moins 1, calculées **indépendamment** : à 120 Hz 12/6, à 74,973 Hz 7/4 (B ≈ 10,7 états/s, détails ≈ 18,7 états/s ; le rapport 1:2 n'est pas conservé). Mode « lent » 5/10 états/s. | `apps/desktop/src/cadence.rs` |
| Numéro de fragment du manifeste | `floor(slot/16) mod 8` sur le compteur de slots propre à la voie (DOSSIER §7.1 appliqué littéralement). | `crates/sched/src/policy.rs` |

### P1-Turbo (`crates/phy/src/p1.rs`) : expérimental

| Point ambigu | Choix retenu |
|---|---|
| Pilotes « décalés circulairement de q positions pour le quadrant q » (DOSSIER §4.5), sens non précisé | Au pilote j et au quadrant q, la voie fine prend le bit de la voie P0 de même orientation du pilote **(j + q) mod 16** (H2 ← H, V2 ← V, D2 ← D) : chaque quadrant voit la même séquence avancée de q. |
| Repère | Pixel P1 (X, Y) = enfant `2·(Y%2) + X%2` de la sous-cellule P0 (X/2, Y/2). |
| Affectation des bits | Position intérieure k < 768 → bits 4k..4k+3 du mot de 384 octets (MSB-first), aux quadrants 0..3. |
| Voie fine inactive | Coefficients du deuxième étage nuls sur toute la tuile, pilotes compris. |

### Contrats voisins

- Nom du manifeste : le caractère NUL est **refusé** (écart assumé à l'oracle, qui ne le teste
  pas) car il rendrait la frontière nom/bourrage ambiguë (`crates/wire/src/manifest.rs`,
  `check_name`).
- Horodatage d'image : `Option<FrameTimestamp>` avec origine (mesuré / dérivé d'une cadence
  déclarée) au lieu du `timestamp_ns: u64` du croquis de RECHERCHE_V3 §10.2, qui ne distinguait
  pas « inconnu » de « 0 » (`crates/phy/src/frame.rs`).

## Alternatives examinées

- Damier en parité locale (coordonnées de tuile, lettre du DOSSIER §4.1) : équivalent (même
  image) ; le code calcule en parité globale pour éviter une dépendance à l'origine des tuiles,
  ce qui s'écarte de la lettre du DOSSIER sans changer l'image produite.
- Voie inactive avec pilotes actifs : rejeté, le récepteur tenterait RS sur du bruit.
- P1 avec décalage (j − q) mod 16 : rejeté arbitrairement ; aucune mesure ne départage les deux.
- Tenues conservant le rapport 1:2 à toute fréquence (hold_detail = round(f/20), hold_b =
  2·hold_detail) : NON ÉVALUÉ.

## Écarts au DOSSIER / RECHERCHE

- **P1 incomplet** : seul le modulateur P1 (et la lecture idéale `read_ideal_fine`) existe. Ni
  démodulateur P1 sur capture, ni ordonnancement des voies fines (ESI 0x800000 + (3e + lane2)·R + j,
  DOSSIER §4.5) ne sont implémentés : aucune occurrence de cette plage d'ESI dans le code. Le
  format bulk V2 existe dans `vq-wire` (`BulkV2`) et le récepteur accepte des symboles entiers
  (`Receiver::ingest_symbol`).
- **P0-S** (3 × 2 tuiles, DOSSIER §4.1) : non implémenté ; `RxProfile` (`crates/phy/src/rxprofile.rs`)
  prépare l'ajout d'autres profils.
- Les seuils de décision et la LUT n'ont été validés que sur canal **simulé** (`vq-sim`, préréglages
  non calibrés sur un matériel) et sur captures d'écran GDI (`research/reports/M3_desktop.md` §4) ;
  aucun corpus de captures caméra réelles.

## Preuves

- `crates/phy/tests/oracle_p0.rs` (`canvas_matches_python_oracle`, `marker_corners_match_opencv_detection`).
- Haar : tests unitaires de `crates/phy/src/haar.rs` (16 états de la fixture V1, 65 536 états
  récursifs) ; `python reference_vectors.py --check` et `python research_vectors.py --check`
  → PASS (exécutés le 2026-12-02 pour ce document).
- `crates/phy/tests/demod_t04.rs`, `crates/phy/tests/demod_channel.rs` (simulation).
- `crates/sched/tests/broadcast.rs` (`holds_6_and_3_at_60hz_and_row_major_tiles`,
  `holds_12_and_6_at_120hz`, `missed_presentations_prolong_without_skipping_packets`,
  `inactive_lanes_stay_empty_and_config_is_validated`,
  `broadcast_without_lane_b_requires_laboratory_mode`).

## Conséquences

- Un second implémenteur (oracle indépendant, autre plateforme) doit reprendre ces choix pour
  produire des pixels identiques ; ils ne figurent pas dans les fixtures du kit, sauf ce que
  `docs/spec/fixtures/v1.json` contraint déjà.
- Les seuils `erasure_threshold`/`max_erasures` et ceux des conseils Android (3 et 5 px par
  macro-cellule, CRC B < 30 %, `research/reports/M3_android.md` §7) restent à calibrer sur matériel.
