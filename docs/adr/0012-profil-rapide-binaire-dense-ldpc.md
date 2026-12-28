# ADR 0012 : Profil rapide FF1 (binaire dense 2 px, LDPC souple aligné sur les symboles RaptorQ, transport P0 inchangé)

Date : 2026-12-03 ; Statut : accepté comme cadre de réalisation du profil rapide. Rien n'est
implémenté (à la rédaction ; depuis, le même jour : lots L1 et L3, lot des hauts rendements et lot
L4, voir les sections finales « Précisions du lot L3 », « Décisions après le lot des hauts
rendements » et « Précisions du lot L4 » ; le 2026-12-04 : lots L5 et L6 et leur intégration,
sections « Précisions du lot L5 », « Précisions du lot L6 » et « Intégration des lots L5 et
L6 », puis leur relecture adverse, section « Relecture adverse des lots L4 à L6 »). **Aucun débit de ce document n'est une mesure de transfert** : chaque chiffre est
MESURÉ (fichier cité), REJEU (hors ligne, sur une capture réelle), SIMULATION, SYNTHÉTIQUE,
CALCUL (arithmétique explicite) ou HYPOTHÈSE (à vérifier). P0 n'est pas modifié et reste la
référence fonctionnelle.

## Contexte

### Ce que la première mesure physique établit (préliminaire)

Source : `research/reports/LAB_seance1_premier_contact.md` (§1, §2, §4, §4 bis) et ses pièces
`research/reports/data/lab_seance1_20261203/`. Une rafale (A-d1), une visite de 6 états (≈ 0,4 s) par
condition, écran interne 3200 × 2000 (115,8 Hz mesurés), Galaxy S24+ posé à 32 cm, capture YUV
3840 × 2160 à 30 i/s, pose 8 ms, ISO 77.

- MESURÉ (`A-d1-complet/check.txt`) : 386 images sur 386 verrouillées, 348 identifiées, 0,922 pixel
  capteur par pixel d'écran, résidu d'homographie 1,18 px, décalage d'obturateur déroulant
  6,541 ms, 30,000 i/s sans image perdue, **rapatriement 4,5 Mio/s** (671 s pour 3 Gio).
- MESURÉ (rapport §4, RS dur, octets vérifiés par CRC) : binaire 3 px 359,8 Kio/s
  [147,0 ; 537,1], binaire 4 px 342,7 [200,2 ; 357,6] ; binaire 2 px : 0.
- REJEU à bits connus (rapport §4 et §4 bis ; `codes.csv` du jeu complet, hors dépôt :
  `D:/dev/VORQALUX/work/lab/seance1-20261203/A-d1/codes/codes.csv`) pour le binaire 2 px, entrelacement
  « etat », LLR gaussiens étalonnés sur les états de parité opposée, meilleure observation de
  chaque état, décodeur flottant du labo :

  | Code | `bin-c2-rs` (blocs bons / 408, itérations moyennes) | `bin-c2` | Kio/s (ponctuel [borne basse par états]) |
  |---|---|---|---|
  | LDPC(16128, 5376), 1/3 | 408, 5,49 | 407, 5,96 | 649,1 [395,7] et 649,7 [395,1] |
  | LDPC(16128, 8064), 1/2 | 396, 16,4 | 345, 18,9 | 945,0 [559,9] et 826,1 [437,4] |
  | LDPC(16128, 8064), 1/2, **sans** entrelacement | 251 | 295 | - |
  | LDPC(16128, 10752), 2/3 | 0 | 0 | 0 |

  Binaire 3 px (`bin-c3-rs`, 180 blocs) : 1/2 décode 180 / 180 (3,28 itérations), 2/3 décode
  180 / 180 (5,14 itérations).
- MESURÉ (`A-d1-complet/codes/gmi.csv`, par symbole OBSERVÉ) : `bin-c2` GMI gaussienne 0,629
  (`s_opt` 0,838), GMI histogramme 0,664, 6 443 325 cellules observées sur 6 615 000 affichées
  (97,4 %) ; `bin-c2-rs` 0,657 (`s_opt` 0,819), 0,691, 6 169 100 observées (93,3 %) ; `bin-c3-rs`
  0,853 et 0,926. Information mesurée du binaire 2 px : 1 246,8 Kio/s pour 2 018,7 affichés, soit
  **0,618 bit par cellule affichée** (CALCUL).
- MESURÉ (`telephone_softfec/speed.csv`, canal SYNTHÉTIQUE, un fil, Galaxy S24+, `vq-softfec`) :
  chemin produit `bloc_lot16` (débrouillage et CRC compris) : LDPC(16128, 5376) 19,90 Mbit/s codés
  au seuil (19,66 itérations) et 61,41 à +1 dB (7,95 itérations) ; LDPC(16128, 8064) 14,86 au seuil
  (22,45 itérations) et 54,04 à +1 dB. Le cœur entier nu `entier_lot16` donne 27,3 / 70,0 et
  17,6 / 56,3. Écriture du stockage : 1 132 Mio/s (rapport §2).
- MESURÉ (`probe.json`) : 4080 × 3060 (champ actif complet, 4:3) offert à 30 i/s
  (`min_frame_duration_ns` 33 331 760), non essayé ; réduction de bruit et netteté réglables
  jusqu'à `OFF`.
- MESURÉ (rapport §4) : étages Haar à 1 px perdus (−20 à −43 dB) ; aucun avantage des ondelettes
  à cette résolution.

### Réserves qui pèsent sur toute la suite

- **Étalonnage à bits connus** : l'écart avec un étalonnage aveugle n'a jamais été mesuré
  (`research/lab/docs/CODES.md` §9.5). Le succès d'un bloc est jugé par oracle.
- **Le palier 500 n'est pas établi, même en rejeu** : au rendement 1/3, la borne basse
  conservatrice par états vaut 395,7 et 395,1 Kio/s (6 états). Il faut au moins 13 états sans
  échec pour que m/(m + 1,96²) × 649,1 ≥ 500 (CALCUL).
- Fenêtres de 0,4 s ; 25 % d'états prolongés par l'émetteur (PC chargé) ; HDR actif ; aucun état
  propre en une image dans 11 des 14 conditions codées ; 34 à 38 images non identifiées.
- Énigme non expliquée : `bin-c2` a deux images exploitables par état avec ≈ 97 % de rangées
  propres (`A-d1-complet/analyse/frames.csv`, index 346 à 358) et perd 15 % de ses blocs à 1/2 ;
  `bin-c2-rs` n'en a qu'une pour plusieurs états (index 141 à 153, dont 145, 147, 149, 151 sans
  rangée propre) et en perd 3 %. La couverture n'explique pas les pertes.

### Briques disponibles

- Labo : format lab-frame v2 (`research/lab/docs/FORMAT.md` §3 à §5, `research/lab/crates/vq-lab-core/src/layout.rs`),
  verrouillage, règles, recalage, égalisation (`frontend.rs`, `equalize.rs`), LLR (`llr.rs`,
  `softcode.rs`), évaluation hors ligne `vqlab codes` (longueurs et rendements libres tant que
  n est divisible par le dénominateur), exigences pour le transport (`research/lab/docs/CODES.md` §9).
- Produit : `vq-softfec` (ADR 0011, branchée nulle part) ; `vq-rx` sait déjà ingérer des symboles
  entiers : `Receiver::ingest_symbol(tag, block, esi, &[u8; 256])` et `ingest_manifest`
  (`crates/rx/src/receiver.rs` l. 330 et 350) ; `vq-fountain` (T = 256) ; `vq-content` ; `vq-sched`
  (P0, `joint`, ADR 0010) ; émetteur wgpu à file de pré-calcul (`apps/desktop/src/emission.rs`) ;
  récepteur Android Camera2.

### Erreurs relevées dans les propositions et corrigées ici (vérifiées dans le code)

| Affirmation | Correction | Preuve |
|---|---|---|
| Budget LDPC du téléphone avec `entier_lot16` (17,6 / 56,3 Mbit/s à 1/2) | Le produit passera par `BlockCodec` : `bloc_lot16`, 14,86 / 54,04 à 1/2, 19,90 / 61,41 à 1/3 | `telephone_softfec/speed.csv` |
| Un bloc en échec coûte « ≈ 2,3 fois » un bloc moyen | Un lot de 16 itère tant qu'UNE voie n'a pas convergé, jusqu'à 50 : à 3 % puis 15 % de blocs perdus, 39 % puis 93 % des lots vont à 50 itérations (CALCUL, 1 − 0,97¹⁶, 1 − 0,85¹⁶) | `crates/softfec/src/int.rs` l. 158 |
| Recalage par pilotes : ≈ 1,1 M échantillons, une fois par état | ≈ 17 500 pilotes × 130 positions ≈ 2,3 M échantillons bilinéaires **par image** (tuiles de 192 px, `max_align_refs` 256), en `rayon::par_iter` | `analyze.rs` l. 102 et 1264, `frontend.rs` l. 764 |
| ε ≥ p/(1 − p) suffit | Sans marge de dispersion, environ un chunk sur deux ne finit pas en un passage ; ε est dimensionné ici à 3 σ (table D5) | CALCUL |
| 0,64 bit par cellule (1 246,8 / 2 018,7) | 0,618 | CALCUL |
| Rapport rendement / GMI au bord ≈ 0,74 | Rapporté aux cellules AFFICHÉES : 0,5 / (0,691 × 0,933) ≈ 0,78 (hist), 0,5 / (0,657 × 0,933) ≈ 0,82 (gauss) | CALCUL sur `gmi.csv` |
| Surcoût Merkle « / 1,011 » | 32 × 9 / 262 144 = 0,11 % ; avec l'arrondi de K, fraction utile 262 144 / (1 026 × 256) = 0,998 | CALCUL |
| Marqueurs ArUco d'ID 8 à 11 « détectés par vq-phy » | `vq_phy` ne connaît que les IDs 0..3 ; le `Locator` du labo ignore `id ≥ 4` | `crates/phy/src/aruco.rs` l. 1 et 33-34, `frontend.rs` l. 187 |
| « Chaque rangée a au moins une observation pure » | Contredit : 93,3 % des cellules observées pour `bin-c2-rs` | `gmi.csv` |
| 10,6 à 11,45 ms de détection « borne mesurée » | Démodulation P0 complète sur des images RENDUES ; le `Locator` du labo relance une détection permissive si un marqueur manque : pire cas sur vraies images non mesuré | `M3_ffi_arm.md` §5.2-5.3, `frontend.rs` l. 145-150 |
| Rapatriement ≈ 14 Mio/s, ≈ 39 Go libres sur D: | 4,5 Mio/s mesurés sur le jeu complet ; 35 Go libres (relevé du 2026-12-03) | `A-d1-complet/check.txt` |
| 500 Kio/s « avec marge, base mesurée » | Ponctuel seulement ; borne basse 395,7 | `codes.csv` |
| « 1,6 million de cellules par état » | 1 120 000 cellules de 2 px dont 17 500 pilotes, soit 1 102 500 de données (`symbols_per_state` de `gmi.csv`) ; 1 282 050 avec M = 12 | CALCUL |
| Bit « mire » pris sur un bit libre de l'octet [3] (proposition 2) | L'octet [3] y est entièrement occupé | - |
| Le seul moyen d'éviter le conteneur de 263 octets serait un T variable | Ajuster n pour que la charge vaille m × 256 + en-tête garde T = 256 et vq-rx | `crates/softfec/src/code.rs` l. 109 |
| STATUS.md : « un cœur suffit pour 1 Mio/s au rendement 1/2 » | Vrai seulement loin du seuil ; au seuil, `bloc_lot16` donne 14,86 < 16,8 Mbit/s requis, et moins encore avec des lots à 50 itérations | ci-dessus |

## Décision

### Vue d'ensemble

```
ÉMETTEUR (apps/desktop, --profile fast)
fichier → vq-content (chunks 256 Kio, Merkle) → ManifestV1 → vq-fountain (T = 256)
  → vq-sched::FastCarousel (une voie, W = 64, ε par code, rattrapage ρ)
  → vq-fast : bloc j de l'état s = en-tête 8 o + m symboles → BlockCodec (CRC32C, LDPC,
    brouillage graine(étiquette, s, j)) → permutation π des cellules → plan R8 FF1
  → wgpu (chemin exact existant), tenue 8 rafraîchissements

RÉCEPTEUR (vq-ffi FastSession, Camera2 YUV 3840×2160, plan Y seul)
[front ×2] marqueurs, homographie, bandeaux, règles (pureté par rangée), recalage amorti,
           échantillonnage, égalisation → valeurs souples
[assemblage] union des rangées propres (+ moyenne si L1 la valide) par état, horodatage capteur
[étalonnage] table y → LLR i8 apprise sur cellules connues, π⁻¹
[LDPC ×2]  BlockCodec::decode_batch_into (16) → charges vérifiées par CRC
[rx]       vq-rx INCHANGÉ : ingest_manifest / ingest_symbol → journal, Merkle, SHA-256
```

### Base retenue et greffes

Deux jurés sur trois (temps réel, validation) placent la proposition « VQF-1 » (risque minimal)
en tête ; le troisième (unidirectionnel) préfère « FF1 » (réutilisation). La décision prend le
**cadre de VQF-1** : codes, trame et entrelacement mesurés comme référence de comparaison,
premier lot de rejeu sans toucher `research/lab/`, transfert enregistré puis décodé hors ligne avant le
temps réel, ε à 3 σ, amorçage de la géométrie. Elle y greffe le **format de FF1** : codes à charge
alignée, bandeau, moyenne des observations avec tables par nombre d'observations, bits de
bourrage connus, fenêtre de 64 chunks, manifeste à chaque état. De « F1 » (débit maximal) elle
prend le calcul de couverture, la file d'images côté Android, la dégradation graduée, la rafale
R0 et le diagnostic r/GMI (corrigé). Le profil garde le nom FF1 (octet de version 0xF1).

Désaccords tranchés :

| Point | Propositions | Tranché | Pourquoi |
|---|---|---|---|
| Correspondance bloc LDPC ↔ symboles | FF1 : n ajusté, m symboles entiers ; VQF-1 : LDPC(16128) + entrées de 263 o à cheval ; F1 : k fixe 8 304 | **n ajusté** (k = 96 + 2 048·m), validé en rejeu avant d'être figé | Ni gaspillage (3,6 %) ni amplification des pertes (≈ 1,39) ; longueurs 18 720 et 16 576 proches des 16 128 mesurés (k fixe 8 304 donne n = 24 912 à 1/3, plus éloigné) |
| Organisation du code | FF1 : déplacer le labo dans une crate produit ; VQF-1 : copier ; F1 : nouvelle crate | **Porter (copier et adapter) dans `crates/fast`**, `research/lab/` intact ; équivalence prouvée par un outil de rejeu hors workspace | Le labo est en cours de modification (phase 3d) ; précédent `crates/softfec/labref` ; la déduplication est reportée |
| Marqueurs | 0..3 (FF1, VQF-1) ; 8..11 (F1) | **0..3** | Seul détecteur éprouvé (386 / 386) ; 8..11 exige de modifier `vq_phy` |
| Module M | 20 (FF1, VQF-1) ; 12 (F1) | **20 en v1**, M annoncé dans le bandeau, 12 = paramètre | M = 12 n'a jamais été filmé |
| Bandeau | 20 o RS(32,24) centré ; 32 o RS(48,36) | **20 o RS(32,24), ancré à x = 10M** ; amorçage par énumération en secours | Codage éprouvé ; centré, il dépend de L inconnu (`layout.rs` l. 112) |
| Fenêtre | W = 64 ; W = 16 | **W = 64** | Un état perdu coûte ≈ 0,25 % à chaque chunk au lieu de ≈ 1 % ; pause tolérable ×4 |
| Réserve fontaine | p/(1 − p) ; 3 σ | **3 σ + provision de rafales** | Corrigé ci-dessus |
| Manifeste | chaque état ; un état sur deux | **chaque état** | Démarrage dès le premier état décodé ; coût 0,6 % |
| Étalonnage | pilotes + bourrage ; dirigé par la décision ; EM puis rétroactif | **ancré sur les cellules connues** ; décision dirigée et EM en options mesurées, avec garde-fou | Pas de boucle de rétroaction instable ; le choix revient au lot L1 |
| Combinaison d'images | moyenne (FF1, F1) ; union « plus pure » (VQF-1) | **union toujours ; moyenne si L1 la valide**, sinon « plus pure » | Gain inconnu, bruit possiblement corrélé entre images |
| Rampes | gardées ; supprimées (+7,5 %) | **gardées en v1** | Diagnostic HDR et photométrique ; gain non mesuré |
| 4080 × 3060, tenue 6 | leviers du palier 1 Mio/s | **mesurés en séance A**, hors v1 | Aucune mesure |

### Décisions numérotées (réponses aux dix questions)

Chaque décision sépare ce qui est **DÉCIDÉ** maintenant, les **PARAMÈTRES** (et la mesure qui les
fixera) et ce qui est **REPORTÉ**.

#### D1 : Trame affichée FF1

DÉCIDÉ :
- Géométrie lab-frame v2 (`FORMAT.md` §3) rendue à la résolution exacte de l'écran L × H :
  marqueurs ArUco `DICT_4X4_50` IDs 0..3 (`vq_phy::aruco`), anneaux 8M, bandeaux haut et bas de
  64 × 4 cellules M, rampes, règles gauche et droite à 12 bandes, zone de données
  `[10M, L − 10M) × [10M, H − 10M)`, grille de cellules de c px centrée, pilotes au pas de 8
  (1/64 des cellules, `FORMAT.md` §5.1).
- Seul changement géométrique : **bandeaux ancrés à x ∈ [10M, 74M)** (au lieu de
  `⌊(L − 64M)/2⌋`). Leur position ne dépend plus que de M, mesuré par le côté des marqueurs
  (6M). L × H × M exacts sont lus dans le bandeau, puis la géométrie est recalculée.
- On n'étend pas la trame P0 : 208 × 112 macro-cellules fixes et voies Haar
  (`crates/phy/src/profile.rs`) ne portent pas le million de cellules mesuré.
- Bandeau : message de 20 octets gros-boutistes, puis CRC32C, puis RS(32, 24) (codage de
  `research/lab/crates/vq-lab-core/src/header.rs`), répété en haut et en bas :

  | Octets | Contenu |
  |---|---|
  | [0] | version 0xF1 (lab-frame écrit 2 : aucune confusion) |
  | [1] | drapeaux : bit 0 = mode mire (charge PRBS publique, aucun fichier) ; bits 1 à 7 écrits à 0 |
  | [2..4], [4..6] | L, H (u16) |
  | [6] | M |
  | [7] | cell_px (4 bits forts) ‖ identifiant de code (4 bits faibles, table D4) |
  | [8..12] | compteur d'état u32, **valeur initiale tirée au hasard à chaque démarrage de l'émetteur** |
  | [12..20] | étiquette `ManifestV1::tag` (0 en mode mire) |

  Avec un seul bandeau lu, un récepteur arrivé en cours de route connaît le profil, la géométrie,
  la cellule, le code et son rendement, le numéro d'état, l'identité du fichier et la graine de
  brouillage de chaque bloc. Pas des pilotes, permutation et modulation binaire sont des
  constantes de FF1 version 1 : les changer change l'octet [0].
- Cellule de 2 px par défaut ; 3 px en repli robuste ; valeur annoncée.
- Niveaux des pilotes et bits de bourrage : générateur du labo (`FORMAT.md` §2) amorcé par
  (étiquette, compteur).

PARAMÈTRES :
- M = 12 (+16,3 % de cellules, CALCUL) : fixé par la séance B (trame FF1 filmée), critère
  « verrouillage et identification aussi bons qu'à M = 20 ».
- Repli de l'amorçage : énumération des (L, H) candidats contrôlée par RS, CRC et champ L × H,
  si l'ancrage ne suffit pas (critère du lot L3 sur trois tailles d'écran simulées).

REPORTÉ : suppression des rampes ; autre dictionnaire de marqueurs ; bandeau plus long.

#### D2 : Temps

DÉCIDÉ :
- 15 états/s nominaux (tenue 8 à 120 Hz). L'écran mesuré à 115,8 Hz donne **14,475 états/s** :
  c'est la base de tous les CALCULS ci-dessous. Règle du labo conservée : jamais plus d'états/s
  que d'images/s.
- Aucune synchronisation. Chaque rangée reçoit son état (gray(compteur mod 64)) et sa pureté par
  les deux règles ; rangée propre si les deux concordent avec une pureté ≥ 0,95 (`FORMAT.md` §4.2 ;
  au récepteur FF1, seuil réglable, défaut 0,70 depuis le 2026-12-12, REC-H-01) ;
  compteur absolu tiré du bandeau de la même moitié, sinon prédit par la pente
  compteur / horodatage capteur (images sans bandeau lisible rattachées ainsi).
- Le récepteur garde **toutes** les rangées propres de toutes les images d'un état (le labo ne
  garde que la meilleure observation, `CODES.md` §2.2). Cellule jamais observée : LLR 0.
- Tout délai se compte en **horodatage capteur**, jamais en heure de traitement. Un état est clos
  dès qu'une image ne montre que des états ≥ s + 2, ou 150 ms (capteur) après sa dernière
  observation. Images hors d'ordre acceptées (deux fils front) ; au plus 4 états ouverts.
- État prolongé : plus d'images, rien d'autre. État sauté ou jamais vu : ses blocs sont des
  effacements que RaptorQ comble. Compteur qui recule ou saute de plus de 2¹⁶ : nouvelle époque
  (états ouverts jetés), ce qui couvre le redémarrage de l'émetteur.

PARAMÈTRES :
- Tenue 6 (19,3 états/s) : fixée par la séance A (couverture et pertes de blocs sur ≥ 100 états).
  (Mis à jour le 2026-12-03 : tenue 8 par défaut ; tenue 6 paramètre EXPÉRIMENTAL de l'émetteur,
  à rejouer sur ≥ 500 états avant adoption ; section « Décisions après le lot des hauts
  rendements », point 3.)
  CALCUL de F1 : fenêtre pure d'une rangée = durée d'état − pose = 61,1 ms à la tenue 8 et
  43,8 ms à la tenue 6, toutes deux > 33,3 ms ; mais ce modèle ignore le balayage du panneau
  (jusqu'à une période de rafraîchissement, 8,6 ms à 115,8 Hz, CALCUL) et son temps de réponse,
  et il est contredit par les 93,3 % de cellules observées. HYPOTHÈSE seulement.
- Délai de clôture (150 ms) : réglé sur la séance A.

REPORTÉ : synchronisation de phase caméra / écran ; plus de 20 états/s.

#### D3 : Valeurs souples, brouillage, entrelacement

DÉCIDÉ :
- Valeur souple : égaliseur local du labo (affine sur les pilotes de 3 × 3 tuiles, `FORMAT.md`
  §5.3).
- LLR : **table y → LLR i8 apprise en aveugle sur les cellules connues** (17 500 pilotes par état
  en 2 px, plus les bits de bourrage connus : 16 740 au rendement 1/3, D4), séparée **par nombre
  d'observations** (1, ≥ 2) et cumulée sur une fenêtre d'états. `LLR_SCALE` 8, saturation ± 127
  (ADR 0011). Choix d'une table plutôt qu'une gaussienne : la GMI histogramme dépasse la GMI
  gaussienne de 5 % (2 px) à 8 % (3 px) et `s_opt` gauss vaut 0,82-0,84 (LLR trop confiants)
  (MESURÉ, `gmi.csv`).
- Chaîne valeur souple → LLR sans fonction de la libm (comptes entiers, logarithme tabulé) pour
  que PC et téléphone produisent les mêmes LLR à partir des mêmes valeurs ; table journalisée.
- **Brouillage obligatoire** (`CODES.md` §9.1) : graine du bloc j de l'état s =
  `mix64(étiquette_u64 ⊕ mix64((s << 16) | j))`, passée à `BlockCodec`. Un bloc lu avec une
  mauvaise identité ne converge pas (TEST, `crates/softfec/tests/block.rs`).
- **Entrelacement obligatoire** : permutation fixe π des cellules de données (Fisher-Yates
  SplitMix64, graine = constante FF1 ⊕ nombre de cellules), identique pour tous les états,
  équivalente à l'entrelacement « etat » du labo. MESURÉ : sans elle, 251 blocs bons sur 408 au
  rendement 1/2 au lieu de 396.

PARAMÈTRES (fixés par le lot L1, méthode et réglages **gelés avant la séance A**, puis jugés sur
ses captures comme jeu de validation) :
- modèle (histogramme, gaussienne, EM à deux composantes), nombre de cases, zones (1 × 1 ou 4 × 4),
  fenêtre (1 à 8 états) ;
- moyenne des observations, ou union seule avec remplacement par l'observation la plus pure ;
- seconde passe dirigée par la décision (bits des blocs décodés), avec garde-fou : utilisée
  seulement si ≥ 90 % des blocs de l'état ont décodé, sinon retour aux seules cellules connues.

Critère : GMI aveugle ≥ 0,97 × GMI histogramme à bits connus.

REPORTÉ : contexte des voisins (mesuré en L1 à titre exploratoire seulement) ; entrelacement entre
états (seuls « aucun » et « etat » ont été mesurés physiquement).

#### D4 : Code

DÉCIDÉ :
- `vq-softfec` `BlockCodec`, décodeur `IntMinSum`, lots de 16, 50 itérations au plus, CRC32C par
  bloc obligatoire (mots faux à syndrome nul observés aussi en 16 128 bits, ADR 0011).
- Codes FF1 à charge alignée : k = 96 + 2 048·m, charge k/8 − 4 = 8 + 256·m octets, construits par
  `LdpcCode::standard` (profils et α par défaut ; contraintes `n % den = 0` et `k % 8 = 0`
  respectées, `code.rs` l. 109, `block.rs` l. 145) :

  | Id | Code | m | Charge | Blocs par état (M = 20 / M = 12) | Bits de bourrage connus (M = 20) | Statut |
  |---|---|---|---|---|---|---|
  | 0 | (18720, 6240), 1/3 | 3 | 776 o | 58 / 68 | 16 740 | réglage S, défaut ; **repli (cadrage inconnu) depuis le 2026-12-03** |
  | 1 | (16576, 8288), 1/2 | 4 | 1 032 o | 66 / 77 | 8 484 | réglage R ; **défaut du produit depuis le 2026-12-03** |
  | 2 | (18088, 10336), 4/7 | 5 | 1 288 o | 60 / 70 | 17 220 | réservé, exploratoire |
  | 3 | (18576, 12384), 2/3 | 6 | 1 544 o | 59 / 69 | 6 516 | **ajouté le 2026-12-03** : réglage T (« 1 Mio/s »), décidé sur REJEU coset, à confirmer en séance B |

  (Ligne de l'identifiant 3 et statuts en gras ajoutés le 2026-12-03 : section « Décisions après
  le lot des hauts rendements ». Les identifiants 4 à 6 sont EXPÉRIMENTAUX, hors de cette table :
  `vq_softfec::FF1_EXPERIMENTAL_CODES`, refusés par le produit.)

  (CALCUL sur 1 102 500 et 1 282 050 cellules de données.) Avec LDPC(16128, ·) et T = 256, le
  rendement 1/3 ne porterait que 2 symboles par bloc de 668 o et le rendement 1/2 que 3 symboles
  par bloc de 1 004 o, soit 23 % de charge perdue sans conteneur (CALCUL).
- Bloc perdu : rien côté émetteur (aucun retour). Côté récepteur : nouveau décodage si une image
  tardive du même état arrive avant clôture ; seconde passe si D3 la retient ; sinon ses m
  symboles sont des effacements pour RaptorQ.

PARAMÈTRES :
- Équivalence des codes alignés et des codes mesurés : lot L1, critère ±1 bloc sur 408 au
  rendement 1/3 (et ±3 % à 1/2) contre LDPC(16128, ·). En cas d'échec : repli sur LDPC(16128, ·)
  avec le conteneur d'entrées de 263 octets de VQF-1 (96,4 % d'efficacité, amplification ≈ 1,39).
- Rendement intermédiaire (4/7 ou autre rendement aligné entre 1/2 et 2/3) : lot L1 (oracle et
  aveugle sur A-d1) puis séance A (≥ 100 états). Il n'est pas le premier levier : à 1/2 le
  rendement est déjà au bord du seuil.
- Plafond d'itérations sous charge (25 ou 30) : son coût en blocs se mesure en L1.

REPORTÉ : messages internes `i16` (plancher du décodeur entier, ADR 0011) ; QC-LDPC ;
réalimentation des voies convergées d'un lot (nécessaire au réglage R, lot L9).

#### D5 : Paquets et transport

DÉCIDÉ :
- Charge d'un bloc : en-tête de 8 octets `[0]` type (0 données, 1 manifeste et données,
  2 bourrage), `[1..4]` ESI du premier symbole (u24), `[4..8]` numéro de chunk (u32), puis m
  symboles de 256 octets du **même chunk, aux ESI consécutifs**. Type 1 : la case 0 porte le
  `ManifestV1` (256 o), les cases 1 à m − 1 des symboles. Le bloc 0 de chaque état est de type 1 :
  173 symboles de données par état à 1/3, 263 à 1/2 (CALCUL : 58 × 3 − 1, 66 × 4 − 1).
  L'étiquette n'est pas répétée : bandeau et graine de brouillage la portent.
- Inchangé : `ManifestV1`, chunks de 256 Kio, Merkle, `vq-content`, `vq-fountain` (T = 256,
  K = 1 026 pour un fichier de 100 Mio), `vq-rx` (aucune modification d'API : `ingest_symbol`,
  `ingest_manifest`, persistance, reprise, accord avant écriture, SHA-256 final) et les invariants
  d'`ARCHITECTURE.md` §5 (la voie unique couvre tout l'objet).
- `vq-sched` : `FastCarousel`, une voie, sans fragments ; fenêtre de **W = 64 chunks** ; le bloc j
  de l'état s prend m ESI consécutifs du chunk (base + rang) mod W ; chaque passage émet
  ⌈(K + 2)(1 + ε)/m⌉ blocs par chunk ; réparations neuves à chaque tour (comme `joint`, ADR 0010) ;
  servi par `TxSession::next_group(m)`. P0 et `joint` intacts. (Réalisé au lot L4 sous la forme
  `TxSession::symbols_into(chunk, premier ESI, m cases)` ; précisions et ambiguïtés tranchées :
  section « Précisions du lot L4 ».)
- Réserve ε dimensionnée à 3 σ (CALCUL, K = 1 026, il faut K + 2 symboles, blocs perdus
  indépendants) :

  | Blocs perdus p | ε, m = 3 (1/3) | ε, m = 4 (1/2) | ε, m = 5 (4/7) | ε, m = 6 (2/3, réglage T, ajout du 2026-12-04) |
  |---|---|---|---|---|
  | 0 % | 0,3 % | 0,2 % | 0,4 % | 0,6 % |
  | 1 % | 3,2 % | 3,3 % | 3,8 % | 4,1 % |
  | 3 % | 6,4 % | 6,8 % | 7,7 % | 8,2 % |
  | 5 % | 9,6 % | 10,3 % | 11,1 % | 11,7 % |
  | 15 % | 25,7 % | 27,1 % | 28,2 % | 29,8 % |

  Colonne m = 6 ajoutée après la relecture adverse des lots L4 à L6 (même CALCUL que les autres
  colonnes, `research/reports/data/ff1_L4/d5_regle.csv`) : à 3 σ, ε = 10 % couvre 4,1 % au réglage T ; seuil couvert en UN passage pour le fichier entier (SIMULATION, 30 Mio, W = 128, 30
  graines, `research/reports/data/ff1_L4/seuils_m6.csv`) : au réglage T, ε = 10 % couvre ≈ 4 % de
  blocs perdus indépendants (30 / 30 à 4 %, 19 / 30 à 5 %) et ε = 6 % ≈ 2 % (30 / 30 à 2 %,
  7 / 30 à 3 %) ; aux réglages S et R, ε = 10 % donne 28 / 30 et 29 / 30 à 5 %.

PARAMÈTRES :
- ε par code. **Défaut provisoire 10 %** (confirmé ou corrigé par le lot L4 : section « Précisions
  du lot L4 ») : au réglage S, il couvre 5 % de blocs perdus
  indépendants (CALCUL à 3 σ pour un chunk ; au réglage T, ≈ 4 % seulement : colonne m = 6
  ci-dessus), ou 1 % plus ≈ 1,8 s cumulées d'états abandonnés par passage de fenêtre (CALCUL :
  377 blocs émis par chunk, 353 nécessaires à 1 %, 58 blocs par état répartis sur 64 chunks).
  Fixé par la simulation logique du lot L4 avec le motif réel d'effacements exporté par L1, puis
  par les pertes aveugles de la séance A.
- Voie de rattrapage : part ρ des cases de chaque état (0, 5 ou 10 %) servant des réparations
  fraîches aux chunks déjà passés, à revisite décroissante (W, 2W, 4W…), contre la fin qui
  traîne d'un tour entier (≈ 180 s pour 100 Mio au réglage S, CALCUL). Fixée par L4 (durée de la
  queue 95 % → fin). Côté émetteur seulement : aucun changement de format.
- Tampon avant manifeste confirmé : 4 Mio par défaut (`crates/rx/src/limits.rs` l. 67), soit ≈ 7 s
  à 570 Kio/s (CALCUL). Pour FF1 : 32 Mio en mémoire, sans écriture disque avant l'accord
  (invariant conservé). Mémoire vérifiée au lot L8.

CALCUL de durée d'un tour pour 100 Mio (400 chunks) : 400 × 1 026 × 1,10 / (173 × 14,475) = 180 s
au réglage S ; 115 s au réglage R avec ε = 6,8 %.

REPORTÉ : T variable ; réparation inter-chunks ; redondance incrémentale (parité supplémentaire
émise plus tard) contre l'effet de falaise d'un rendement fixe.

#### D6 : Récepteur temps réel sur le téléphone

DÉCIDÉ :
- Camera2 YUV 3840 × 2160 à 30 i/s, plan Y seul passé sans copie (ByteBuffer direct et
  `rowStride`), pose 8 ms, ISO et mise au point manuels, réduction de bruit et netteté à `OFF`
  (réglables, `Camera2Source.kt` l. 610), paysage, téléphone sur support. Guide de cadrage :
  pixels capteur par cellule et rotation écran / capteur (les règles exigent des lignes capteur
  parallèles aux rangées de l'écran, `FORMAT.md` §4.2).
- Le `LatestSlot` à une place (`Camera2Source.kt` l. 184) devient une file de 3 images et
  `MAX_IMAGES` passe de 4 à 6 (l. 881) : deux fils front qui gardent chacun une image l'exigent.
- Fils à grain grossier, sans fork-join par image (sur l'Exynos 2400, la démodulation parallèle
  est 2 à 4 fois plus lente, STATUS.md « Constats ») : caméra ; front ×2 (images en alternance) ;
  étalonnage et désentrelacement ; LDPC ×2 ; ingestion `vq-rx` existante.
- Recalage par pilotes amorti : homographie **figée** et champ de décalages recalculé une image
  sur N, suivi de la dérive par les marqueurs.
- Quand le téléphone ne suit pas (l'émetteur ne ralentira jamais), dans l'ordre : (1) ne jamais
  bloquer la caméra ; (2) jeter d'abord une image dont toutes les rangées sont déjà couvertes (on
  perd la moyenne, pas les données) ; (3) plafonner les itérations LDPC et supprimer la seconde
  passe ; (4) abandonner l'état ouvert le plus ancien en entier. Chaque abandon est compté dans
  l'entonnoir (`docs/TRACE_FUNNEL.md`) et affiché ; aucun compteur factice.

PARAMÈTRES (fixés par le banc sur l'appareil du lot L6 puis le lot L8) : N du recalage ; nombre
de fils par étage et affinité par classe de cœur ; plafond d'itérations ; taille des files.

REPORTÉ : 4080 × 3060 dans l'application produit (absent de `CaptureModes.TARGET_SIZES`,
`CaptureModes.kt` l. 35) tant que la séance A ne l'a pas justifié.

#### D7 : Chemin vers les paliers

Voir le tableau « Débits visés ». DÉCIDÉ : **le réglage S (2 px, M = 20, 1/3, 3840 × 2160,
tenue 8) est le réglage par défaut et vise 500 Kio/s avec marge** (remplacé le 2026-12-03 : défaut
R, repli S, réglage T pour 1 Mio/s ; section « Décisions après le lot des hauts rendements ») ;
le réglage R (1/2) n'est proposé que si la séance A montre ≤ 3 % de blocs perdus en aveugle sur
≥ 100 états. 1 Mio/s n'est **pas atteignable au rendement 1/2 avec M = 20** : plafond
949,9 Kio/s sans aucune perte (CALCUL ; écran à 115,8 Hz). Il demande deux leviers parmi : M = 12, tenue 6, rendement > 1/2, capture
4080 × 3060 cadrée en largeur. PARAMÈTRE : le choix, après la séance A (tenue 6, 4080 × 3060)
et la séance B (M = 12).

#### D8 : Validation sans nouvelle séance

DÉCIDÉ :
- **Dès maintenant, par rejeu de A-d1**
  (`D:/dev/VORQALUX/work/lab/seance1-20261203/A-d1/capture/s1_A-d1_091552/`, bits connus) : codes
  alignés contre LDPC(16128) et rendements intermédiaires (oracle, outil existant) ; front produit
  contre `vqlab analyze` ; étalonnage aveugle contre oracle ; union et moyenne des observations ;
  décodeur entier contre flottant ; permutation π ; récupération des images non identifiées ;
  dérive du recalage d'une image à l'autre ; motif réel de succès des blocs réinjecté dans le
  transport ; coût par étage sur PC, puis sur le téléphone avec des images A-d1 poussées
  (téléphone, sans séance de capture).
- **Exige une nouvelle capture de mire du labo (séance A)** : borne basse du palier 500 sur des
  centaines d'états ; validation de l'étalonnage gelé sur des données neuves ; tenue 6 ; HDR coupé ;
  4080 × 3060 ; prolongations de l'émetteur sur PC au repos. Contenu exact : section « Prochaine
  séance physique ».
- **Exige une capture de trames FF1 du produit (séance B)** : bandeau ancré et amorçage sur vraie
  image, brouillage et CRC réels, M = 12, premier fichier décodé hors ligne jusqu'au SHA-256.
- **Exige un transfert physique complet (séance C)** : temps réel, chaleur, abandons, ingestion
  `vq-rx` au rythme requis, débit soutenu sur 100 Mio, coupure et reprise.

#### D9 : Lots

Voir « Lots de réalisation ». Le risque principal (étalonnage aveugle) est levé en premier, sur
A-d1, avant toute construction.

#### D10 : Ce que FF1 ne fait pas

- Ondelettes (Haar P1) : étages à 1 px perdus, aucun avantage observé.
- Multi-récepteurs à plusieurs résolutions : en SIMULATION, `bin-c2` tombe à 0 en 2560 × 1440
  (`CODES.md` §10.5). FF1 vise un récepteur 4K posé ; P0 reste le profil universel.
- Couleur : chrominance 4:2:0 sous-échantillonnée (inutile à 2 px), HDR, photométrie NOT RUN.
- PAM : PAM4 et PAM8 4 px mesurés à 493,0 et 486,5 Kio/s, sous le binaire 2 px.
- Rendement adaptatif : impossible sans retour ; l'opérateur choisit le réglage.
- Téléphone tenu à la main ; modes 60 i/s (1080p, trop peu de pixels).

Aucune porte fermée : octet de version, drapeaux et identifiant de code réservés ; R1-R13
conservés ; le labo garde son évaluation.

## Budget temps réel (réglage S, 30 images/s, 14,475 états/s)

| Étape | Charge | Coût | Statut |
|---|---|---|---|
| Détection des marqueurs | 30 images/s | ≤ 10,6 ms/image sur images P0 rendues 3584 × 2048 ; 2 à 4 ms avec suivi par région ; pire cas réel (détection permissive) inconnu | MESURÉ (rendu) / HYPOTHÈSE |
| Bandeaux et règles | 30 images/s | < 1 ms/image | HYPOTHÈSE |
| Recalage par pilotes | ≈ 2,3 M échantillons par image dans le labo | une image sur N ; dérive mesurée en L1 | CALCUL / PARAMÈTRE |
| Échantillonnage | 1,12 M cellules/image, 33,6 M/s si toutes les images sont lues | 5 à 25 ns/cellule : 5,6 à 28 ms/image, 0,17 à 0,84 cœur | HYPOTHÈSE (banc L6) |
| Égalisation, table de LLR, π⁻¹ | 1,1 M accès dispersés par état dans une table de 4,4 Mo, ≈ 16 M/s | 4 à 9 ns/accès : 0,06 à 0,15 cœur | HYPOTHÈSE |
| LDPC | 58 × 18 720 × 14,475 = 15,7 Mbit/s codés | `bloc_lot16` 1/3 : 19,9 (seuil) à 61,4 (+1 dB) Mbit/s par fil ; données réelles à 5,5-6,0 itérations ; ≈ 4 % de lots touchés par un échec à 0,25 % de pertes : 0,26 à 0,79 fil, **2 fils réservés** | MESURÉ (synthétique) / CALCUL |
| LDPC, réglage R | 66 × 16 576 × 14,475 = 15,8 Mbit/s | 14,86 au seuil ; ≈ 6,7 par fil si les lots vont à 50 itérations (14,86 × 22,45 / 50) : jusqu'à 2,4 fils | CALCUL |
| RaptorQ | ≈ 2,3 chunks/s | 91-129 Mio/s par bloc : < 1 % d'un cœur | MESURÉ (`M3_ffi_arm.md` §5.1) |
| Ingestion `vq-rx` | 2 500 (S) à 3 800 (R) symboles/s, journal et validations | jamais mesurée sur l'appareil ; P0 physique ≈ 60/s ; ≈ 18 000/s en logique sur serveur (100 Gio à 4,4 Mio/s) | HYPOTHÈSE (banc L6) |
| SHA-256, Merkle, écriture | ≈ 0,6 Mio/s | 648-758 et 1 132 Mio/s disponibles | MESURÉ |

Total : ≈ 1,5 à 3,5 cœurs (HYPOTHÈSE), sur des classes de cœurs non identifiées dans le dépôt ;
le banc doit mesurer chaque étage par classe de cœur, avec affinité, en régime thermique établi
(29 → 36,6 °C en 12 min avec P0, STATUS.md). Mémoire (CALCUL) : images 6 × 12,4 Mo (YUV
3840 × 2160) = 75 Mo ; accumulateurs 4 états × 1,12 M × 3 o = 13 Mo ; π 4,4 Mo ; LLR 4 × 1,1 Mo ;
LDPC ≈ 1,6 Mo par fil ; tampon avant manifeste 32 Mo ; `vq-rx` (fenêtre de 64 chunks) à mesurer.
Ordre de grandeur < 200 Mo. Non vérifiés : 30 i/s en 3840 × 2160 avec l'aperçu actif
(`Camera2Source.kt` l. 136 ouvre un aperçu en plus de l'ImageReader) ; l'application du labo a
tenu 30,000 i/s sans perte en 3840 × 2160 (`check.txt`).

## Débits visés (CALCUL, aucun n'est mesuré)

Kio/s utiles = symboles de données par état × 256 × 14,475 / (1 + ε) × 0,998 / 1 024, avant pertes
non couvertes par ε. À 14,0 états/s effectifs (bas de la plage mesurée), retirer 3,3 %.

| Réglage | Paramètres | Symboles / état | Brut symboles | Utile | Base et statut |
|---|---|---|---|---|---|
| **S (palier 500)** | 2 px, M = 20, 3840 × 2160, (18720) 1/3, ε = 10 % | 173 | 626,0 | **568** (549 à 14,0 états/s) | REJEU oracle de LDPC(16128, 5376) : 408 / 408 et 407 / 408, borne basse 395,7 ; aveugle non mesuré. Établir 568 par la borne basse demande ≥ 29 états sans échec (CALCUL) |
| R | 2 px, M = 20, (16576) 1/2 | 263 | 951,7 | 889 (ε = 6,8 %, p ≤ 3 %) ; 747 (ε = 27,1 %, p = 15 %) | REJEU oracle de LDPC(16128, 8064) : 3 % et 15 % de blocs perdus selon la visite |
| R+ | M = 12, 1/2 | 307 | 1 111,0 | 1 038 (ε = 6,8 %) | ESPÉRÉ : M = 12 jamais filmé, ≤ 3 % de pertes requis |
| R++ | M = 12, 4/7 | 349 | 1 262,9 | 1 146 (ε = 10 %) | ESPÉRÉ : 4/7 jamais rejoué sur capture réelle (SIMULATION : LDPC(16128, 9216) 815 / 816, `CODES.md` §10.3) |
| R-t6 | M = 20, 1/2, tenue 6 (19,3 états/s) | 263 | 1 269 | 1 186 (ε = 6,8 %) | ESPÉRÉ : tenue 6 jamais mesurée |
| Piste | 4080 × 3060 cadré en largeur, rendement > 1/2 | - | - | - | HYPOTHÈSE : ≈ 1,2 px capteur par px écran ; information par cellule inconnue à ce point (MESURÉ, `gmi.csv`, par cellule observée : 0,66-0,69 bit à 1,85 px capteur par cellule, 0,93 à 2,77 ; aucun point entre les deux) |

Au-delà de 1 Mio/s, sans aucune mesure : combinaisons des leviers ci-dessus, écran plus grand,
couleur, PAM4 à 3 px.

## Lots de réalisation (dans l'ordre)

**L1 : Rejeu de réception sur A-d1 (commence aujourd'hui, ne touche pas `research/lab/`).**
- L1a, sans code nouveau : `vqlab codes` existant sur A-d1, `--conds bin-c2,bin-c2-rs,bin-c3-rs`,
  `--interleave etat`, `--llr gauss` puis `hist`, une passe par longueur (`--lengths 18720 --rates
  1/3`, `--lengths 16576 --rates 1/2`, `--lengths 18088 --rates 4/7`, `--lengths 16128 --rates
  1/3,1/2,9/16,4/7,7/12,5/8`), sur ai1 ou sur PC au repos (52 min sur PC chargé pour toute la
  rafale). Diagnostic de l'énigme des jumelles par `codes_states.csv` et `error_map.csv` (pertes
  par état et par zone).
- L1b : crate `crates/fast` (`vq-fast`) avec le front porté du labo (géométrie, bandeau, règles,
  recalage, échantillonnage, égaliseur), `StateAssembler`, `LlrCalibrator` (variantes de D3),
  π produit ; outil `crates/fast/labreplay` hors workspace (comme `crates/softfec/labref`),
  dépendant de `vq-lab-core` par chemin pour la seule vérité terrain, qui ne lit dans `luma.raw`
  que les images 141 à 153 (`bin-c2-rs`), 346 à 358 (`bin-c2`) et celles de `bin-c3-rs`, décode en
  coset (`CODES.md` §2.1) par `IntMinSum` et exporte le motif de succès des blocs (CSV) pour L4.
- Critères : (a) contrôle du portage, en étalonnage oracle : cellules observées à ±1 % de
  `gmi.csv` (6 443 325 et 6 169 100), GMI histogramme à ±0,01 bit (0,664 et 0,691), blocs à 1/3 à
  ±2 de 407 et 408, à 1/2 à ±3 % de 345 et 396 ; (b) GMI aveugle ≥ 0,97 × GMI histogramme oracle ;
  (c) code S (18720) en aveugle : ≥ 99 % des blocs décodés pour les deux conditions, et codes
  alignés à ±1 bloc des LDPC(16128) au rendement 1/3 et à ±3 % au rendement 1/2, en oracle, avec
  le modèle de LLR retenu (amendé le 2026-12-03 : la première rédaction disait « ±1 bloc » à tout
  rendement et contredisait la section PARAMÈTRES de D4 ; résultat dans
  `research/reports/FF1_L1_rejeu.md` §13) ; (d) entier et flottant à ±1 bloc ;
  (e) gain de l'union et de la moyenne publié en blocs à 1/2 ; dérive du recalage publiée ;
  ms par étape sur PC publiées. **Si (b) ou (c) échoue, le palier 500 est réexaminé avant tout
  autre lot.** Sortie : méthode d'étalonnage et réglages gelés, consignés avant la séance A.

**L2 : Séance A, mires du labo (outils du labo seulement, dès que l'utilisateur est disponible et
la méthode L1 gelée).** Contenu : section suivante. Critères : borne basse conservatrice par états
du réglage S en aveugle ≥ 500 Kio/s sur `bin-c2` tenue 8 ; BLER aveugle à 1/2 et au rendement
intermédiaire publiés avec intervalles sur ≥ 100 états ; couverture et pertes à la tenue 6 ;
information par cellule et px capteur par cellule en 4080 × 3060 ; prolongations de l'émetteur au
repos ; HDR vérifié coupé.

**L3 : Format FF1 et `vq-fast` hors E/S.** Table des codes FF1 dans `vq-softfec` avec vecteurs
produits par `labref` ; bandeau, géométrie à M paramétrable, π, bourrage, graines, en-tête de
bloc ; `StateEncoder` et rendu R8 ; `StateDecoder` par lots de 16. Critères : boucle idéale sans
canal, 0 bit faux sur 200 états × codes 0 et 1 × M ∈ {20, 12} ; amorçage sans connaissance de L × H
réussi sur 3200 × 2000, 2560 × 1600 et 1920 × 1080 simulés, temps publié ; BLER sur canal
`vq-sim typical` 3840 × 2160 publié (SIMULATION) ; vecteurs dorés figés ; `labreplay` en mode FF1
reproduit L1 à ±1 bloc.

**L4 : Transport FF1 en simulation logique.** `FastCarousel`, `TxSession::next_group(m)`,
sérialisation et reprise ; `vorqalux fast-logical` : pertes de blocs indépendantes (0, 1, 3, 15 %),
états entiers perdus (5 %), motif réel exporté par L1, arrivée en cours de route, redémarrage de
l'émetteur. Peut commencer aujourd'hui pour la partie indépendante. Critères : SHA-256 identique
pour 1 Mio, 100 Mio et 1 Gio dans tous les cas ; ε mesuré à ±1 point de la table D5 ; queue
95 % → fin publiée pour ρ = 0, 5 et 10 % et ρ fixé ; blocs ouverts ≤ 2W quand p est couvert par ε ;
reprise à 15 / 60 / 95 % ; ingestion ≥ 20 000 symboles/s sur PC ; tests P0 et `joint` inchangés.

**L5 : Émetteur `vorqalux-tx --profile fast`.** Rendu R8 sur fil de pré-calcul, tenue 8, journal
`--txlog` par état. Critères : auto-test hors écran 0 octet d'écart sur 100 états ; préparation
d'un état < 66 ms au 99ᵉ centile ; avec l'utilisateur, plein écran, PC au repos, 60 s : ≤ 2 %
d'états prolongés (25 % mesurés en séance 1 sur PC chargé).

**L6 : Récepteur hors ligne sur PC et banc sur l'appareil.** `vorqalux fast-decode` sur un jeu
`vqlab-capture-1` (front, assemblage, LDPC, `vq-rx`, entonnoir) ; `vq_fast_bench` sur l'appareil
avec ≈ 26 images A-d1 poussées (≈ 216 Mo ; toute commande adb passée par l'utilisateur).
Critères : SIMULATION, transfert de 8 Mio au réglage S par `vq-sim`, SHA-256 identique et débit à
±5 % du CALCUL ; banc : front ≤ 33 ms par image sur ≤ 2 fils, LDPC du réglage S à 14,5 états/s sur
≤ 2 fils, ms par étage et par classe de cœur publiées ; mêmes blocs décodés sur PC et téléphone.

**L7 : Séance B, transfert FF1 enregistré puis décodé hors ligne.** Avec l'utilisateur : mire FF1
(M = 20 et M = 12, codes 0 et 1, 10 s chacune), puis transfert de 12 Mio au réglage S filmé par
l'application du labo en 3840 × 2160 (≈ 25 s, ≈ 6,2 Go), décodé par `fast-decode`. Critères :
bandeau lu sur ≥ 95 % des images, M = 12 verrouillé sur 100 % ; SHA-256 identique ; **débit =
taille ÷ (horodatage capteur de l'image qui complète le dernier chunk − première image) ≥ 500
Kio/s** ; BLER compatible avec L1 et L2.

**L8 : Récepteur temps réel sur le Galaxy S24+ (séance C).** `FastSession` dans `vq-ffi` (ABI
incrémentée), mode « Rapide » de l'application, file d'images, dégradation graduée. Critères :
rejeu en boucle 10 min sur l'appareil, ≤ 1 % d'états abandonnés, température publiée ; transfert
physique de 100 Mio au réglage S, SHA-256 recalculé sur le téléphone, débit soutenu (première image
→ finalisation, acquisition du manifeste comprise) ≥ 500 Kio/s ; coupure et reprise sans perte ;
APK avec la seule permission CAMERA.

**L9 : Palier 1 Mio/s.** Réglage choisi d'après L2 et L7 (M = 12, tenue 6, rendement > 1/2,
4080 × 3060), réalimentation des voies du lot LDPC si le réglage est au seuil. Critères : borne
basse ≥ 1 024 Kio/s sur ≥ 78 états (`CODES.md` §10.4) ; transfert de 100 Mio, SHA-256 identique,
≥ 1 024 Kio/s soutenus.

Risques levés tôt : étalonnage aveugle et équivalence des codes (L1, jour 1) ; statistique trop
faible (L2) ; coût CPU du téléphone (banc L6, avant la séance B) ; cadence de l'émetteur (L2 pour
`lab-tx`, L5 pour l'émetteur produit) ; amorçage géométrique (L3, puis L7).

## Prochaine séance physique (séance A : ≤ 10 minutes de mires, outils du labo seulement)

Préalables : HDR coupé sur l'écran A et vérifié dans `displays.json` avant chaque rafale ; PC au
repos (aucun lot d'autres agents) ; téléphone sur support en paysage, pose 8 ms, réduction de
bruit et netteté `OFF` ; capture d'abord, rapatriement ensuite (`VQ_DEFER_PULL=1`). Les données
sont uniformes (PRBS non codé, pilotes au pas 8) : tous les codes s'évaluent ensuite en coset.

| Rafale | Taille | Contenu (campagne, tenue, durée) | Volume (CALCUL) | Pourquoi |
|---|---|---|---|---|
| R0 | 3840 × 2160 puis 4080 × 3060, téléphone immobile | une image (≈ 1 s) à chaque taille | négligeable | Rapport des champs : savoir si 3840 × 2160 couvre toute la largeur du capteur avant d'investir dans 4080 × 3060 |
| R1 | 3840 × 2160, 32 cm, cadrage de A-d1 | « profil-rapide », tour de 29 s : `aplats-9` 1 s ; `bin-c2` tenue 8 17 s (≈ 247 états) ; `bin-c2` tenue 6 8 s (≈ 155 états) ; `bin-c3` tenue 8 3 s (≈ 44 états) ; rafale de 30 s | 900 images, 6,95 Gio | Borne basse du réglage S et de 1/2 sur des centaines d'états ; validation de l'étalonnage gelé ; tenue 6 ; repli 3 px |
| R2 | 4080 × 3060, téléphone rapproché, écran à 92-95 % de la largeur | `aplats-9` 1 s ; `bin-c2` tenue 8 18 s (≈ 261 états) ; rafale de 20 s | 600 images, 6,98 Gio | Levier « px capteur par cellule » du palier 1 Mio/s |

Chaque rafale reste sous le plafond de 8 Gio de l'application
(`research/lab/android/app/src/main/java/com/vorqalux/lab/CaptureFormat.kt`, `DEFAULT_CAP_MIB`). Les deux
rafales (≈ 15 Go) tiennent dans les 35 Go libres de D:, mais leur rapatriement à 4,5 Mio/s dure
≈ 2 × 26 min (CALCUL) : déchargement vers ai1 de préférence (phase 3d). Hors champ de la séance A :
trame FF1, M = 12, transfert de fichier (séance B).

## Conséquences

- Nouvelle crate `crates/fast` (`vq-fast`, sans E/S) ; table de codes FF1 dans `vq-softfec` ;
  `FastCarousel` dans `vq-sched` ; `FastSession` dans `vq-ffi` ; mode `--profile fast` de
  l'émetteur ; mode « Rapide » de l'application. `vq-rx`, `vq-fountain`, `vq-content`, `vq-wire` et
  P0 sont inchangés ; aucune dépendance du workspace racine vers `research/lab/`.
- Le front du labo existe en deux copies (labo et produit) : l'équivalence est garantie par
  `labreplay` ; la déduplication (le labo réexportant le produit) est reportée à la fin de la
  phase 3d.
- Coexistence : un récepteur P0 0.2.x devant une trame FF1 verra des marqueurs 0..3 et échouera à
  démoduler, sans risque pour l'intégrité ; le récepteur FF1 reconnaît le profil à l'octet [0] du
  bandeau et, à défaut, tente P0. L'interface ne doit pas compter ces images comme des pertes.
- Écritures de `vq-rx` à 2 500-3 800 symboles/s : usure flash NOT RUN (déjà signalée pour `joint`,
  ADR 0010).
- STATUS.md et le §2 du rapport de séance portent des chiffres que cet ADR nuance (un cœur pour
  1 Mio/s à 1/2 ; rapatriement ≈ 14 Mio/s) : à reprendre par leur mainteneur.
- Unidirectionnalité inchangée : rien n'est négocié ; un récepteur qui ne suit pas perd des états,
  les compte, et la fontaine comble au tour suivant.

## Alternatives écartées

- **Étendre la trame P0** : géométrie fixe 208 × 112 et voies Haar inadaptées aux cellules de 2 px.
- **Ondelettes (P1 Haar) dans le profil rapide** : aucun avantage mesuré, étages à 1 px perdus.
- **Conteneur d'entrées de 263 octets à cheval sur les blocs (VQF-1)** : −3,6 % d'efficacité et
  pertes amplifiées ≈ 1,39 ; gardé comme repli si L1 refuse les codes alignés.
- **k fixe de 8 304 bits pour tous les rendements (F1)** : format uniforme, mais longueurs de
  12 456 à 24 912 bits plus éloignées des codes mesurés ; gardé comme option si l'on veut un jour
  un paquet identique à tous les rendements.
- **Paquet « F1 » complet** (M = 12, IDs 8 à 11, bandeau RS(48, 36) de 32 o, en défaut) : trois
  nouveautés jamais filmées avant la première démonstration et une modification du détecteur.
- **Déplacer maintenant le code du labo dans une crate produit (FF1)** : refactor d'un outil en
  cours de modification avant toute démonstration.
- **T variable** : refonte de `vq-rx`, `vq-fountain` et du manifeste sans nécessité.
- **Fenêtre de 16 chunks** : ≈ 0,4 s de pause tolérée seulement.
- **Étalonnage uniquement dirigé par la décision** : boucle de rétroaction (moins de blocs
  décodés, table biaisée, LLR trop confiants) ; gardé en seconde passe avec garde-fou.
- **Rendement adaptatif** : exige un retour.
- **Entrelacement entre états, PAM, couleur, QC-LDPC** : non mesurés physiquement ou hors de
  l'objectif immédiat ; reportés.

## Précisions du lot L3 (2026-12-03)

Ajout du lot L3 (format FF1 et `vq-fast` hors E/S) ; les décisions ci-dessus ne sont pas
réécrites. Preuves : `research/reports/FF1_L3_format.md` (spécification §2, résultats §5) et ses
pièces `research/reports/data/ff1_L3/`. Aucun point n'est une mesure physique. Section révisée le
même jour après deux relectures adverses (rapport §10) : les lignes marquées « après
relecture » corrigent ou complètent la première version.

| Point de l'ADR | Précision ou contradiction | Preuve |
|---|---|---|
| D1 : « bandeaux ancrés ; leur position ne dépend plus que de M, mesuré par le côté des marqueurs » | Précisé : l'amorçage travaille dans le repère des modules, où seuls `A = L/M` et `B = H/M` restent inconnus ; ils s'estiment par le résidu de l'homographie des marqueurs. Sous perspective, `A` est mal observable par les seuls marqueurs (birapport des bords des marqueurs quasi constant) : balayage de `A` et `B` (±4,5 %, les deux bandeaux lus) puis énumération d'écrans en secours. Le balayage et l'énumération sont exercés par des estimations biaisées (TEST) ; le balayage couvre presque toute la fenêtre de concordance de 5 %, l'énumération n'est donc atteinte que dans une bande étroite. Réamorçage sans voie de retour : aucun bandeau de la session pendant 8 images verrouillées relance l'amorçage (autre `M`, autre écran) | rapport §2.3, §5.2, §5.6 (TEST) |
| D1 : « générateur du labo amorcé par (étiquette, compteur) » | Tranché : `stream_key(étiquette_u64, 0xF1, compteur, flux)`, étiquette lue en gros-boutiste ; flux 3 pilotes, 4 bourrage, 5 mire. La graine de brouillage D3 lit aussi l'étiquette en gros-boutiste | rapport §2.4, vecteurs dorés |
| D1 : drapeaux « bits 1 à 7 écrits à 0 » ; mode mire « charge PRBS publique » | Tranché : bits réservés non nuls REFUSÉS à la lecture ; mode mire ⇒ étiquette nulle exigée ; charge de mire = bloc bien formé de type 2 (chunk = compteur) dont les cases portent le flux 5 | rapport §2.2, §2.7 |
| D1 : bornes des champs (non fixées) | Tranché : `6 ≤ M ≤ 64`, `c` ∈ {2, 3, 4}, `L, H ≤ 8192`, cellules de données ≤ 4 Mi, contrôlés avant toute allocation ; un bandeau valide dont `L/M`, `H/M` s'écartent de plus de 5 % des marqueurs est ignoré | rapport §2.2, §5.6 |
| D1 / séance B : M = 12 « critère : verrouillage aussi bon qu'à M = 20 » | Risque nouveau, à TOUT M (corrigé après relecture : d'abord attribué à M = 12 seul) : les cellules du bandeau mesurent M × M comme les modules des marqueurs ; de faux candidats d'identifiant 0..3 y naissent (TEST, 200 images rendues : 3 images à M = 20, 5 à M = 12) et la règle du labo (plus grand à Hamming égal) peut en préférer un au vrai (0 image sur 200 à M = 20, 1 à M = 12, perte d'un état dans la boucle idéale). Le front FF1 écarte les détections non carrées (côtés > 1,6 : 1) ou hors d'un facteur 2 de la taille médiane (0 fausse retenue) ; le front lab-frame v2 (labo et lot L1) garde la règle d'origine. À vérifier sur vraie image à M = 20 ET à M = 12 (séance B) | rapport §5.1 (`markers.csv`) ; test `false_marker_in_the_banner_is_not_selected` |
| D2 : « compteur qui recule … nouvelle époque » | Précisé : recul toléré de 16 états (images hors d'ordre), saut en avant au-delà de 2¹⁶, ou changement de session (format, drapeaux, étiquette) ; une rangée résolue à plus de 3 états du compteur du bandeau qui l'ancre (8 si l'état est prédit) est rejetée ; un état n'accepte que 8 observations ; un état déjà clos n'est pas rouvert. Image à cheval sur un redémarrage (même session) : une seule époque, les compteurs de l'ancien passage dans cette image sont ignorés. Image à cheval sur deux sessions : une moitié dont le bandeau est d'une autre session, ou sans bandeau de la nouvelle dans l'image du changement, est écartée (sinon état fantôme) | rapport §3, §5.1, §5.6 |
| D3 : fenêtre causale de l'étalonnage (8 états) | Précisé : un état dont moins de 75 % des cellules de référence (pilotes, bourrage) s'accordent avec le niveau émis (≈ 50 % sous une mauvaise identité) n'entre pas dans la fenêtre des états suivants ; un état réel faible mais bien identifié y reste | rapport §3, test `misidentified_state_is_kept_out_of_the_calibration_window` |
| D4 / L4 : l'ingestion exige l'étiquette (`ingest_symbol(tag, …)`) | Précisé : chaque état décodé porte la session (format, drapeaux, étiquette) de SON décodeur (`StateDecoded::session`) ; l'ingestion lit celle-ci, pas la session courante du récepteur (décodage sur d'autres fils, D6) | rapport §3 |
| D2 : « au plus 4 états ouverts » | Tranché : au-delà, le plus ancien est CLOS ET DÉCODÉ (pas abandonné) ; seuls les changements d'époque abandonnent | rapport §3 |
| D2 : prédiction par « la pente compteur / horodatage » | Implémentée sur les images à bandeau lu ; 15 états/s nominaux tant qu'elle n'est pas mesurée | `ff1/front.rs` |
| D3 : bits de bourrage connus dans l'étalonnage | Fait : `PilotCalibrator::calibrate_with_known` (pilotes + bourrage) ; `calibrate` (pilotes seuls, rejeu L1) inchangé. Vérifié par test (après relecture) : cellules de référence = pilotes + bourrage sur image idéale ; sans aucun pilote, le bourrage seul étalonne et tout est décodé. Gain sur capture réelle NOT RUN (aucune trame filmée n'en porte) | rapport §3, §5.5, `ff1_loop.rs` |
| D4 : codes alignés « validés en rejeu avant d'être figés » | Figés dans `vq-softfec` (`FF1_CODES`), conformes au labo ; seuils BI-AWGN à ±0,02 dB des LDPC(16128) de même rendement, plancher de l'entier égal au flottant à 1 bloc sur 10 000 | rapport §4 (SIMULATION) |
| Lot L3 : « 0 bit faux sur 200 états × codes 0 et 1 × M ∈ {20, 12} » ; tâche : c ∈ {2, 3} | Étendu : 12 réglages (M ∈ {20, 12} × c ∈ {2, 3} × codes 0, 1, 2), 0 bloc perdu, 0 bit faux | rapport §5.1 (TEST) |
| Lot L3 : amorçage « 3200 × 2000, 2560 × 1600, 1920 × 1080 » ; tâche : 2560 × 1440 | Les quatre tailles, plus 3200 × 2000 à M = 12 ; 20 poses tirées par écran et par caméra (200 images distinctes, relevé après relecture : 15 au premier passage), 200 / 200 lues directement | rapport §5.2 (TEST) |
| Lot L5 : « préparation d'un état < 66 ms au 99ᵉ centile » | Corrigé après relecture (le premier passage ne donnait que le régime au repos) : le p99 dépend de la charge de la machine. Rendu hors écran sur ce PC partagé, charge relevée : pool global de `rayon` p99 2,6 à 80,4 ms sans charge ajoutée, jusqu'à 282,5 ms avec 16 fils de charge, 324 ms machine saturée ; pools dédiés de 4 ou 8 fils (`set_thread_pool`) moins exposés mais au-dessus de 66 ms dans 1 à 3 réglages sur 9 ; fil unique ≤ 58,7 ms au p99 dans les 19 réglages mesurés (p50 jusqu'à 23,9 ms). À L5 : fil dédié de priorité haute (ou pool borné), deux états préparés d'avance, p99 mesuré sur le PC émetteur dans sa charge réelle ; le transfert vers la texture wgpu n'est pas compté | rapport §5.7 (TEST) |

## Décisions après le lot des hauts rendements (2026-12-03)

Décisions du 2026-12-03 au soir, prises par délégation du propriétaire, inscrites par le lot L4. **Statut : décidé
sur REJEU coset, à confirmer sur trame FF1 réelle en séance B.** Preuves :
`research/reports/FF1_hauts_rendements.md` (§1, §4, §5, §7, §9, §10) et ses pièces
`research/reports/data/ff1_hauts_rendements/` (REJEU coset + CALCUL : les codes n'ont jamais été
affichés, le succès d'un bloc est jugé contre les bits affichés), puis
`research/reports/FF1_L4_transport.md` pour le transport (SIMULATION). Réserves communes : une seule
rafale au cadrage serré (A-r1 du soir : 31 s, 285 états de tenue 8 et 160 de tenue 6, un
téléphone sur support, une heure) ; mode coset ; aucune trame FF1 filmée (bandeau, bourrage,
brouillage réels NOT RUN) ; transport (fontaine, `FastCarousel`, `vq-rx`) jamais exécuté avant le
lot L4 ; aucun récepteur en temps réel.

1. **Identifiant de code 3, LDPC(18576, 12384), rendement 2/3, m = 6 : code DÉCIDÉ (réglage
   « T »).** Il passe de `FF1_EXPERIMENTAL_CODES` à `FF1_CODES` (4 entrées) et est admis par
   `Ff1CodeSet::Decided`. Preuves (REJEU + CALCUL) : rafale du soir, tenue 8, 16 814 blocs
   décodés sur 16 815 (0,006 %), 284 états complets sur 285, NET 1 196,7 Kio/s à ε = 10 %
   (borne basse par états 1 180,7) ; tenue 6, 160 états sans perte (NET 1 598,0) ; seuil
   BI-AWGN de l'entier égal au flottant (σ = 0,7101) et à ± 0,03 dB du LDPC(16128, 10752) du
   labo (SIMULATION) ; vecteurs du labo vérifiés (TEST). Contre-preuves connues : A-r2 (cadrage
   0,843) perd 1,87 % de ses blocs à 2/3 (borne basse non couverte par ε = 10 %) ; A-r1-main2
   (tenue à la main) 12,2 % à tous les rendements. Les identifiants **4, 5, 6 restent
   EXPÉRIMENTAUX**, refusés par défaut, admissibles seulement par une option explicite de labo
   (`--experimental-codes`) de l'émetteur (lot L5) et du récepteur hors ligne (lot L6), pour
   être essayés sur trame réelle en séance B ; `vorqalux fast-logical` (lot L4) a déjà l'option.
   Les vecteurs figés ne changent pas (l'ordre des codes est le même ; seule l'appartenance de
   l'identifiant 3 au jeu du produit change).
2. **Réglage par défaut du produit : R** (identifiant 1, 1/2), téléphone sur support, cadrage
   ≥ 1,0 pixel capteur par pixel d'écran mesuré sur la HAUTEUR, HDR coupé ; **S** (identifiant 0)
   reste le repli (cadrage inconnu) ; **T** (identifiant 3) est le réglage « 1 Mio/s ». Preuves
   (REJEU + CALCUL) : R perd 0 bloc sur 18 810 (soir, tenue 8) et 1 sur 9 834 (A-r2) : la
   condition de D7 (≤ 3 % sur ≥ 100 états) est remplie sur ces deux rafales. **Limite connue** :
   la tenue à la main n'est pas un cas d'usage du profil rapide à ce stade (A-r1-main2 : 24 états
   sur 221 jamais vus, pertes de COUVERTURE, 11 à 57 % des états perdus selon la tenue).
3. **Tenue 8 par défaut** (15 états/s à 120 Hz) ; **tenue 6** (20 états/s) disponible comme
   paramètre EXPÉRIMENTAL de l'émetteur (`--hold 6`, lot L5), à rejouer sur ≥ 500 états avant
   adoption (160 états rejoués seulement). La tenue n'a pas à être connue du récepteur :
   vérifié par lecture du code au lot L4 (`crates/fast/src/ff1/front.rs`, `RateTracker`), le
   récepteur mesure la cadence par la pente compteur du bandeau / horodatage capteur ; la valeur
   nominale de 15 états/s ne sert qu'avant deux bandeaux lus à ≥ 0,1 s d'intervalle, pour
   prédire l'état des images sans bandeau lisible. Aucun test FF1 n'a été exécuté à 20 états/s
   (NOT RUN) : à couvrir au lot L6.
4. **ε = 10 % par défaut** ; le lot L4 le confirme ou le corrige par simulation du transport sur
   pertes indépendantes ET sur les motifs réels de pertes (grappes d'états, états jamais vus) :
   résultat dans « Précisions du lot L4 » ci-dessous (suffisant sur les trois rafales sur support
   rejouées, pas démontré « sûr » ; ε recommandé PROVISOIRE par réglage : S 4 %, R 4 %, id 2 6 %,
   T 6 %, SIMULATION, à recalculer sur les rafales FF1 de la séance B ; corrigé après relecture
   adverse, section « Relecture adverse des lots L4 à L6 »).
5. **Métrique annoncée** : débit NET (symboles de données de 256 octets réellement livrés à la
   fontaine, réserve ε et 0,2 % de manifeste déduits, métrique de « Débits visés ») et, dès que
   le transport existe, débit UTILE de fichier = octets du fichier ÷ durée d'émission nécessaire
   jusqu'au décodage complet (SHA-256 identique). Le lot L4 publie le second en SIMULATION
   (`vorqalux fast-logical`) ; la séance B le mesurera sur une vraie rafale.

## Précisions du lot L4 (2026-12-03)

Ajout du lot L4 (transport FF1 en simulation logique) ; les décisions ci-dessus ne sont pas
réécrites. Preuves : `research/reports/FF1_L4_transport.md` et ses pièces `research/reports/data/ff1_L4/`.
Aucun point n'est une mesure physique : aucune trame FF1 n'a encore été filmée par un téléphone ;
les pertes sont tirées (SIMULATION) ou rejouées depuis les motifs réels du rejeu coset (REJEU +
SIMULATION). D5 est implémentable ; trois ambiguïtés et deux défauts trouvés par simulation sont
tranchés ainsi, au plus simple :

| Point de l'ADR | Précision ou contradiction | Preuve |
|---|---|---|
| D5 : « chaque passage émet ⌈(K + 2)(1 + ε)/m⌉ blocs par chunk » | Tranché : le quota d'un passage est compté en SYMBOLES, `Q = m·⌈(K + 2)(1 + ε)/m⌉` ; un bloc « manifeste + données » n'apporte que `m − 1` symboles, le tourniquet le compense (un chunk ne quitte le passage qu'à `Q` symboles). Les blocs 0 (type 1) ont leur PROPRE tourniquet : sinon, quand `B` est un multiple de la taille de la fenêtre (code 2 : 60 blocs, 2 fenêtres de 60 chunks pour 30 Mio), ils tombent tous sur le même chunk, dont le retard est rattrapé en fin de passage par des états entiers consacrés à lui seul (défaut trouvé par le rejeu du motif d'A-r1-main2 : ε > 40 % exigé, corrigé : 20 %) | rapport §3, test `type1_blocks_are_spread_when_b_is_a_multiple_of_the_window` |
| D5 : fenêtre de W = 64 chunks, « (base + rang) mod W » | Tranché : `G = ⌈C/W⌉` fenêtres de tailles ÉQUILIBRÉES (`⌊C/G⌋` ou `⌈C/G⌉`, jamais un dernier chunk isolé, qui recevrait des états entiers) ; « rang » = rang du bloc dans le passage, chunk déjà servi sauté. W ≤ 64 si le fichier a plusieurs fenêtres (fenêtre courante + fenêtre de rattrapage dans les 128 encodeurs du cache de l'émetteur, `MAX_ENCODER_CACHE`), jusqu'à 128 s'il tient en une seule | rapport §3, `crates/sched/src/fast.rs` |
| D5 : « réparations neuves à chaque tour » | Tranché : au tour `t`, les ESI d'un chunk partent de `t·E`, `E = Q + m` (le tour 0 commence par les K sources) ; aucun ESI répété pour un chunk tant que `t < ⌊S/E⌋`, `S = 2²⁴` sans rattrapage (ρ = 0, défaut) et `2²³` avec ; ensuite la suite des tours REPART à l'identique (comportement défini et testé : un récepteur arrivé tard en profite, les doublons sont ignorés par `vq-rx`). Ordre de grandeur corrigé après relecture adverse (« ≈ 6 700 tours, des années » était faux) : code 3, `E = 1 140`, 14 716 tours à ρ = 0 (7 358 avec rattrapage), soit à 14,946 états/s ≈ 4,4 jours d'émission continue pour 30 Mio, 14,7 jours pour 100 Mio, 3,6 h pour 1 Mio (moitié avec rattrapage) | tests `later_tours_use_fresh_esis_and_wrap_near_the_esi_limit`, `without_catchup_tours_use_the_whole_esi_space` |
| D5 : rattrapage ρ « à revisite décroissante (W, 2W, 4W…) » | Tranché : `round(ρ·B)` cases par état (jamais la case 0), régulièrement espacées ; la visite `n` sert un bloc de `m` symboles à chaque chunk de la fenêtre située `2^k` fenêtres en arrière, `k` = zéros terminaux de `n + 1` (la fenêtre précédente reçoit la moitié des visites, etc.), ESI `2²³ + n·m` (moitié haute de l'espace des ESI, jamais utilisée par les tours ; rebouclage après `⌊2²³/m⌋` visites). Au PREMIER tour, seules les fenêtres déjà passées sont visées (la première version visait aussi, modulo G, des fenêtres pas encore servies : jusqu'à C blocs ouverts au lieu de 2W, trouvé par la campagne) ; une seule fenêtre : la fenêtre courante | rapport §8, tests du module |
| D5 : « bourrage » (type 2) | Une fontaine a toujours une réparation neuve utile : le bourrage n'apparaît que si l'émission est BORNÉE (`FastConfig::max_tours`, option `--max-tours` des outils) ; chaque état porte alors un bloc 0 « manifeste seul » : type 1, champ chunk `0xFFFF_FFFF`, cases de données à 0, ignorées par le récepteur (le format L3 l'admettait déjà ; précision de lecture ajoutée), puis du bourrage | test `bounded_emission_fails_cleanly` |
| D5 : `TxSession::next_group(m)` | Réalisé sous la forme `TxSession::symbols_into(chunk, premier ESI, cases)` (le carrousel décide de `(chunk, ESI, m)`) ; `FastCarousel` et `Ff1StateProducer` dans `vq-sched` (qui dépend désormais de `vq-fast`, sans cycle) ; consommateur `vq_rx::ff1::Ff1Ingest` (`vq-rx` dépend de `vq-fast`, sans cycle ; API du `Receiver` inchangée) | `docs/ARCHITECTURE.md` §3.4, §3.7 |
| D5 : tampon avant manifeste de 32 Mio ; L4 : « blocs ouverts ≤ 2W » | `vq_rx::ff1::ff1_limits(W)` : tampon de 32 Mio, suivi de déduplication de 2W blocs, segments ouverts en proportion. Blocs ouverts mesurés ≤ 2W chaque fois que ε couvre les pertes (au plus 60 à 64 à W = 64 ; 115 pour un récepteur arrivé en cours de passage) ; au-delà (pertes non couvertes), jusqu'à C | rapport §5 |
| D2 et décision 3 : la tenue n'a pas à être connue du récepteur | Vérifié par lecture du code (cadence mesurée par la pente des compteurs du bandeau) ; aucun test FF1 à 20 états/s (NOT RUN) | `crates/fast/src/ff1/front.rs` (`RateTracker`) |
| D5 : « ε par code, défaut provisoire 10 %, fixé par la simulation logique du lot L4 » ; décision 4 | **ε = 10 % suffisant sur les trois rafales sur support rejouées** (corrigé après relecture : « confirmé comme défaut sûr » disait plus que les preuves) : ε minimal en UN passage de 0 à 5 % sur soir tenue 8 et 6 et A-r2, mais sur **30 décalages d'une même rafale** par condition (une rafale par condition, pertes ESTIMÉES en REJEU coset), avec une marge d'un demi-point au code 3 sur A-r2 (24 / 30 à 3,5 %, 30 / 30 à 4 %) ; 8 à 9 % pour 3 % de pertes indépendantes (30 / 30 borne l'échec à 9,5 % au plus, Clopper-Pearson unilatéral à 95 %) ; au réglage T, ε = 10 % couvre ≈ 4 % de pertes indépendantes (table D5, colonne m = 6) ; non tenu à la main (16 à 25 %). ε recommandé PROVISOIRE, règle fixée avant la campagne de débit (1 % de pertes indépendantes et rafales sur support couverts) mais jugée sur les mêmes balayages : S 4 %, R 4 %, id 2 6 %, T 6 % (au réglage T, 6 % ne couvre que ≈ 2 % de pertes indépendantes). Le défaut reste 10 % tant qu'une seule rafale au cadrage serré existe ; le passer à l'ε recommandé est un choix à refaire après la séance B (gain 3,2 à 4,7 % de débit utile à 100 Mio, nul avec une fenêtre unique) | rapport §6, `epsilon_minimal.csv` (SIMULATION) |
| D5 : ε « dimensionné à 3 σ » | Règle **légèrement optimiste** pour des pertes indépendantes quand le fichier ENTIER doit passer en un passage (écart jusqu'à + 2,2 points ; **20 cas sur 36 à ± 1 point** au sens strict, 21 en arrondissant + 1,03 : critère du lot NON atteint) ; le plus souvent **prudente** face aux motifs rejoués (A-r2 au code 3 : 4 à 5 % suffisent pour 5,8 % prédits ; A-r1-main2 : 16 à 22 % pour 21 à 25 %), **sauf R à 100 Mio sur A-r1-main2** (25 % exigés pour 22,0 % prédits, + 3 points) ; résolution de la grille : 0,5 point jusqu'à 4 %, 1 point jusqu'à 12 %, 2 à 3 points au-delà ; une longue grappe d'états perdus n'a jamais été observée ni simulée | rapport §6, §6.1 |
| Lot L4 : queue 95 % → fin pour ρ = 0, 5, 10 % ; « ρ fixé » | **ρ fixé à 0** par défaut : quand ε couvre les pertes, la queue est de 0 à 9 états et chaque point de ρ coûte ≈ 1 % de débit ; ρ = 5 % est l'option recommandée quand les pertes peuvent dépasser ε (code 3, 5 % de pertes, ε = 10 % : pire cas 2 395 → 1 417 états, queue médiane 838 → 6,5), fichiers à plusieurs fenêtres seulement | rapport §9 |
| W = 64 et passage unique (séance B : un fichier en une rafale) | W = 64 pénalise un passage unique (la réserve ε de chaque fenêtre sauf la dernière est émise en entier : − 2,3 à − 4,9 % de débit utile à 30 Mio) ; **précision : un fichier de C ≤ 128 chunks (32 Mio) est émis en UNE fenêtre couvrant tout le fichier (`--window 128`)**, ce qui rend ε sans effet sur la durée (30 Mio au code 3 : 352 états contre 370) ; au-delà, W = 64. 30 Mio = 120 chunks (30 × 2²⁰ o). Une rafale de 31 s (463 états à 14,946 états/s) suffit au code 3 (352 états sans perte, 361 à 366 avec 1 % de pertes) et au code 2 (413), **pas au code 1 en tenue 8 (469)** | rapport §8 |
| Métrique (décision 5) : débit UTILE de fichier | Publié en SIMULATION sur le motif réel de pertes de la rafale du soir (SHA-256 identique, 360 exécutions sur 360) : **réglage T, tenue 8 : 1 304,4 Kio/s pour 30 Mio en une fenêtre (23,55 s), 1 203,2 à 1 268,3 Kio/s selon fenêtre, taille et ε** ; tenue 6 : T 1 606,7 à 1 741,8, R 1 200,8 à 1 307,3 ; R en tenue 8 : 899,2 à 979,0. Le débit utile dépasse le NET car la réserve ε n'est consommée qu'à hauteur des pertes. Pas une mesure : aucune trame FF1 filmée | rapport §7 |

## Précisions du lot L5 (2026-12-03)

Ajout du lot L5 (émetteur `vorqalux-tx send --profile fast`) ; les décisions ci-dessus ne sont
pas réécrites. Preuves : `research/reports/FF1_L5_emetteur.md` et `research/reports/data/ff1_L5/`.
Aucune trame FF1 n'a été affichée à l'écran ni filmée : l'affichage réel, la cadence réelle et
le taux d'états prolongés sont NOT RUN. Texte proposé par l'auteur du lot (rapport §9), relu à
l'intégration (deux lignes ajoutées en fin de table, marquées « intégration »).

| Point de l'ADR | Précision ou contradiction | Preuve |
|---|---|---|
| Vue d'ensemble : « wgpu (chemin exact existant), tenue 8 » | Le chemin P0 (canevas 416 × 224 agrandi) ne convient pas : chemin séparé, texture `R8Uint` à la résolution native de l'écran, échelle 1, shader de copie exacte, cible non sRGB (conversion identique à `lab-tx`), deux textures (l'état suivant écrit pendant la tenue de l'affiché) ; P0 inchangé. HDR non géré : écran signalé HDR actif refusé | rapport §2.3 ; test GPU sans fenêtre (image FF1 3200 × 2000 identique pixel pour pixel) |
| L5 : « rendu R8 sur fil de pré-calcul » ; précision L3 : « deux états préparés d'avance », « fil dédié ou pool borné » | Fil de pré-calcul « au-dessus de la normale », deux états prêts d'avance ; rendu sur un **pool borné de 8 fils par défaut** : sur ce PC, le fil unique (p50 133 à 145 ms) prolonge presque tous les états, 8 fils tiennent p99 47,5 à 60,4 ms. Corrigé après relecture : l'écart avec le lot L3 (fil unique p50 10,7 à 12,4 ms) **ne vient pas de la charge** ; le même banc, code de rendu inchangé depuis L3, donne encore 118,7 à 122,7 ms sur un fil à 13 à 27 % de charge (≈ 10 fois L3) ; **cause non établie** (fréquence, plan d'alimentation, chauffe ?), la même que pour les marqueurs du lot L6 selon toute vraisemblance. Le choix de 8 fils et le critère de 66 ms reposent sur cet état dégradé : à remesurer une fois la cause trouvée ; contrôle bloquant avant la séance B (procédure §0) (voir « Précisions de la séance B (2026-12-04) ») | rapport §4.2, `data/ff1_L5/ff1_bench_render_relecture.csv` (TEST, machine chargée) |
| L5 : « préparation d'un état < 66 ms au 99ᵉ centile » | Atteint à 3200 × 2000, codes 1 et 3, avec 8 fils (p99 ≤ 60,4 ms) ; non atteint avec 1 ou 4 fils sous la charge du moment. Les premiers états d'une fenêtre (encodeurs RaptorQ) coûtent 450 à 730 ms : absorbés par l'amorçage (deux états préparés avant la première image) ; aux changements de fenêtre (fichiers > 32 Mio), 0,75 % d'états prolongés hors écran cadencé, remède : pré-construire les encodeurs de la fenêtre suivante | rapport §3, §4.3 |
| L5 : « auto-test hors écran 0 octet d'écart sur 100 états » | Atteint : codes 1 et 3, 2 × 640 000 000 octets, contre un rendu de référence direct (nouvelle session, nouveau producteur, nouvelle géométrie, rendu séquentiel ; `render_state` pour 2 états), sur 1 et sur 8 fils. **Contrôle de PLOMBERIE** (fil de pré-calcul, recyclage, pool), pas une vérification indépendante : la référence vient du même producteur et du même rendu. La preuve indépendante est la relecture des images de l'émetteur par le récepteur (essai croisé, désormais aussi un test cargo : `apps/desktop/tests/ff1_croise.rs`) | rapport §4.1 (TEST) |
| L5 : « ≤ 2 % d'états prolongés, plein écran, PC au repos, 60 s » | NOT RUN (aucune fenêtre ouverte) ; hors écran cadencé : 0 / 387 et 0 / 517 avec 8 fils | rapport §1, §7 (commande exacte) |
| Décision 3 : tenue 6 paramètre expérimental | `--hold 6` (aide et avertissement « EXPÉRIMENTALE ») ; toute autre tenue refusée ; la tenue n'est pas écrite dans le bandeau | rapport §2.1 |
| Décision 1 : codes 4 à 6 par option de labo de l'émetteur | `--experimental-codes` ; sans elle, code 2 de sortie avant toute préparation | test `fast_invalid_combinations_are_refused_before_preparation` |
| D1 : compteur initial tiré au hasard à chaque démarrage | Fait (graine aléatoire du processus) ; `--initial-counter` le fixe (émission reproductible : mêmes empreintes d'états) | test `fast_offscreen_is_deterministic_and_matches_the_reference_render` |
| L5 : « journal `--txlog` par état » | Format `vorqalux-ff1-txlog-1` : `start`, `first_present` vidée aussitôt, une ligne `state` par état réellement présenté (champs de `vqlab-txlog-1`, `counter` au lieu de `state`, instants en ns), `end` ; `vqlab txlog` et le contrôle `txcheck` du labo ne le lisent pas tel quel | rapport §2.4 |
| Émission bornée (précision L4) | **Corrigé après relecture adverse** : le carrousel CONTINU est le défaut (arrêt par Échap, `--states`, `--duration`) ; l'émission en UN tour n'existe que sur demande explicite (`--single-pass`, avertissement affiché), car dans un protocole unidirectionnel l'émetteur ne sait pas quand la caméra démarre : en un tour, un récepteur arrivé ≈ 3 s en retard (35 à 48 états, réserve ε) ne finit jamais, même sans perte (SIMULATION : code 3, 30 Mio, arrivée à l'état 40 → INCOMPLETE). `--loop` reste accepté (défaut) ; hors écran, le carrousel continu exige une borne | `apps/desktop/src/fast_args.rs`, tests de commande |
| Séance B (intégration) | Carrousel continu (défaut ; `--loop` explicite dans la procédure) : les états manqués avant la rafale sont remplacés par les réparations neuves du tour suivant ; `--duration` couvre la rafale avec marge | `research/reports/FF1_seanceB_procedure.md` |
| Reprise de l'émetteur (critère L4, ajout après relecture) | L'émetteur produit **ne sauvegarde ni ne restaure** l'état de son carrousel (`save_state` / `restore_state` ne sont exercés qu'en simulation) : relancé, il repart du tour 0 avec les symboles sources ; un récepteur déjà avancé (95 % d'une fenêtre unique de 30 Mio) ne reçoit alors presque que des doublons pendant l'essentiel d'un tour (≈ 22 s au réglage T). Une option `--resume-state` est NON RÉALISÉE ; si elle l'est, l'étiquette du manifeste doit entrer dans l'empreinte de `FastCarousel` (aujourd'hui des tailles seulement) | lecture du code (`apps/desktop/src/fast_*.rs`) |
| Fenêtre automatique (intégration) | `--window` par défaut = une fenêtre si `C ≤ 128` chunks, sinon 64 : conforme à la précision « passage unique » du lot L4 ; le fichier de 30 Mio de la séance B (120 chunks) est émis en une seule fenêtre | `apps/desktop/src/fast_args.rs` (`window_for`) |

## Précisions du lot L6 (2026-12-04)

Ajout du lot L6 (récepteur hors ligne sur PC) ; les décisions ci-dessus ne sont pas réécrites.
Preuves : `research/reports/FF1_L6_recepteur.md` et ses pièces `research/reports/data/ff1_L6/`. Aucun
point n'est une mesure physique : aucune trame FF1 n'a encore été filmée ; les jeux décodés
viennent d'une caméra SYNTHÉTIQUE (`vq-sim`, non calibrée) et valident la chaîne logicielle, pas
le canal. Banc sur le téléphone : NOT RUN. Texte proposé par l'auteur du lot (rapport §10), relu
à l'intégration.

| Point de l'ADR | Précision ou contradiction | Preuve |
|---|---|---|
| L6 : `vorqalux fast-decode` sur un jeu `vqlab-capture-1` | Réalisé dans `apps/cli` : lecture en flux (lecteur porté, sans dépendance à `research/lab/`), `Ff1Receiver` → `Ff1Ingest` → `vq-rx`, SHA-256 relu contre le manifeste et `--expect-sha256` ; options `--experimental-codes`, `--frames`, `--threads`, `--stop-when-complete`, `--tag` (ajout après relecture) ; codes de retour 0 / 2 / 3 / 4 / 5 ; CSV par image, par état, par code, progression. **Accord (corrigé après relecture adverse)** : avec `--expect-sha256` (ou `--tag`), seul le manifeste qui porte cette empreinte (cette étiquette) est confirmé, une autre émission en tête de capture est ignorée et listée (`foreign_manifest_list` : étiquette, SHA-256, chunks) ; sans critère, premier manifeste valide (limite écrite). Horodatages hostiles et `luma_offset` aberrant au milieu du jeu : traités sans panique ni arrêt de la lecture. Un jeu réel de 7,2 Go est lu en entier avec 31 Mio de mémoire résidente (REJEU, trame du labo, « rien reçu » attendu) | rapport §2, §5 (TEST, REJEU) |
| Métrique (décision 5) et L7 : « débit = taille ÷ (horodatage capteur de l'image qui complète le dernier chunk − première image) » | Précisé : « première image » = première image UTILE (un bandeau porte l'étiquette du fichier) ; le débit depuis la première image du jeu est aussi publié ; l'instant de fin inclut la clôture du dernier état (D2) | rapport §2.1 |
| L6 : « transfert de 8 Mio au réglage S par `vq-sim`, SHA-256 identique et débit à ± 5 % du CALCUL » | **Non atteint tel qu'écrit** (corrigé après relecture adverse) : SHA-256 identique, 639,9 Kio/s utiles, soit **+ 8,7 % du CALCUL de « Débits visés »** (NET 588,6, ε déduit) ; atteint (− 1,2 %) contre le CALCUL « débit brut × 0,998 » (647,4), référence REDÉFINIE APRÈS COUP parce que la réserve ε n'est pas émise dans une fenêtre unique ; l'accord à − 0,5 % avec `fast-logical` (643,4) n'est pas un CALCUL indépendant (même producteur d'états, même `vq-rx` : il ne teste que la caméra, le front et le LDPC, qui n'ont perdu aucun bloc). R 976,6 (− 0,6 % de `fast-logical`), T 1 301,7 (− 0,6 %), R tenue 6 1 301,6 (− 0,4 %). Modifier le texte du critère (CALCUL brut × 0,998 pour un passage en une fenêtre) est une **décision distincte, proposée, non prise** | rapport §4 (SIMULATION) |
| D2 et décision 3 : la tenue n'a pas à être connue du récepteur ; « aucun test FF1 à 20 états/s » (L4) | Vérifié par exécution : tenue 6 décodée sans réglage (test cargo au code 0, campagne au code 1 : 19,975 états/s mesurés, 0 bloc perdu) | rapport §3, §4 (TEST, SIMULATION) |
| D2 / D4 : images perdues | 10 % d'images perdues au réglage T : SHA-256 identique, − 9,1 % de débit utile ; pertes concentrées sur les états vus par une seule image (41 % de leurs blocs, couverture 0,61), aucune sur les états vus deux fois | rapport §4 (SIMULATION) |
| L6 : « front ≤ 33 ms par image sur ≤ 2 fils, LDPC du réglage S à 14,5 états/s sur ≤ 2 fils » | **Non tenus sur PC** (machine chargée) : front 804 à 961 ms par image sur 2 fils (388 à 451 sur 32), dont détection des marqueurs ≈ 290 ms sur un fil ; 12 fois les 22,9 ms mesurés au lot L1 sur A-d1, cause non établie ; le même rapport ≈ 10 à 12 se retrouve sur le banc de rendu du lot L3 rejoué à charge faible (précision L5) : cause commune probable, NON la charge ; LDPC du réglage S 12,4 états/s sur 2 fils (T 6,5). Sur le téléphone : NOT RUN. Hors ligne sans conséquence sur le résultat, mais une rafale de 932 images se décode en **≈ 9 à 12 min** sur ce PC (1,32 à 1,71 image/s sur 32 fils ; « 7 à 10 min » était sous-estimé) ; à traiter avant le lot L8 (suivi par région D6, coût des lots LDPC) | rapport §6 (TEST) |
| L6 : « ms par étage et par classe de cœur publiées » ; « mêmes blocs décodés sur PC et téléphone » (ajout après relecture) | **NOT RUN** : aucun téléphone ; ms par étage publiées sur PC seulement (32 et 2 fils), pas par classe de cœur | rapport §1 |
| L6 : caméra synthétique | `vorqalux fast-synth` (caché, outil de test) : producteur d'états L4 + rendu L3 + `vq-sim` réutilisé, écrit un jeu `vqlab-capture-1` (tenue, phase, arrivée, perspective, flou, bruit, vignetage, obturateur 6,54 ms, images perdues déclarées, dérive) ; aucun paramètre calibré sur le matériel. Depuis l'intégration : `--emitted` filme les images exactes de l'émetteur produit (section suivante) | rapport §2.3 |

Note du 2026-12-04, après la séance B : l'écart « 12 fois, cause non établie » de la ligne « front
≤ 33 ms » ci-dessus et la durée de décodage de 9 à 12 min s'expliquent pour l'essentiel par la
session Windows verrouillée, vraisemblablement en place pendant le lot L6 (rendu et front 6 à 8
fois plus lents sur deux mesures comparées ; l'écart total sur une rafale réelle, ≈ 12 fois au
réglage T, comprend d'autres différences non mesurées) ; session ouverte, une rafale réelle de
932 images se décode en 44,5 à 92,1 s. Voir « Précisions de la séance B (2026-12-04) » en fin de
document ; le texte ci-dessus est gardé tel quel pour l'historique.

## Intégration des lots L5 et L6 (2026-12-04)

Essai CROISÉ des deux binaires, que ni L5 ni L6 n'avaient fait : le VRAI émetteur
(`vorqalux-tx send --profile fast --offscreen … --store raw --txlog …`, chemin hors écran) produit
les états d'un fichier ; la caméra synthétique du lot L6 les filme (`vorqalux fast-synth
--emitted`, 30 i/s, échelle 1,047, obturateur déroulant, perspective, flou, bruit, dérive) ; le
VRAI récepteur (`vorqalux fast-decode --expect-sha256`) reconstruit le fichier. **SIMULATION** :
aucune trame FF1 n'a été filmée par un téléphone. Preuves : `research/tools/ff1_croise.sh`,
`research/tools/ff1_croise_txlog.py`, `research/reports/data/ff1_integ/` ; procédure de la séance physique :
`research/reports/FF1_seanceB_procedure.md`.

| Point | Constat | Preuve |
|---|---|---|
| Emboîtement émetteur → récepteur | Aucun écart de format entre les deux lots (bandeau, compteur, étiquette, brouillage, blocs, codes, `vqlab-capture-1`) ; il manquait seulement un moyen de filmer l'émission du binaire émetteur : `fast-synth --emitted DOSSIER [--emitted-txlog JOURNAL]` relit `states.raw`, `states.jsonl` et `summary.json` de l'émetteur (SHA-256 de chaque image contrôlé) et suit son journal présentation par présentation (prolongations comprises) | `apps/cli/src/fastsynth.rs`, test `emitted_dump_follows_the_emitter_journal_and_checks_images` |
| SHA-256 identique, pleine résolution (3200 × 2000 → 3840 × 2160, M = 20, ≈ 10 s) | R tenue 8 (9 Mio) **973,5 Kio/s** utiles, T tenue 8 (12 Mio) **1 298,0**, R tenue 6 (11 Mio) **1 299,7** ; − 0,71 à − 0,77 % de la prévision du transport sans perte (`fast-logical`) ; 0 bloc perdu, 0 état jamais décodé | `essai_croise.csv` (SIMULATION) |
| Petit format (1280 × 800, M = 8) | Codes 1 (tenue 8), 3 (tenue 6, 10 % d'images perdues : 4 états jamais vus, fichier complet quand même) et 4 (expérimental, `--experimental-codes` des deux côtés) : SHA-256 identique ; compteur initial 4 294 967 270 rebouclé en cours d'émission sans changement d'époque | `essai_croise.csv`, `research/tools/ff1_croise.sh` (≈ 1 min) |
| Journal `--txlog` de l'émetteur | Suffit à calculer la cadence d'états (instants `t_first_ns` des lignes `state` : horloge simulée hors écran, QPC à l'écran) et à retrouver, pour 100 % des états décodés, l'état affiché (compteur du bandeau = `counter`), son rang et sa tenue réelle ; cadence estimée par le récepteur 0,3 à 0,4 % sous celle du journal (cause non analysée) | `research/tools/ff1_croise_txlog.py`, `recoupement.json` |
| Journal sous `--offscreen` | Le dossier parent du journal doit exister (même règle que P0) : un journal placé DANS le dossier hors écran pas encore créé est refusé | essai d'intégration |
| Séance B, réglage R en tenue 8 | 30 Mio demandent ≈ 469 états (31,4 s) : la rafale R utilise un fichier de 24 Mio (≈ 375 états, 25,1 s) ; T, T tenue 6 et code 4 gardent 30 Mio | procédure §0, §2 |
| Séance B et outillage du labo | `lab-run.sh --play` ne lance que `lab-tx` : émetteur lancé séparément ; le signe d'affichage (`"type":"first_present"`) est déjà compatible ; le contrôle `txcheck`, l'analyse et le déchargement du labo ne connaissent pas FF1 (adaptations listées, `research/lab/` non modifié) | procédure §5 |

## Relecture adverse des lots L4 à L6 (2026-12-04)

Trois relecteurs adverses (protocole, unidirectionnalité et robustesse ; code, tests et
non-régression ; chiffres et conclusions) ont rendu 26 constats, aucun bloquant (12 importants,
14 mineurs). Chacun a été revérifié par le correcteur (lecture du code, exécution, recalcul) ; les
26 sont fondés. **Rien de ce qui suit n'est une mesure physique : aucune trame FF1 n'a encore été
filmée par un téléphone.** Les sections ci-dessus portent les textes corrigés ; ce tableau résume
les changements de COMPORTEMENT et les décisions qui restent à prendre. Détails : section
« Relecture adverse : ce qui a changé » de chaque rapport (`FF1_L4_transport.md`,
`FF1_L5_emetteur.md`, `FF1_L6_recepteur.md`, `FF1_seanceB_procedure.md`,
`data/ff1_integ/README.md`).

| Point | Changement | Preuve |
|---|---|---|
| Émission bornée par défaut (lot L5) | **Carrousel continu par défaut** de `vorqalux-tx send --profile fast` ; un seul tour sur demande explicite (`--single-pass`, avertissement) ; `--loop` accepté (défaut). Conforme à `FastConfig::max_tours = None` (« cas du produit ») et à l'unidirectionnalité : l'émetteur ne sait pas quand la caméra démarre | tests `fast_args`, `tests/cli.rs`, `tests/ff1_croise.rs` (TEST) ; SIMULATION : arrivée à l'état 40 en un tour → INCOMPLETE |
| Choix de la session par le récepteur hors ligne (lot L6) | `--expect-sha256` (ou `--tag`) choisit la session ; une autre émission en tête de capture est listée, plus attachée ; sans critère : premier manifeste (limite écrite) | test `code3_roundtrip…` (capture « autre émission puis fichier attendu ») et test unitaire du choix (TEST, canal SIMULÉ) |
| Entrées hostiles de `fast-decode` | horodatages qui reculent ou sautent : remplacés et comptés, durées saturées (le profil `dev` paniquait) ; `luma_offset` aberrant au milieu du jeu : image sautée, lecture poursuivie | tests unitaires `fastdecode`, `capture` (TEST) |
| Rebouclage des ESI (lot L4) | sans rattrapage, les tours utilisent `[0, 2²⁴)` (14 716 tours au code 3, ≈ 4,4 jours pour 30 Mio) ; ordre de grandeur corrigé ; pas de décalage par cycle (répétition exacte après le cycle, documentée) | test `without_catchup_tours_use_the_whole_esi_space` (TEST), CALCUL |
| Seuil couvert par ε au réglage T | colonne m = 6 de la table D5 ; ε = 10 % couvre ≈ 4 % de pertes indépendantes en un passage au réglage T (ε = 6 % : ≈ 2 %) | `data/ff1_L4/seuils_m6.csv` (SIMULATION) |
| Couverture de non-régression | `vq-rx` avec un fichier à 3 fenêtres (ρ = 0 et 5 %), la configuration exacte de la séance B (120 chunks, W = 128, arrivée tardive, motif A-r2 rejoué), deux sessions entrelacées (la mutation « étiquette de la première session » est désormais détectée) ; tests de `fast-logical` (motifs, comptage, concordance avec `vq-rx`) ; statut final de `fast-decode` (fonction pure) ; essai croisé émetteur → caméra synthétique → récepteur en test cargo | `crates/rx/tests/ff1_transport.rs`, `apps/cli/src/fastlogical.rs`, `apps/desktop/tests/ff1_croise.rs` (TEST) |
| Critères déclarés atteints à tort | L4 « SHA-256 identique dans tous les cas » : partiellement atteint (1 Gio : 1 cas sur ≈ 9 ; 1 Mio : 28 cas effectifs sur 36) ; L4 « ε à ± 1 point » : 20 cas sur 36, non atteint ; L5 « 0 octet » : contrôle de plomberie ; L6 « ± 5 % du CALCUL » : non atteint tel qu'écrit (+ 8,7 %) | sections ci-dessus |
| Lenteur du PC | rendu ≈ 10 fois plus lent qu'au lot L3 à 13–27 % de charge, code inchangé : **pas la charge** ; cause non établie ; contrôle bloquant ajouté à la procédure de la séance B (voir « Précisions de la séance B (2026-12-04) ») | `data/ff1_L5/ff1_bench_render_relecture.csv` (TEST, machine chargée) |
| Procédure de la séance B | deux rafales principales (≈ 15 min d'immobilité), rafales 3 et 4 facultatives (≈ 60 min, après déchargement), variantes fixées d'avance ; réussite = rafale 2 seule ; toutes les rafales publiées ; décodage 9 à 12 min (voir « Précisions de la séance B (2026-12-04) ») | `research/reports/FF1_seanceB_procedure.md` |

**Décisions laissées ouvertes** (proposées, non prises) : (1) redéfinir le critère L6
« ± 5 % du CALCUL » comme « ± 5 % du débit brut × 0,998 » pour un passage en une fenêtre ;
(2) le sort du test temporel préexistant `long_trace_analysis_is_not_quadratic` (seuil mural de
30 s, échec récurrent sous charge : 35,4 s, 31,2 s, 33,5 s) : le rendre relatif (rapport des
durées de N et 4N) ou l'ignorer par défaut : il n'a PAS été modifié, les tests existants devant
rester inchangés ; (3) une option `--resume-state` de l'émetteur (reprise du carrousel), non
réalisée ; (4) l'adoption de l'ε recommandé, provisoire, après la séance B.

Validation après corrections (TEST, machine chargée) : `cargo clippy --workspace --all-targets
-- -D warnings` propre ; `cargo test --workspace --offline --no-fail-fast` : 676 réussis, 0 échec,
17 ignorés (avant la relecture : 663 / 1 / 17) ; essai croisé refait en petit format après
corrections (3 chunks et caméra arrivée 2 s après la première image ; phases 0, 8, 16, 25 ms) :
PASS, SHA-256 identique (SIMULATION). Aucune trame FF1 n'a encore été filmée par un téléphone.

## Précisions de la séance B (2026-12-04)

Ajout après la première séance physique FF1 ; les décisions ci-dessus ne sont pas réécrites.
Preuves : `research/reports/FF1_seanceB.md` et ses pièces `research/reports/data/ff1_seanceB/`. Écran du
PC (3200 × 2000, 120 Hz) filmé par le Galaxy S24+ (3840 × 2160, 30 i/s, pose 8 ms, ISO 110),
canal unidirectionnel, brut rapatrié puis décodé HORS LIGNE sur le PC par `vorqalux fast-decode`.

- **Mesures** (une rafale par réglage, SHA-256 identique à chaque fois) : code 1, tenue 8, 24 Mio,
  cadrage 0,946 : 977,8 Kio/s utiles, 0 bloc perdu ; code 3, tenue 8, 30 Mio, cadrage 1,030 :
  **1 303,5 Kio/s**, 0 perdu (critère de la séance atteint) ; code 3, tenue 6 (EXPÉRIMENTALE),
  30 Mio, cadrage 0,964 : **1 745,4 Kio/s**, 0 perdu ; code 5 expérimental, tenue 6, 30 Mio,
  cadrage 1,031 : 1 990,5 Kio/s, 4,15 % de blocs perdus rattrapés par le carrousel. F-r1 (0,946)
  et F-r3 (0,964) ont été filmées hors de la cible de cadrage de l'outil (1,00 à 1,05).
- **Statut des codes.** Code 3 (2/3) : un transfert réussi à tenue 8 (F-r2) et un à tenue 6
  (F-r3), une rafale chacune, sans répétition ; F-r3 a été filmée hors de la cible de cadrage
  (0,964). La tenue 6 reste EXPÉRIMENTALE : F-r3 fournit 621 états au code 3, soit plus que les
  ≥ 500 de la décision 3 pour ce seul code, mais l'adoption de la tenue 6 n'est pas décidée ici.
  Code 5 (4/5) : expérimental, passé SANS marge (pertes au-delà de ce que ε = 10 % couvre en un
  passage selon D5). Code 4 (3/4) à tenue 6 : prédit par le rejeu en coset (0,015 % de pertes au
  cadrage 1,031, NET ε = 10 % 1 790,9 Kio/s ; prédiction pour un code non affiché, jamais
  vérifiée), **non filmé**.
- **REJEU** : produit = rejeu bloc à bloc ; erreur dure 2,95 à 5,84 % ; bord gauche à 9 à 13 %
  (cause non établie). **NOT RUN** : temps réel sur le téléphone, code 4 à tenue 8 prévu au plan
  (F-r4 a été filmée hors plan au code 5), code 4 à tenue 6, répétitions, fichiers > 30 Mio,
  autres appareils.
- **Correction de la précision L6 sur le coût du récepteur.** L'écart « 12 fois, cause non
  établie » (détection des marqueurs ≈ 290 ms par image contre 22,9 ms au lot L1) s'explique pour
  l'essentiel par la **session Windows verrouillée**, vraisemblablement en place pendant le lot L6
  (`LogonUI` relevé à 7 h ; état non relevé pendant le lot). Deux mesures du 2026-12-04 (TEST,
  pièces `research/reports/data/ff1_seanceB/session_verrouillee/` ; état de la session relevé dans
  `STATUS.md`) : rendu d'un état, préparation p50 du pool de 8 fils, 29,5 ms session verrouillée
  (`controle_T8.json`) contre 5,0 ms session ouverte (`controle_T8_deverr.json`), même binaire et
  même commande, soit ≈ 5,9 fois (CALCUL : 29,5 ÷ 5,0) ; front de `fast-decode` 388 ms par image
  (lot L6, réglage T, `FF1_L6_recepteur.md` §6) contre 48,8 ms (essai croisé pleine résolution
  de 120 images synthétiques, autre commande, `pleine_T8/decode.json`), machine chargée les deux
  fois, soit ≈ 8 fois (CALCUL : 387,7 ÷ 48,8). Le micro-banc Python ne montre pas de
  ralentissement sur un cœur P (`STATUS.md`). La lenteur du rendu sur un seul fil (≈ 10 fois,
  précision L5) a vraisemblablement la même cause, mais le fil unique n'a pas été remesuré
  session ouverte. L'écart total sur une rafale réelle dépasse ces ≈ 8 fois (au réglage T :
  1,67 image/s au lot L6 contre 19,66 sur F-r2, ≈ 12 fois) ; le reste (charge de la machine,
  images réelles contre synthétiques) n'est pas mesuré. Sur les vraies rafales, session ouverte :
  front 31,7 à 54,6 ms par image, dont marqueurs 18,3 à 39,0 ms, décodage complet de 932 images
  en 44,5 à 92,1 s (TEST, `research/reports/data/ff1_seanceB/F-rN/decode.out`) ; le temps réel n'est
  pas atteint pour autant (10 à 21 images/s pour 30 requises, sur 32 fils).

## Précisions du lot L8a (2026-12-04)

Ajout du lot L8a (cœur temps réel du récepteur, mesuré sur PC) ; les décisions ci-dessus ne sont
pas réécrites. Preuves : `research/reports/FF1_L8a_temps_reel.md` (son §12, écrit après relecture
adverse, prime sur ses §0 à §11), `research/reports/FF1_L8a_banc_appareil.md`, pièces
`research/reports/data/ff1_L8a/` et `research/reports/data/ff1_L8a_banc/`. **Rien n'a tourné sur le
téléphone : tout coût sur l'appareil reste NOT RUN.** Mesures sur PC, session déverrouillée,
machine chargée par d'autres lots.

| Point de l'ADR | Précision ou contradiction | Preuve |
|---|---|---|
| Budget : « 2 à 4 ms avec suivi par région » (marqueurs) | Réalisé (`ff1::track`, désactivé par défaut hors temps réel) : 1,40 ms médian par image suivie sur 932 images réelles A-r1 (21,1 ms en détection complète), coins identiques au bit près, repli sur détection complète (perte, incohérence, contrôle périodique, image noire) | rapport §2 (REJEU, TEST) |
| D6 : « homographie figée et champ de décalages recalculé une image sur N » | L'homographie n'est PAS figée (recalculée à chaque image sur les marqueurs suivis) ; champ recalculé sur des images ancres. N = 4 perd 0,805 % des blocs sur la rafale réelle F-r3 (code 3, tenue 6 ; 36 344 / 36 639), N = 1 et N = 2 aucun : **N = 2 par défaut** ; coût de N = 2 en tenue 8 sur images réelles non établi | rapport §3 (SIMULATION), §12.4 (REJEU) |
| D6 : fils à grain grossier, sans fork-join par image | Réalisé (`ff1::realtime`, `Ff1Realtime`) : front × 2, étalonnage × 1, LDPC × 2, files bornées, entrée jamais bloquante ; `rayon` confiné hors du temps réel (`vq_fast::par`) ; sans surcharge, mêmes états et mêmes blocs que `Ff1Receiver` | rapport §4 (TEST) |
| D6 : dégradation (1) à (4) | Réalisée et comptée par cause. Règle (1) : file pleine → retirer d'abord l'image en file dont les deux voisines sont gardées (rangées prédites couvertes en tenue 8), jamais deux images consécutives tant qu'un autre choix existe ; en tenue 6 aucune image n'est redondante. Les états jamais vus (toutes leurs images perdues) sont comptés comme perdus | rapport §4, §12.2 (TEST) |
| L6 : coût de l'étalonnage + π⁻¹ et des lots LDPC | Corrigés sans changer un bit décodé : égalisation ÷ 4,8, échantillonnage ÷ 1,9, étage d'étalonnage 29,6–35,0 → 18,7–19,8 ms par état, LDPC à mémoire gardée − 5 %. Sur un fil, images réelles (extrait F-r3) : front 105,6 → 66,6 ms par image (hors ligne) → 34,7 ms (suivi + N = 2) | rapport §5, §12.5 (TEST) |
| Temps réel, PC, 2 + 1 + 2 fils (`vorqalux fast-decode --realtime`, rejeu cadencé) | Rafales réelles de la séance B (REJEU) : ×1 tenu (F-r3, code 3, tenue 6 : 0 état et 0 bloc perdus, SHA-256 identique, 3 essais sur 3 ; F-r1, code 1, tenue 8 : 0 état perdu, 2 essais sur 2, avec un binaire intermédiaire) ; **marge 1,0 au mieux** (×1,25 non tenu) ; au contrôle d'intégration, machine sans autre lot, ×1 n'est tenu que **2 fois sur 5** sur F-r3 (0 à 78 états perdus sur 621, front 44 à 54 ms médian par image ; fichier reconstruit dans tous les cas grâce au carrousel) et 3 fils de front perdent 1 état : le pipeline est au bord de la cadence sur ce PC ; **la marge ≥ 3 visée n'est pas atteinte** ; étage limitant : le front. La marge 1,5 mesurée d'abord sur images synthétiques ne se transpose pas | rapport §12.3 et §13 (REJEU + TEST) |
| PARAMÈTRES de D6 | Valeurs PC : N = 2, 2 + 1 + 2 fils, files 3 / 4 / 4 ; affinités, classes de cœur et nombre de fils de front à fixer par le banc sur l'appareil (`research/tools/ff1_bench_phone.sh run`, binaire `vq_fast_bench` aarch64, NOT RUN) | rapport §9, banc §2 à §4 |

Conséquence pour L8 : le temps réel sur le téléphone n'est pas acquis. Sur ce PC, deux fils de
front ne suffisent pas de façon répétable à 30 i/s ; le S24+ a des cœurs plus lents. Avant d'intégrer
`FastSession` à l'application, il faut la mesure du banc sur l'appareil, puis au besoin réduire
le coût du front (recalage 13 ms et échantillonnage 12 ms par image sur un fil sont les deux
postes restants) ou lui donner plus de fils.

## Précisions du lot L8b (2026-12-04 et 2026-12-05)

Ajout du lot L8b (front temps réel du récepteur mesuré sur PC ; analyse du bord gauche) ; les
décisions ci-dessus ne sont pas réécrites. Preuves : `research/reports/FF1_L8b_front.md` (ses § 6 bis,
12 et 13 priment sur le reste), `research/reports/FF1_bord_gauche.md`, pièces
`research/reports/data/ff1_L8b/` et `research/reports/data/ff1_bord_gauche/`. **Rien n'a tourné sur le
téléphone.**

| Point de l'ADR | Précision ou contradiction | Preuve |
|---|---|---|
| D6 : « affinité par classe de cœur » (paramètre) | Sur un processeur hybride (PC, 8 P + 16 E), les fils NON épinglés sont placés par le système tantôt sur les cœurs P, tantôt sur les cœurs E (plus de 100 images sur 932 sur cœur E dans 41 essais sur 60, la majorité dans 11 sur 60), et chaque image coûte ≈ 2,1 fois plus sur un cœur E : cause ÉTABLIE de la dispersion dans les séries instrumentées du lot L8b, cause PROBABLE de la dispersion « ×1 tenu 2 fois sur 5 » du lot L8a (non instrumenté). Épinglage par étage réalisé (`--pin p-cores`, listes par étage ; Windows, et Linux/Android compilé mais jamais exécuté) : 0 image sur cœur E sur 176 essais épinglés. L'affinité n'est plus un réglage facultatif : à fixer et à MESURER sur l'appareil (politique `fastest` prévue pour un seul cœur « prime », non mesurée). L'épinglage ne protège pas d'une charge concurrente sur les cœurs P (contrôle du § 13) | rapport § 3, § 4, § 6 bis, § 13 (REJEU + TEST) |
| D6 : recalage amorti | Sur F-r3, une image ancre sur 2,85 porte tout le recalage : p95 du front = coût d'une ancre. Recalage accéléré de 32 % sans changer un bit (sorties hors ligne identiques au bit près, refait au contrôle d'intégration ; états identiques en temps réel dans 135 essais propres sur 135) | rapport § 3.2, § 5, § 6 bis, § 13 (TEST, REJEU) |
| Temps réel, PC (marge ≥ 3 visée) | **Non atteinte** : marge 2 avec 3 fronts épinglés sur les cœurs P, machine au calme (×1 à ×2 tenus 8 fois sur 8 chacun dans la campagne des agents ; au contrôle d'intégration, machine chargée, ×2 tenu 3 fois sur 5, dont 3 sur 3 au calme) ; ×2,5 jamais tenu (0 sur 8 et 0 sur 3, fronts occupés à 92 à 94 %) ; 1,5 avec 3 fronts non épinglés dans la campagne des agents ; 2 fronts épinglés : ×1 à ×1,5 tenus, ×2 jamais (0 sur 5). Banc de rejeu muni d'une lecture anticipée (les arrêts du lecteur du brut avaient faussé la première campagne). Téléphone : NOT RUN | rapport § 6 bis, § 13 (REJEU + TEST) |
| PARAMÈTRES de D6 | Sur PC : 3 fronts épinglés sur les cœurs rapides ; sur l'appareil : classe de cœur de chaque fil, nombre de fronts, coût d'une ancre, à mesurer avec le relevé de cœur par image | rapport § 9 |
| D3 et L1 : étalonnage aveugle `a-hist64x2-w8` (zones 2 × 2), pas d'égalisation entre cellules | Le défaut dominant sur F-r3 est un flou anisotrope variable dans le champ, présent dans l'image brute (interférence entre cellules voisines), d'origine physique non établie. En REJEU (outil de labo `ff1-labreplay ff1-edge`, rien dans le produit), un égaliseur à voisinage AVEUGLE sur tout l'écran et un étalonnage aveugle par zones 8 × 5 ramènent les blocs perdus de 0,63 / 7,45 / 16,7 % à 0 / 0 / 0,003 % aux codes 4 / 5 / 6 ; information par cellule 0,866 → 0,942 bit. Une seule rafale au moment du lot (validation sur les quatre rafales : voir le rapport). Le réglage gelé par L1 reste celui du produit tant que la correction n'y est pas portée sous une précision de cet ADR | `FF1_bord_gauche.md` § 0, § 3 (REJEU) |

## Précisions du lot L8 (2026-12-05)

Ajout du lot L8 : récepteur FF1 temps réel dans la bibliothèque native Android et dans
l'application. Les décisions ci-dessus ne sont pas réécrites. Preuves :
`research/reports/FF1_L8_android.md` (ses § 13 et 15 priment sur le reste), pièces
`research/reports/data/ff1_L8/`. **Toute la partie native et applicative a été validée sur PC
(TEST, REJEU, SIMULATION). Sur le téléphone, rien n'a tourné par l'application : NOT RUN.**
Seule mesure sur l'appareil : le banc en ligne de commande du 2026-12-05 (`research/reports/FF1_L8_banc_S24.md`).

| Point de l'ADR | Précision ou contradiction | Preuve |
|---|---|---|
| D6 : récepteur temps réel sur l'appareil | `vq_ffi::session::fast::FastSession`, en Rust sûr, possède `Ff1Realtime` et le transport de P0 inchangé (`Ff1Ingest` → `vq_rx::Receiver` persistant, reprise, SHA-256 relu). Interface JNI ABI 2 : 11 fonctions `nativeFast…`, 30 symboles. Décodage identique au PC au bit près sur l'extrait F-r3 (trois empreintes), par Rust et par JNI depuis la JVM du PC | rapport § 0, § 1, § 7 (REJEU) |
| D6, règle (1) : le fil caméra n'attend jamais | La soumission prend deux verrous courts. Elle n'ajoute aucune allocation à celles de `vq-fast` : égalité exacte des comptes. Le relevé des compteurs de `vq-fast` recopie ses échantillons de retards sous un verrou que le fil caméra prend aussi : `vq-ffi` borne ce coût par une période adaptative (verrou tenu ≤ 0,2 % du temps) et le publie. Dette de `vq-fast` : accesseur des seuls compteurs | rapport § 4, § 9.2b, § 13 N1 et N9 (TEST, CALCUL) |
| Pertes du temps réel (`states_lost`) | Une pause de l'application n'est pas une perte. La pause vide et arrête le pipeline, et ingère tout avant de suspendre `vq-rx`. La reprise démarre un pipeline neuf, compteurs cumulés par segment | rapport § 4, § 13 N4 (TEST) |
| Vérification du fichier | `PASS` exige le SHA-256 RELU sur disque égal au manifeste, et à `expect_sha256` s'il est donné ; relecture impossible : `FAIL` | rapport § 5, § 13 N2 et N5 (TEST) |
| Règle de code natif | Aucun `unsafe` hors de `jni_api.rs`. L'épinglage par étage et la sonde du cœur appellent les deux appels système qui y sont placés | rapport § 4, § 13 N3 |
| Capture | Séquence du labo des séances réussies : 3840 × 2160 à 30 i/s, pose 8 ms, ISO 110, AWB et AF verrouillés, traitements coupés. Verrous confirmés comme `checkLock` : résultats postérieurs au verrouillage seulement, admission à partir du résultat qui confirme | rapport § 12.2, § 13 A2 (TEST de la logique ; caméra NOT RUN) |
| Directive du 2026-12-05, point F (budget réel sur Android) | Mesures prêtes, une fois par seconde : débit soutenu, files, chauffe, mémoire, CPU par fil, cœur par image, fréquences, durée du relevé. L'énergie est un CALCUL sur les seuls intervalles débranchés (`EXTRA_PLUGGED` = 0), unité du courant vérifiée par le compteur de charge, sinon `null` motivé. GPU non sollicité. **Aucune de ces grandeurs n'est encore mesurée dans l'application** : commandes au § 12.8 (identité, sans et avec caméra, 5 min, 1 h, énergie débranchée, essai réel) | rapport § 12.4, § 12.8, § 13 A1 |
| PARAMÈTRES de D6 | Bibliothèque native : 2 fils de front par défaut, 1 étalonnage, 2 LDPC, files 3 / 4 / 4. **Application : 4 fils de front par défaut** (choix fait par délégation du propriétaire après le banc sur l'appareil : le S24+ se bride en 2 à 3 minutes, plafond de fréquence divisé par deux ; bridé, 2 fils perdent 1 à 21 états par minute, 3 fils tiennent 4 passes de 60 s sur 5, 4 fils 4 sur 4 ; marge entre ×1,25 et ×1,5 : `research/reports/FF1_L8_banc_S24.md`, banc en ligne de commande, caméra arrêtée). Épinglage à fixer d'après `cpu.frames_by_core` mesuré dans l'application (plan d'exemple seulement) | rapport § 2, § 12.8 |

## Précisions du lot L8c (2026-12-05)

Ajout du lot L8c (égaliseur à voisinage dans le récepteur) ; les décisions ci-dessus ne sont
pas réécrites. Preuves : `research/reports/FF1_L8c_egaliseur.md`, pièces
`research/reports/data/ff1_L8c/`. **Rien n'a tourné sur le téléphone.**

| Point de l'ADR | Précision ou contradiction | Preuve |
|---|---|---|
| D3 et L1 : pas d'égalisation entre cellules ; précision L8b (égaliseur à voisinage aveugle, outil de labo seulement) | Porté dans le produit en OPTION EXPÉRIMENTALE, coupée par défaut (`vq_fast::ff1::neighbor`, avant l'étalonnage a-hist64x2-w8 inchangé ; zones 8 × 5, fenêtre de 8 états, pilotes et bourrage) : `Ff1ReceiverConfig::neighbor_eq`, `fast-decode --neighbor-eq`, champ `neighbor_eq` de `FastSession`, banc. Option coupée : décodage identique au bit près (F-r3 contre le binaire d'avant ; empreintes synthétiques relevées sur l'arbre d'avant). Module de l'égaliseur du produit égal au prototype au bit près (F-r3, 0 valeur sur 695 520 000 par code) ; en coset (module appelé par l'outil de labo), codes 4 / 5 / 6 : 0 / 1 / 123 blocs perdus (produit actuel : 257 / 2 822 / 5 708), GMI 0,866 → 0,944 ; chemin complet du récepteur vérifié sur données réelles au code affiché 3 seulement (`fast-decode`, PASS, 0 bloc perdu) | rapport § 4 (REJEU) |
| Écart au prototype | Un état écarté de l'étalonnage (mauvaise identité) sort aussi de la fenêtre de l'égaliseur | rapport § 2 (TEST) |
| D6 : budget de l'étage d'étalonnage | Sur PC, +3,0 à 3,9 ms p50 par état pour l'égaliseur (étage d'étalonnage ×1,26 à ×1,28 en temps réel, ×1,46 à ×1,68 au banc d'un fil) mais LDPC −35 % (itérations 3,36 → 2,10 au code 3) : charge totale dans la dispersion entre passes ; ×1 tenu 2 fois sur 2 avec l'option (F-r3, 3 fronts). Téléphone : le banc S24 concluait qu'un égaliseur à voisinage en plus ne tient pas sans réduire le coût du front ; par CALCUL, étage d'étalonnage bridé à 35–50 ms pour 50 ms à ×1 (tenu à la limite), limitant à ×1,25 ; variantes moins chères (application `f32`, apprentissage un état sur 2) : au plus −35 % sur l'égaliseur ; **à mesurer** (banc, NOT RUN) | rapport § 5 (TEST, REJEU, CALCUL) |
| D3 : identité PC / téléphone | Opérations de base `f32`/`f64` dans un ordre fixe, sans `libm`, sans FMA, sans parallélisme ; vecteur figé écrit en dur ; arm64 NOT RUN | rapport § 3 |

Activation par défaut : NON décidée. Faits depuis, à l'intégration (rapport § 12) : option
tracée dans la vue de configuration de `FastSession` ; rejeu des quatre rafales avec
l'implémentation du produit. Préalables restants : banc sur l'appareil avec l'option (coût et
tenue, à froid et bridé), identité arm64.

## Révision FF1-H : sessions à types mêlés (8-MR) (2026-12-05)

Conception du lot produit A5 (signal 8-MR, « FF1-H » de l'ADR 0013 D3 (8)), écrite avant tout code.
Elle amende cet ADR sans réécrire les sections précédentes. Sources : directive du 2026-12-05
(point G), orientation de l'utilisateur du 2026-12-05 au soir (« plage dynamique de débits
extrêmement large à partir d'un signal optique unique »), décisions D-k1 à D-k7, prises par délégation du propriétaire
(révision de l'ADR 0013 après C0), `research/reports/C0_calage.md`, note de faisabilité du multi-rendement
(MRD, hors dépôt), lecture du code cité fichier et ligne (état du dépôt au commit `579fd34`).
**Rien ici n'est une mesure nouvelle.** Les nombres viennent des pièces de C0 (MESURE à la main,
REJEU) ou d'un CALCUL versé : `research/reports/data/architectures_plan/apres_c0_ff1h_programmes.py` et
sa sortie `apres_c0_ff1h_programmes.out` (§ 1 à § 8 ci-dessous : « CALC § n »). Le téléphone est
tenu à la main dans toutes les séances (D-k1) ; « récepteurs » = modes de capture et distances du
même appareil, filmés en séquence. **Corrigée après relecture** le même jour (table finale) : le
registre de G, l'échelle de récepteurs, la règle de prédiction et les définitions de la plage
dynamique et du coût au plus fort sont UNIQUES et se trouvent dans l'ADR 0013 (révision après C0,
Rév. d et D-k7 ; `apres_c0_registre.py`) ; cette révision n'en garde aucune copie divergente.

**Dérogation écrite (D-k3 (a)).** L'ADR 0013 D2.8 exige le registre de G committé « avant tout code
du lot produit A5 ». A5 démarre maintenant avec un programme PARAMÉTRABLE ; aucun programme n'est
figé dans le code. Le registre de G provisoire (révision de l'ADR 0013) est committé avant la
séance G, pas avant le code.

**Ce que cette révision remplace** (lignes de cet ADR avant la révision) :

| Texte remplacé | Lieu | Devient |
|---|---|---|
| Bandeau : « drapeaux : bit 0 = mode mire ; bits 1 à 7 écrits à 0 » | D1, l. 178 ; précision L3, l. 637 | bit 1 = session à types mêlés ; bits 2-3 = période ; bits 4 à 7 écrits à 0 et refusés (§ 2) |
| « Cellule de 2 px par défaut ; 3 px en repli » ; bornes « `c` ∈ {2, 3, 4} » | D1, l. 189 ; précision L3, l. 638 | `c` ∈ {2, 3, 4, 6, 8, 12} (§ 1.1) |
| « Changement de session (format, drapeaux, étiquette) : nouvelle époque » | précision L3, l. 640 | inchangé en session à un type ; en session mêlée, la session ne contient ni la cellule ni le code (§ 2) |
| Un code par session (réglages S, R, T ; « une rafale = un code ») | D4, D7, décision 2, l. 678-684 | un programme de types par session (§ 1) ; une session à un type reste FF1 actuel |
| `FastCarousel` à une voie et un `m` | D5, l. 319-324 ; précisions L4, l. 716-719 | un tourniquet par type, quota partagé (§ 3) |
| « Multi-récepteurs à plusieurs résolutions … FF1 vise un récepteur 4K posé » ; « Téléphone tenu à la main » hors usage | D10, l. 430-431 et 435 ; décision 2, l. 682-684 | la main est la condition de référence (D-k1) ; FF1-H vise une échelle de récepteurs (§ 6 bis) |

« Rendement adaptatif : impossible sans retour » (D10) reste vrai : le programme est fixé par
l'opérateur avant l'émission ; aucun récepteur ne le négocie.

### 1. Définition

**1.1 Types.** Un type est un couple (cellule `c`, identifiant de code). Un programme a de 1 à 6 types
distincts (`MAX_TYPES = 6`). Cellules admises : 2, 3, 4, 6, 8, 12 px ; codes : ceux du jeu admis
(0 à 3 décidés, 4 à 6 avec `--experimental-codes`, comme aujourd'hui). Chaque type porte des
symboles RaptorQ nouveaux du MÊME fichier ; le type le plus robuste suffit seul à reconstruire le
fichier (§ 1.3).

Ce que la géométrie paramètre déjà, d'après le code : `Ff1Format` porte la cellule
(`crates/fast/src/ff1/geometry.rs` l. 53-66) ; la grille `CellGrid` est générique en cellule, pilotes
au pas de 8 cellules (`crates/fast/src/layout.rs` l. 214-233 ; `ff1/mod.rs` l. 63) ; capacité, bourrage
et symboles par état se déduisent de `D` et du code (`geometry.rs` l. 199-216) ; π ne dépend que de `D`
(`geometry.rs` l. 274) ; format de condition par cellule (l. 285) ; tuile du recalage
`max(12 · 8 · c, 128)` px (`crates/fast/src/front.rs` l. 1684) ; fenêtre d'échantillonnage à 9 points
seulement si `c × échelle ≥ 3` ET `window > 0` (l. 1502 ; défaut 0, un point par cellule).
Ce qui ne l'est pas : `MAX_CELL_PX = 4` et son contrôle (`geometry.rs` l. 45, l. 142-144) ; un seul
`geo` par front et un cache de 2 géométries (`ff1/front.rs` l. 567, l. 992) ; un décodeur par session
(`ff1/decode.rs` l. 401-431) ; l'amorçage par énumération essaie `cell_px: 2` (`ff1/front.rs` l. 883),
sans effet (il ne lit que le bandeau).

**16 px : représentable, sans intérêt à M = 20** (corrigé après relecture). L'octet [7] porte la
cellule sur 4 bits (`banner.rs` l. 79, l. 111-112) ; 16 ne s'y écrit pas tel quel, mais une valeur
libre du quartet pourrait la coder par une table dans `to_message` et `from_message`, sans nouvel
octet (un récepteur antérieur la refuserait : `CellPx`). Le vrai obstacle est ailleurs : à M = 20 sur
3200 × 2000, la cellule de 16 px n'a qu'un bloc du code 1 (3 symboles par état) et aucun des codes 0,
2, 3 ; à M = 32 sur 3200 × 2000, aucun bloc aux codes 0, 2, 3 ; en E6, les marqueurs de M = 20 font
9,5 px, sous le seuil de 10 px. 16 px est donc sans intérêt tant que M n'est pas porté à 32 au moins
et que l'écran n'est pas au moins 3840 × 2160 (CALC § 2, § 9). Retenu : 12 px au plus.

Capacité par état (CALCUL exact de `geometry.rs`, 3200 × 2000, M = 20 ; CALC § 2) :

| `c` | Cellules de données `D` | Pilotes | Code 0 : B / S | Code 1 : B / S | Code 3 : B / S | Bourrage connu au code 3 (bits) |
|---|---|---|---|---|---|---|
| 2 | 1 102 500 | 17 500 | 58 / 173 | 66 / 263 | 59 / 353 | 6 516 |
| 3 | 489 450 | 7 839 | 26 / 77 | 29 / 115 | 26 / 155 | 6 474 |
| 4 | 275 650 | 4 350 | 14 / 41 | 16 / 63 | 14 / 83 | 15 586 |
| 6 | 122 042 | 1 914 | 6 / 17 | 7 / 27 | 6 / 35 | 10 586 |
| 8 | 68 900 | 1 100 | 3 / 8 | 4 / 15 | 3 / 17 | 13 172 |
| 12 | 30 496 | 493 | 1 / 2 | 1 / 3 | 1 / 5 | 11 920 |

(B blocs par état, S = B·m − 1 symboles de données : la case 0 du bloc 0 porte le manifeste.) La
taille de bloc `n` (16 576 à 18 720 bits) et l'alignement `k = 96 + 2 048·m` ne changent pas ;
l'entrelaceur est π de FF1 (Fisher-Yates, graine = constante ⊕ `D`), un par cellule, partagé par les
codes d'une même cellule. Aux grandes cellules, le manifeste coûte une case sur 6 (12 px, code 3) et
le bourrage connu dépasse les pilotes : il sert à l'étalonnage comme aujourd'hui
(`PilotCalibrator::calibrate_with_known`). Codes courts (m = 1 ou 2) pour les grandes cellules :
hors lot (§ 8).

**1.2 Programme et disposition.** Un programme est une liste ordonnée de couples (type, `k_t`),
`k_t ≥ 1`, de période `p = Σ k_t` ∈ {16, 32, 64} (le bandeau en porte le code, § 2). Le type de
l'état de compteur `x` est `T[x mod p]` ; le compteur initial reste tiré au hasard (D1) et `p` divise
2³², donc la règle tient à travers le rebouclage du compteur. **Règle de disposition** (exacte,
déterministe, testée par vecteurs) : les types sont placés par fréquence croissante (`k` croissant,
puis ordre de déclaration) ; le plus fréquent prend toutes les cases restantes. Un type de `k` états
essaie les décalages `o` ∈ [0, ⌈p/k⌉), positions `o + ⌊j·p/k⌋` (j = 0 … k − 1) ; parmi les
décalages dont toutes les positions sont libres, il retient celui qui maximise la plus petite
distance cyclique aux cases déjà prises (égalité : plus petit `o` ; premier type : `o = 0`) ; si
aucun décalage n'est entièrement libre, chaque position avance jusqu'à la première case libre et le
décalage de déplacement total minimal est retenu. Un type placé sans collision a des écarts de
⌊p/k⌋ ou ⌈p/k⌉ états. Exemples (CALC § 6) :

- G-A `c2:3x10,c2:0x6` (registre unique) : résidus 0, 2, 5, 8, 10, 13 → c2:0, les autres → c2:3.
- G-C `c2:3x4,c2:2x3,c4:3x4,c8:0x5` (registre unique) : 0, 5, 10 → c2:2 ; 3, 7, 11, 15 → c2:3 ;
  1, 4, 8, 12 → c4:3 ; 2, 6, 9, 13, 14 → c8:0. Le type le plus fréquent (ici le plus robuste) prend
  les cases restantes : ses écarts ne sont pas réguliers (1 à 4 états).
- P-A `c2:3x12,c2:0x4` et P-C `c2:3x10,c3:3x3,c4:3x1,c8:3x1,c12:3x1` (première rédaction, pour
  mémoire) : CALC § 6.

(Le tourniquet pondéré « lisse » a été écarté : sur 20 000 programmes tirés, il donne des écarts
jusqu'à 12 états hors de [⌊p/k⌋, ⌈p/k⌉] ; la règle retenue, 4 au plus et 0 dans 83 % des cas ; essai
de conception non versé, la règle est fixée par ses vecteurs de test.)

**1.3 Symboles nouveaux et même fichier.** Tous les types tirent leurs symboles de la même
`TxSession` (même manifeste, même étiquette). Le carrousel garde UN compteur d'ESI par chunk
(`sent[i]`, `crates/sched/src/fast.rs` l. 368-379), partagé par tous les types : un symbole n'est
jamais émis deux fois dans un même tour, quel que soit le type de l'état qui le porte ; le pas des
tours devient `E = Q + m_max` (l. 229 : `Q + m` aujourd'hui), le dépassement d'un passage restant
< `m_max`. Chaque type a son propre tourniquet sur les chunks de la fenêtre (§ 3) : à lui seul, il
visite tous les chunks au fil des passages (un type rare ne voit qu'une partie des chunks dans un
passage : P-C à 8 Mio, 32 chunks, ≈ 9 états c12 par passage de ≈ 141 états ; CALC § 12) ; avec le carrousel continu (défaut, précision L5 l. 749),
un récepteur qui ne décode qu'un type accumule K + 2 symboles par chunk et reconstruit le fichier,
parce que les curseurs par type ne sont pas remis à zéro. C'est vérifié par le décodeur limité sur
des fichiers de plusieurs chunks (§ 7, tests : 32 et 64 chunks, une et deux fenêtres).

### 2. Format sur le fil

- **Octets du bandeau inchangés** (20 octets, CRC32C, RS(32, 24)). L'octet [7] porte déjà la cellule
  et le code de CHAQUE état (`banner.rs` l. 79) : c'est le type de l'état.
- **Octet [1] (drapeaux)** : bit 0 mire (inchangé) ; **bit 1 `FLAG_MIXED`** = session à types mêlés ;
  **bits 2-3 `v`** : `p = 16 · 2^v`, `v` ∈ {0, 1, 2}, `v = 3` refusé ; bits 4 à 7 écrits à 0 et refusés.
  Bit 1 à 0 ⇒ bits 2-3 à 0 (sinon refusé). Mire et bit 1 ensemble : refusé (la mire reste à un type).
  `FLAGS_KNOWN` (`ff1/mod.rs` l. 61) et le contrôle de `banner.rs` l. 104-106 sont étendus en
  conséquence.
- **Identité de session.** Bit 1 à 0 : `same_session` inchangé (`banner.rs` l. 141-143). Bit 1 à 1 :
  clé de session = (L, H, M, drapeaux, étiquette), **sans la cellule ni le code**
  (`Ff1Header::session_key()`). Graine de brouillage, pilotes, bourrage, mire : formules inchangées
  (étiquette, compteur, bloc ; `ff1/mod.rs` l. 89-120).
- **Étiquette et manifeste.** Une étiquette par session, la même pour tous les types. Le bloc 0 de
  chaque état, de tout type, porte le `ManifestV1` (D5 inchangé) : un récepteur qui ne décode que le
  type robuste reçoit le manifeste.
- **Compatibilité.** Une session à un type (bit 1 à 0) est identique octet pour octet à FF1 actuel :
  vecteurs figés `crates/fast/tests/vectors/ff1_golden_vectors.txt` inchangés, identité hors ligne
  sur F-r3 (§ 7). Un récepteur antérieur face à une session mêlée refuse chaque bandeau
  (`BannerError::ReservedFlags`, `banner.rs` l. 104-106) : aucune session NOUVELLE adoptée,
  bandeaux refusés comptés. S'il avait déjà adopté une session à un type de même étiquette, il
  continue d'identifier les états par prédiction (`ff1/front.rs` l. 1233-1240) et peut encore
  décoder correctement les états du même type (mêmes étiquette et graines) ; les autres échouent au
  CRC32C. L'intégrité reste garantie par le CRC32C et le SHA-256 ; un récepteur P0 se comporte comme devant FF1 (Conséquences,
  l. 594-596).

### 3. Émetteur

- **Carrousel** (`crates/sched/src/fast.rs`). `FastParams` porte `types: Vec<(m_t, B_t)>` et la table
  `T` ; une session à un type garde le chemin actuel bit pour bit (curseurs `cursor`, `cursor1`
  remis à zéro au changement de fenêtre, l. 404-409). En session mêlée : **un tourniquet par type**
  (`cursor_t`) et un tourniquet à part pour les blocs 0 de chaque type (`cursor1_t`, même raison que
  la précision L4 l. 716) ; ces curseurs ne sont PAS remis à zéro au changement de passage (ils
  continuent modulo la taille de la fenêtre). Justification (anti-résonance) : avec un curseur commun,
  quand `Σ k_t·B_t` d'une période est multiple de la taille de la fenêtre, les blocs d'un type tombent
  toujours sur les mêmes chunks et un récepteur qui ne lit que ce type ne finit jamais (MRD § 1.5) ;
  un curseur par type rend la suite des chunks d'un type indépendante de `p`, des autres types et de
  la longueur du passage. Quota d'un passage compté en symboles, commun à tous les types :
  `Q = ⌈(K + 2)(1 + ε)⌉` (un chunk sort du passage à `Q`, l. 369-385) ; pas des tours `E = Q + m_max` ;
  rattrapage ρ : cases réparties par type sur `B_t` (l. 236-249), ESI `2²³ + visite · m_max`
  (l. 417-418 au pas `m` aujourd'hui) ; ρ = 0 recommandé pour G. `fingerprint` et `save_state`
  (l. 458-498) incluent le programme. **Tour initial** (session mêlée seulement) : le carrousel
  part du tour `compteur initial mod tours_before_wrap` au lieu du tour 0 (l. 251-271) ; le compteur
  initial étant tiré au hasard (D1), un émetteur relancé apporte des symboles neufs à un récepteur
  qui reprend son magasin. Sans cela, le carrousel déterministe repart au tour 0 et réémet les mêmes
  ESI. Rebouclage de l'espace des ESI (l. 254, l. 372) : ⌊2²⁴ / E⌋ = 14 729 tours pour E = 1 139,
  soit 166 min d'émission continue pour G-C et 2 338 min pour G-A (`apres_c0_registre.out` § 7).
- **Producteur** (`Ff1StateProducer`, l. 613-760) : type de l'état par `T[compteur mod p]`, capacité
  par type, tampons au plus grand `8 + 256·m`, bandeau avec le type de l'état et les drapeaux.
  Rendu : une géométrie par type (cache de 6), π partagée par cellule.
- **Options de `vorqalux-tx send --profile fast`** (`apps/desktop/src/fast_args.rs`, `FastArgs`
  l. 74-158) : `--program "c2:3x12,c2:0x4"` ; grammaire : entrées séparées par des virgules, entrée =
  `c<cellule>:<code>x<nombre>`. Refus avant toute préparation (code de sortie 2) : `p` ∉ {16, 32, 64},
  plus de 6 types, type répété, cellule hors {2, 3, 4, 6, 8, 12}, code hors du jeu admis, format
  sans bloc (`FormatError::NoBlock`) sur l'écran RÉEL de l'émission (la capacité dépend de l'écran :
  à M = 20, c8 n'a aucun bloc sur 1920 × 1080, c12 aucun sur 2560 × 1440 ; CALC § 9), `--program`
  avec `--code` ou `--cell`, `--program` avec `--single-pass` (un seul tour ne donne au type robuste
  qu'une part f_t × Q de chaque chunk : le récepteur limité ne finirait jamais). Un programme à un seul
  type est ramené à FF1 à un type (bit 1 à 0) et le journal le signale. `--code` seul reste FF1 à un
  type. `--hold`, `--epsilon`, `--window`, `--module`, `--loop`, `--initial-counter` s'appliquent à
  toute la session. Avant l'émission, la commande affiche par type : B, m, S, NET D5 à la tenue
  choisie, et la table `T`.
- **Journal** (`apps/desktop/src/fast_log.rs`, format `vorqalux-ff1-txlog-1`, l. 2-39) : ligne `start`
  + objet `program` (`p`, types : cellule, code, nombre, m, B, S ; `slots` = `T`) ; chaque ligne
  `state` + `type` (indice), `cell`, `code`. En session à un type, aucune clé nouvelle (journal
  identique). Le contrôle de couverture et le rejeu (`ff1-run`) lisent ces champs.

### 4. Récepteur

**4.1 Pas de nouvelle époque sur changement de type.** Le front n'adopte une session (`adopt`,
`ff1/front.rs` l. 985-1007) que si la clé de session change (§ 2) ; l'assemblage n'ouvre une époque
que sur `session_change` ou sur un saut de compteur (`ff1/receiver.rs` l. 221-251) : un état d'un
autre type ne déclenche rien. En session mêlée, TOUTES les comparaisons de session du front passent
à la clé de session : `adopt` (l. 986 et 998), réamorçage (l. 1061), nouvelle session (l. 1140),
filtre `hpos` et cadence (l. 1157), demi-image étrangère (l. 1218). Un seul appel laissé sur
`same_session` casse la session mêlée : sans `hpos` (l. 1157), `without_banner` croît, le front se
réamorce toutes les 8 images (`REBOOTSTRAP_AFTER`, l. 92), adopte l'en-tête d'un autre type et ouvre
une époque. Gains des règles : en session à un type, remis à zéro sur tout changement de format,
comme aujourd'hui (l. 998-1000) ; en session mêlée seulement, remis à zéro sur changement de
(L, H, M). Les règles anti-fantômes des demi-images (l. 1216-1232) s'appliquent à la clé de session.

**4.2 Table des types.** Le récepteur tient `T[r]`, r ∈ [0, p), remplie par les bandeaux lus (type
de l'octet [7], compteur). Une lecture contraire à une entrée la rend « contestée » jusqu'à deux
lectures concordantes consécutives ; les rangées d'un état dont l'entrée est vide ou contestée sont
écartées avant démodulation et comptées (`rangees_sans_type`, `conflits_type`). Un septième type
distinct dans une session est refusé (`TypesEnTrop`). `T` est remise à zéro à chaque nouvelle
époque (`ff1/receiver.rs` l. 238-245) : un émetteur relancé avec un autre programme de même période
et la même étiquette n'hérite pas d'entrées « contestées » (sinon jusqu'à deux périodes écartées,
6,4 s à p = 64 ; CALC § 12). Sur C0, chaque état évalué a au moins un
bandeau lu portant son compteur : 614 / 614 (F-r6, 4K), 621 / 621 (F-t3, 1080p) (REJEU,
`research/reports/data/c0_calage/ff1/captures.csv`) ; la table est donc remplie en une période (0,8 s à
20 états/s, p = 16) ; à 720p et au-delà : NOT RUN (porte d'interprétation : prise GC-E4 en tête de la
séance G ; taux de bandeaux lus et d'états typés par T publiés).

**4.3 Une géométrie et un décodeur par type.** Chaque observation (`StateObservation`,
`crates/fast/src/front.rs` l. 1075) porte l'indice de son type ; `DemodPlan` prend la géométrie de
l'état observé, plus celle du front (`ff1/front.rs` l. 1282-1333) ; `StateAssembler` refuse de mêler
deux types dans un état (compté). Géométries de la session courante en cache (6 au plus, une par type) ;
π et π⁻¹ partagées par (L, H, M, cellule) (`Arc`) : 16,71 Mo pour les six cellules à 3200 × 2000
(CALC § 8) ; borne générale au § 6. Le registre des champs de
recalage amorti (`FieldRegistry`, `ff1/front.rs` l. 230-290) est indexé par cellule : une observation
n'utilise qu'un champ appris sur la même cellule, sinon elle calcule le sien.

**Étalonnage et égaliseur à voisinage : par cellule, communs aux codes d'une même cellule.** Le canal
vu par une cellule dépend de sa taille, pas du code : information mesurée en 720p (A-d6) 0,202
(2 px), 0,536 (3 px), 0,888 (4 px), 1,000 (8 px) (MESURE labo, `labo/information_directe.csv`) ; une
table y → LLR commune mélangerait ces canaux. Fenêtre de 8 états de la même cellule (D3, précision
L3 l. 641) ; un état écarté de l'étalonnage sort aussi de la fenêtre de l'égaliseur (précision L8c).
Le cache du codec plafonné du temps réel (`ff1/decode.rs` l. 239, 289-312) devient un cache par type.
`StateDecoded::session` porte le format (cellule, code) de SON état : l'ingestion lit `m` dans le code
de chaque état (`crates/rx/src/ff1.rs` l. 261-273), rien ne change dans `vq-rx`.

**4.4 Récepteur faible : ce qui tient à 0,33 puis à 0,17 px capteur par px d'écran.** Trame à M = 20
(CALC § 4b ; repère : trame du labo de même géométrie, M = 20, lue en 720p par A-d6, échelle 0,3335 :
états captés proprement 1,000, rangées propres 0,999 ; A-m6, 0,3583, à la main : 166 images sur 3
marqueurs, 16 non verrouillées ; MESURE, `labo/information_directe.csv`, `C0_calage.md` § 6.3) :

| Élément (code) | Taille écran | À 0,33 (E4) | À 0,158-0,167 (E5) | Verdict |
|---|---|---|---|---|
| Marqueurs, détection (`vq_phy` `detect.rs` l. 85 : 10 px au moins) | côté 6M = 120 px | 38-40 px | 19-20 px | tient à 0,33 (MESURE) ; au-dessus du seuil à 0,17 (HYPOTHÈSE) |
| Cellule de bandeau (`front.rs` `read_header_bits` l. 222) | M = 20 px | 6,3-6,7 px | 3,2-3,3 px | à 0,33 : bandeau lu sur 100 % des images (A-d6, à la main, 0,3335) et 75,1 % (A-m6, à la main, 0,3583) ; deux bandeaux sur 48 % (A-m6) ; front du labo seulement ; front FF1 : NOT RUN ; NOT RUN à 0,17 |
| Bande de règle (`layout.rs` l. 172-176) | ⌊8M/12⌋ = 13 px | 4,1-4,3 px | 2,1-2,2 px | lue à 0,33 par le front du labo (A-d6, A-m6 : 358 images verrouillées sur 374) ; front FF1 : NOT RUN ; **élément le plus fragile à 0,17** (HYPOTHÈSE) |
| Pas des rangées de règle (`ff1/front.rs` l. 1205) | ⌊0,5 / échelle⌋ px | 1 px | 3 px | sans effet sur la lecture |
| Recalage par pilotes (`front.rs` l. 1684) | tuile 96·c px | - | - | proportionnel à la cellule : tient |
| Échantillonnage (`front.rs` l. 1502) | 1 point par cellule | - | - | cellule ≥ 1,3 px capteur pour les types visés (§ 6 bis) |
| 640 × 360 à double distance (E6, 0,079-0,083) | marqueurs 9,5-10,0 px | - | - | **refusé par construction** à M = 20 (seuil de 10 px) |

Remède écrit d'avance : **M = 32** (déjà admis, 6 ≤ M ≤ 64, annoncé par le bandeau) porte à 0,158 la
bande de règle à 3,3 px, la cellule de bandeau à 5,1 px, les marqueurs à 30 px ; coût : zone de
données 2 560 × 1 360 au lieu de 2 800 × 1 600 (− 22,3 %) ; pour mémoire, D(E1) de P-C 903,9 au lieu
de 1 162,4 Kio/s (CALC § 2, § 6). M = 32 n'a jamais été filmé. C'est le SEUL remède écrit (l'ADR 0013
proposait d'abord M = 24 : remplacé). Règle : le registre garde M = 20 ; il passe à M = 32 seulement
si la chaîne logicielle échoue à 0,158 en SIMULATION (§ 5) à M = 20 et réussit à M = 32 ; sinon E5
et E5' restent dans l'échelle, déclarés HYPOTHÈSE. La simulation ne vaut jamais capture (D-k5).

Modes faibles disponibles (lu dans le code, sans adb) : l'application de capture du labo accepte toute
taille YUV annoncée (`research/lab/android/.../CaptureFormat.kt` l. 212-218) ; le relevé `probe.json` de la
séance 1 (`research/reports/data/lab_seance1_20261203/`) annonce 1280 × 720, 960 × 720, 720 × 480,
640 × 480, 640 × 360, 352 × 288, 320 × 240, 256 × 144, 176 × 144 à 60 i/s au plus ; capture à ces
tailles : NOT RUN ; champ de vue des tailles 4:3 : inconnu. L'outil de séance n'admet en
`--target-size` que 3840x2160, 2560x1440, 1920x1080, 1280x720, 4080x3060 et 4000x3000
(`research/lab/tools/lab-run.sh` l. 318-319) : 640x360 est ajouté par le lot outil (plan, R-1 (e)). L'application produit ne propose que
1280 × 720, 1920 × 1080, 3840 × 2160 (`CaptureModes.kt` l. 35) et `FastCameraPlan.kt` fixe
3840 × 2160 (l. 83) : G passe par l'application du labo, décodage hors ligne.

**4.5 Politique de saut, sans retour** (corrigée après relecture). Un type dont les 8 derniers
états observés n'ont décodé aucun bloc est sauté (ni démodulation, ni LDPC) pendant au plus
`min(8 · 2^j états du type ; 2 s)` (j = 0, 1, 2, 3), puis réessayé sur un état ; un succès remet j à 0.
Ne sont JAMAIS sautés : le type le plus robuste du programme (plus grande cellule, puis plus petit
rendement) et tout type qui a décodé au moins un bloc dans les 30 dernières secondes. Motif : sans
ces gardes, le type que le récepteur faible est seul à lire pouvait être sauté jusqu'à 1 024 états
(51 s) en P-C, ou 256 états (12,8 s) en P-A, pour un incident de main de l'ordre de 4 s (C0, R1,
`geometrie/incident.csv` : 123 images, 4,1 s ; CALC § 12). Compté par type (`etats_sautes`). Rien n'est renvoyé à l'émetteur.
Défaut : activée en temps réel, **coupée hors ligne** (`fast-decode --skip-policy on|off`, défaut
`off`) pour que le rapport par type d'une séance soit complet.

**4.6 `vorqalux fast-decode`** (`apps/cli/src/fastdecode.rs`) :
- `--types all|exclude-densest|robust|c8:3,c12:3` (défaut `all`) : les observations des autres
  types sont écartées avant démodulation et comptées `exclus`. **`exclude-densest`** = tous les types
  sauf le plus dense du programme (plus grand NET D5 plein temps ; égalité : plus petite cellule) :
  c'est le décodeur de la condition 5 du critère de G (ADR 0013, Rév. e), avec la liste écrite au
  registre (G-A : `c2:0` ; G-C : `c2:2,c4:3,c8:0`). `robust` = le seul type de plus grande cellule,
  puis de plus petit rendement, puis le premier déclaré : diagnostic seulement.
- **Rapport par type** : fichier nouveau `types.csv` (`type, cellule, code, etats_affiches,
  etats_observes, etats_decodes, etats_sautes, blocs_affiches, blocs_decodes, pertes_pct,
  iterations, symboles_livres, net_d5_kio_s, debit_livre_kio_s, etats_4_marqueurs,
  blocs_4_marqueurs, perdus_4_marqueurs` ; les trois dernières colonnes servent la règle C3 de
  l'ADR 0013 D-k2 ; la GMI par type vient du rejeu en coset `ff1-run`, colonne `type`), section « types » de `summary.txt`,
  clé `types` de `summary.json`. `etats_affiches` d'un type = états du type entre le premier et le
  dernier compteur lus (par `T`). NET D5 du type = S_t × 256 × cadence du type / 1,10 × 0,998 / 1 024
  (ADR 0013 D1), publiable selon la règle de perte de la révision de l'ADR 0013 (D-k2). En session à
  un type, les fichiers existants (`codes.csv`, `etats.csv`, `images.csv`, `summary.txt`) restent
  identiques octet pour octet ; en session mêlée, `etats.csv` gagne une colonne `type` en dernier.
- **`--resume`** : rouvre le magasin `<out>/store` d'une capture précédente au lieu de le refuser
  (l. 705-714 aujourd'hui) ; incompatible avec `--force` ; exige `--expect-sha256` ou `--tag` (un
  magasin repris doit être celui du même fichier) ; `vq-rx` reprend la session quand son manifeste est
  revu (`crates/rx/src/receiver.rs` l. 167, l. 605) : fragments RaptorQ persistés, aucune valeur
  souple gardée. Le résumé publie les symboles déjà présents et les fragments déjà complets ; le
  débit de G-R se compte sur le temps de capture cumulé (ADR 0013 D10). **Critère de G-R** : une
  seule émission continue, vérifiée par le journal de l'émetteur (aucun redémarrage), plus courte que
  le rebouclage des ESI (§ 3 : 166 min pour G-C) ; un émetteur relancé n'apporte des symboles neufs
  que grâce au tour initial tiré du compteur (§ 3), testé. Limites `vq-rx` :
  `ff1_limits(MAX_FAST_WINDOW)` (l. 719) ; un récepteur faible d'un fichier à plusieurs fenêtres
  garde jusqu'à C chunks ouverts, au-delà de `tracked_blocks = 2W` : coût de relecture de segment,
  sans perte (`crates/rx/src/limits.rs` l. 22-26) ; les fichiers de G tiennent en une fenêtre.
- `--skip-policy`, et `--experimental-codes` comme aujourd'hui.

**4.7 Temps réel et Android.** `ff1/realtime.rs` réutilise `Ff1Assembly` et `Ff1DecodeStage` (l. 85,
659, 1397) : il hérite des types ; à adapter dans A5 : `DecodeJob::NewDecoder` (l. 1420) par
session, charge LDPC variable d'un état à l'autre (files bornées inchangées), politique de saut
activée avec ses gardes (§ 4.5) ; test `fast-decode --realtime` sur capture synthétique mêlée (SIMULATION). `FastSession`
(`crates/ffi/src/session/fast/`) et l'ABI JNI ne changent pas dans A5 : une session mêlée y passe par
`Ff1Realtime` (test Rust sur PC) ; rapport par type dans l'instantané, affichage Android, essai sur
l'appareil : **reportés** au lot de G-2. Téléphone : NOT RUN.

### 5. Simulation et rejeu

- `vorqalux fast-logical` (`apps/cli/src/fastlogical.rs`, `FastLogicalArgs` l. 1130) : `--program` ;
  `--rx-types` (récepteur émulé qui ne décode que ces types, les autres blocs perdus) ; pertes par
  type ; arrivée en cours d'émission (`--start-state`, existant) ; interruption puis reprise sur le
  même magasin (deux segments, récepteur rouvert).
- `vorqalux fast-synth` (`apps/cli/src/fastsynth.rs`) : `--program` ; le MÊME signal filmé par
  plusieurs caméras synthétiques : émission hors écran (`vorqalux-tx send --offscreen … --store raw
  --txlog`), puis `fast-synth --emitted` avec `--sensor 3840x2160 --scale 0.95`, `--sensor 1280x720
  --scale 0.3167` et `--scale 0.1583` (l. 1463-1466), flou `--blur` 0 et 0,4 px ; puis
  `fast-decode` sur chaque jeu. Script `research/tools/ff1h_croise.sh` (modèle : `research/tools/ff1_croise.sh`).
- `ff1-labreplay ff1-run` (`crates/fast/labreplay/src/ff1run.rs`, hors workspace) : le code affiché
  n'est plus unique (`displayed_track`, l. 578, 896-897, 1243-1247) ; type affiché de chaque état lu
  dans le bandeau ou dans le journal (`--txlog`) ; coset aux seuls codes de la cellule affichée ;
  colonne `type` dans les CSV, au format commun de `ff1-complete` (lot A3).

### 6. Sécurité et robustesse

- **Bandeau au type inconnu** (cellule hors de l'ensemble, code réservé) : refusé comme aujourd'hui
  (`FormatError`, contrôlé avant toute allocation, `geometry.rs` l. 130-171) ; l'état reste sans type,
  ses rangées sont écartées.
- **Drapeau incohérent** : `v = 3`, bits 2-3 sans bit 1, bit 1 avec la mire, bits 4 à 7 : bandeau
  refusé (`ReservedFlags`). Session à un type qui change de cellule ou de code sans bit 1 : traitée
  comme aujourd'hui (nouvelle session, nouvelle époque), donc sûre.
- **Type contraire à la table** (bandeau valide d'une autre émission, ou forgé) : entrée contestée,
  états écartés, compte `conflits_type` ; jamais un décodage avec une géométrie fausse acceptée : un
  bloc lu avec le mauvais `n`, la mauvaise π ou la mauvaise graine ne passe pas le CRC32C
  (D4 ; test `crates/softfec/tests/block.rs`), et `vq-rx` refuse une charge de longueur fausse
  (`crates/rx/src/ff1.rs` l. 269-273).
- **Alternance forgée de sessions** : règles actuelles (un changement par image, demi-images
  étrangères écartées, test `straddling_frame_between_sessions_creates_no_phantom_state`) ; coût de
  calcul borné par les caches : au plus 6 géométries de la session courante (une par type), π et π⁻¹
  partagées par (L, H, M, cellule), et 1 géométrie « étrangère » (demi-images d'une autre session) ;
  une géométrie possède sa π (`geometry.rs` l. 255-256), d'où une seule borne, celle des π.
- **Bornes de mémoire** : 6 types, `p` ≤ 64, 6 étalonneurs et 6 égaliseurs au plus, 4 états ouverts
  (inchangé), compteurs par type en tableaux de 6 ; `MAX_DATA_CELLS` inchangé (l. 51). Permutations
  (CALC § 10) : 32 Mio par géométrie au plus grand format admis ; aujourd'hui 64 Mio (cache de 2,
  `ff1/front.rs` l. 991-992) ; un cache de 8 géométries ayant chacune sa π irait à 256 Mio sous des
  bandeaux hostiles ; borne retenue ≤ 64,5 Mio pour la session (pire cas : plus petite cellule admise
  au plafond) + 32 Mio pour la géométrie étrangère = **96,5 Mio**. Test hostile : bandeaux alternant
  des formats (L, H, M, cellule) concordants, mémoire des caches mesurée sous cette borne.
- **P0** : aucun fichier de `vq-phy`, `vq-sched` P0, `joint`, `vq-wire` touché ; tests P0 inchangés.

### 6 bis. Plage dynamique

Corrigé après relecture. La première rédaction de ce paragraphe portait une échelle (E6 en
640 × 360 à double distance), deux règles de prédiction (« prudente », « interpolée ») appliquées à
deux cadrages différents, des programmes P-A et P-C et des définitions de la plage et du coût au plus
fort qui divergeaient de l'ADR 0013. **Tout cela est REMPLACÉ** par le registre unique de l'ADR 0013
(révision après C0, Rév. d ; définitions D-k7 ; critère Rév. e), calculé par
`apres_c0_registre.py`. Les nombres de P-A à P-D restent dans `apres_c0_ff1h_programmes.out` § 6,
pour mémoire seulement (§ 11 du même fichier).

**Ce que cet ADR fixe pour le produit, au service du registre unique.**
- Formules : D(r) = Σ des NET D5 des types ADMIS à r (ADR 0013 D-k2, règle C3) ;
  `NET_t = S_t · 256 · f / (1 + ε) · 0,998 / 1 024` Kio/s (ε = 10 %, f = cadence d'états mesurée).
  P = D(E1) / D(r_min) avec les planchers de D-k7 (contiguïté, D(r) ≥ 10,67 Kio/s, η_r ≥ 0,25,
  F ≥ 2 chunks) ; S = 1 − D(E1) / NET*(E1), NET*(E1) lu sur la même prise E1 par le rejeu en coset de
  ses états de 2 px ; la paire témoin n'est qu'un contrôle. En séance, D se lit dans `types.csv`
  (NET D5 par type, admission par `ff1-run` et les colonnes « 4 marqueurs ») et non dans le débit de
  fichier : le fort de G-C finit le fichier en 0,67 s. Les architectures à couches (ADR 0013,
  familles (2) à (7)) se mesurent de la même façon (M11).
- Programmes du registre (grammaire du § 3) : **G-A** `c2:3x10,c2:0x6`, fichier de 12 Mio ;
  **G-C** `c2:3x4,c2:2x3,c4:3x4,c8:0x5`, fichier de 512 Kio. G-C exige A5-2 (cellule de 8 px). Ni P-A,
  ni P-B, ni P-C n'entrent au registre.
- Configuration de décodage écrite au registre pour toutes les prises : `fast-decode --neighbor-eq`
  pour le verdict (égaliseur EXPÉRIMENTAL, coupé par défaut dans le produit), décodage sans
  égaliseur publié. Sans égaliseur, le type dense c2:3 n'est pas admis en E1 à 0,95 par la règle
  unique (I = 0,800 < 0,833 ; prédiction produit au même cadrage) ; il l'est sur F-r3 de la séance B (GMI 0,8662 à 0,9735 éq. 4K, R / GMI
  0,770).
- Écran émetteur : la plage est publiée avec la taille de l'écran. Capacité par écran (CALC § 9) : à
  M = 20, c8 n'a aucun bloc sur 1920 × 1080 (D = 15 886 < 16 576) et c12 aucun sur 2560 × 1440
  (D = 15 238) ; sur 3840 × 2160, c12 a 2 blocs. `--program` est validé contre l'écran réel (§ 3).
- Correction de la phrase de la première rédaction « à la règle prudente et au cadrage D-k4, P-A perd
  même le type dense en E1 » : elle venait d'une base réduite à F-r6, la plus basse des six prises 4K
  (GMI du produit 0,7842 à 0,9114 et de l'égaliseur 0,9230 à 0,9812 sur C0 et la séance B). Avec la
  règle unique et l'égaliseur, c2:3 est admis en E1 de 0,93 à 0,97 ; la variante prudente ne l'admet
  pas sous 0,9713 éq. 4K (premier point 4K, F-r1), faute de point mesuré entre 0,99 et 1,94 px par
  cellule.

**Ce que la simulation doit montrer avant la séance** (SIMULATION, chaîne logicielle seulement ;
jamais une prédiction de marge physique, D-k5) : (a) chaque caméra synthétique de l'échelle
(`fast-synth`, échelles 0,95 / 0,633 / 0,475 / 0,317 / 0,158, flou 0 et 0,4 px ; 640 × 360 à 0,158)
décode exactement les types qu'elle voit et reconstruit les fichiers de G-A et de G-C, SHA-256
identique ; (b) `--types exclude-densest` reconstruit seul, dans la durée de prise du registre ; (c)
`types.csv` concorde avec le journal de l'émetteur (états par type = programme, à un état près en
bord de capture) ; (d) à 0,158 et M = 20 : images verrouillées, bandeaux lus et rangées propres
publiés (règle du § 4.4 pour M = 32) ; (e) complétion du récepteur limité au type le plus rare
≤ 1,15 × la durée idéale `C · (K + 2) / (débit de symboles du type)` à 0 % de pertes, sur 2, 32 et
64 chunks, une et deux fenêtres ; sinon le quota par type (variante : `Q_t` proportionnel à la part
de symboles du type) est implémenté à la place du quota commun. Volumes par capture : plan, R-2.

### 7. Plan d'implémentation

Le lot est découpé en **A5-1** (N types aux cellules déjà admises 2, 3 et 4 px, codes différents ;
livrable seul : signal G-A) et **A5-2** (cellules de 6, 8, 12 px, M = 32 éprouvé ; requis pour la
séance G à plage large, G-C, cellule de 8 px). Estimations en lignes, tests compris (HYPOTHÈSE).

| Ordre | Fichier | A5-1 | A5-2 |
|---|---|---|---|
| 1 | `crates/fast/src/ff1/program.rs` (nouveau) : `Ff1Program` (analyse de `--program`, validation, disposition § 1.2, `T`), vecteurs G-A, G-C, P-A, P-C | 300 | - |
| 2 | `ff1/mod.rs`, `ff1/banner.rs` : `FLAG_MIXED`, bits 2-3, `session_key`, refus | 120 | - |
| 3 | `ff1/geometry.rs` : π partagée (`Arc`), caches ; `MAX_CELL_PX` → 12 et ensemble {2, 3, 4, 6, 8, 12} | 100 | 40 |
| 4 | `crates/sched/src/fast.rs` : carrousel à N types, producteur, empreinte | 450 | - |
| 5 | `crates/fast/src/front.rs`, `assemble.rs` : type par observation, refus des états mêlés | 60 | - |
| 6 | `ff1/front.rs` : clé de session aux six appels (§ 4.1), table `T` et contestation, géométrie par observation (`analyze_tail`), registre par cellule, filtre `--types` | 600 | 60 |
| 6 bis | `crates/fast/src/ff1/render.rs` : `Ff1Renderer::new` accepte `FLAG_MIXED` et les bits 2-3 (l. 127), une géométrie par type (l. 102) | 120 | 20 |
| 7 | `ff1/receiver.rs`, `ff1/decode.rs` : décodeurs par type, étalonnage par cellule, saut, cache LDPC par type | 400 | - |
| 8 | `ff1/realtime.rs`, `apps/cli/src/fastrealtime.rs` | 120 | - |
| 9 | `crates/rx` : test d'ingestion mêlant deux `m` (aucun code changé) | 60 | - |
| 10 | `apps/desktop/src/fast_args.rs`, `fast_prod.rs`, `fast_log.rs`, `fast_offscreen.rs`, `selftest.rs` | 400 | 20 |
| 11 | `apps/cli/src/fastdecode.rs` : `--types`, `--skip-policy`, `--resume`, `types.csv` | 350 | - |
| 12 | `apps/cli/src/fastlogical.rs`, `fastsynth.rs` | 300 | 40 |
| 13 | `crates/fast/tests/ff1_mixed.rs` (nouveau), `ff1_hostile.rs`, tests de `vq-sched` | 600 | 200 |
| 14 | `crates/fast/labreplay/src/ff1run.rs` (hors workspace) | 200 | - |
| 15 | `research/tools/ff1h_croise.sh` (essai croisé émetteur → caméras synthétiques → récepteur) | 120 | 30 |
| 16 | Documentation : `FF1_L3_format.md` § 2-3, `ARCHITECTURE.md` § 3.4 et 3.7, précisions de cet ADR | 150 | 50 |
| 17 | Lot outil (hors produit, pour mémoire) : `lab-run.sh --target-size 640x360`, étape `ff1h:program=…`, plage AE (30, 30) | - | - |
| | **Total** | **≈ 4 450** (± 50 %) | **≈ 460** |

**Tests** (TEST et SIMULATION ; aucun n'est une mesure) :
- Unitaires et propriétés : analyse de `--program` (grammaire, refus) ; disposition (vecteurs P-A,
  P-C ; chaque type exactement `k_t` fois ; déterministe ; écarts ⌊p/k⌋ ou ⌈p/k⌉ pour un type placé
  sans collision) ; bandeau (aller-retour des drapeaux, refus de `v = 3`, bit 1 avec mire, bits 4 à 7)
  ; `session_key` ; carrousel : aucun ESI répété dans un tour pour N types et `m` différents,
  couverture de chaque type par chunk, quota, rebouclage, `save_state` ; session à un type identique
  bit pour bit à l'actuel (états produits, empreintes) ; table `T` : remplissage, contestation,
  septième type refusé ; étalonnage par cellule ; politique de saut (8, 16, 32, 64, remise à zéro).
- Hostiles (`ff1_hostile.rs`) : bandeau au type inconnu, drapeau incohérent, type contraire à la
  table, alternance forgée de deux sessions mêlées, état observé avec deux types, état fantôme absent.
- E2E SIMULATION (`fast-logical`, `vq-rx` réel) : SHA-256 identique pour 16 et 100 Mio, pertes de blocs
  0, 1 et 3 %, programmes G-A et G-C (registre), P-C (5 types) ; arrivée en cours d'émission ; interruption
  puis reprise sur deux captures avec le même magasin (`--resume`) ; décodeur limité au type robuste
  qui reconstruit seul (16 Mio, et 256 Kio en un chunk) ; critère (e) du § 6 bis.
- E2E caméra synthétique (`fast-synth --emitted` + `fast-decode`) : récepteurs synthétiques 1080p et
  720p qui ne décodent que leurs types (rapport par type) et reconstruisent le fichier ; 4K qui décode
  tous les types ; `--types exclude-densest` et `--types robust` ; programme à 4 types ou plus ; en
  test cargo à petit format (1280 × 800, M = 8 comme `apps/desktop/tests/ff1_croise.rs`) ; pleine
  résolution par le script.
- Ajoutés après relecture (`ff1_mixed.rs`, `fast-logical`) : (1) image normale à cheval sur deux types
  (moitié haute c2, moitié basse c12) : deux observations de grilles différentes, toutes deux
  décodées (`assemble.rs` l. 106-108 refuse aujourd'hui la combinaison) ; (2) session mêlée de
  10 000 états en simulation : 0 nouvelle époque, 0 réamorçage, 0 rangée étrangère ; (3) politique de
  saut : un récepteur limité au type robuste soumis à 8 échecs consécutifs ne perd aucun état
  robuste après l'incident, et aucun saut ne dépasse 2 s ; (4) émetteur relancé (nouveau compteur
  initial) : symboles neufs pour un magasin repris ; rebouclage des ESI ; (5) battement caméra /
  états : capture synthétique à 15 i/s d'un programme dont le type robuste a un espacement de 4
  états (P-A : résidus 0, 4, 8, 12 ; à 20 états/s le battement vaut 4 états), puis à 30 et 60 i/s ;
  (6) `T` remise à zéro à une nouvelle époque : changement de programme à `p` égal, même étiquette ;
  (7) enchaînement de deux sessions à un type (code 0 puis code 3) : images verrouillées et rangées
  propres identiques avant et après A5 ; (8) `--program` avec `--single-pass` refusé (code 2) ; (9)
  récepteur limité au type le plus rare sur 32 et 64 chunks, une et deux fenêtres (critère (e)).

**Critères d'acceptation du lot** : `cargo test --workspace --offline` sans échec ni régression
(référence actuelle : 750 réussis, 0 échec, 17 ignorés ; les 17 ignorés inchangés) ; `cargo fmt
--check` et `cargo clippy --workspace --all-targets -- -D warnings` propres ; tests de
`crates/fast/labreplay` verts ; vecteurs figés FF1 inchangés ; **identité hors ligne sur F-r3** :
`codes.csv`, `etats.csv`, `images.csv` identiques (hors durées) au binaire d'avant A5, méthode du lot
L8c (`research/reports/FF1_L8c_egaliseur.md` l. 578), et empreintes du rejeu `FastSession` de l'extrait
F-r3 inchangées (`research/reports/FF1_L8_android.md` l. 836) ; tests P0 et `joint` inchangés ;
essai croisé G-A (A5-1) et G-C (A5-2) PASS en SIMULATION ; confidentialité du dépôt contrôlée. Le
lot ne touche ni `research/tools/ff1_bench_phone.sh` ni `crates/fast/devbench/tests/` (autre lot).

### 8. Hors du lot

Accumulation entre états (Chase, redondance incrémentale, cumul souple ; ADR 0013 annexe A) ; codes
1/4 et 1/6 (lot A3, seulement s'ils entrent au registre) ; couches superposées dans un même état
(familles (2) à (7), lot A5b) ; codes LDPC courts (m = 1 ou 2) pour les grandes cellules ; cellule de
16 px (table du quartet de l'octet [7] ; sans intérêt avant M ≥ 32 et un écran ≥ 3840 × 2160) ; ε adaptatif ; `--resume-state` de l'émetteur (le tour initial tiré du compteur, § 3, est DANS le lot) ; rapport par type dans
`FastSession`, affichage Android, temps réel sur l'appareil (lot G-2) ; chrominance.

### 9. Corrections après relecture (2026-12-05)

Chaque constat a été vérifié dans le code ou les pièces avant d'être suivi. Les constats communs avec
l'ADR 0013 portent le numéro de sa table (révision après C0, Rév. i).

| Constat | Gravité | Suite donnée (lieu) |
|---|---|---|
| 20 (et 1). Registre de l'ADR 0013 non émissible par ce format (p = 8, 4, 10, rangs explicites) ; échelles, remède M, fichiers et types robustes divergents | bloquant | Vérifié (§ 1.2, § 2, § 3) et suivi : registre unique en p = 16 dans la grammaire `--program` (option 1), échelle unique, M = 32 seul remède ; tableau P-A / P-C remplacé (en-tête, § 1.2, § 4.4, § 6 bis) |
| 2. Plage dynamique sans plancher (P-C à 820 pour 1,4 Kio/s) | bloquant | Suivi : définitions et planchers uniques de l'ADR 0013 D-k7, repris au § 6 bis |
| 3 et 22. `--types robust` (un seul type) contre « types robustes » de KG point 5 | important | Vérifié et suivi : `--types exclude-densest` pour la condition 5, liste au registre ; `robust` réservé au diagnostic (§ 4.6) |
| 21. La politique de saut peut sauter le type robuste (jusqu'à 51 s en P-C) | important | Vérifié et suivi : le type le plus robuste et tout type ayant décodé un bloc depuis 30 s ne sont jamais sautés ; saut borné à 2 s ; test (3) (§ 4.5, § 7) |
| 23. Émetteur relancé : mêmes ESI ; rebouclage | important | Vérifié (`sched/fast.rs` l. 251-271, 372 ; aucune reprise d'état dans `apps/desktop`) et suivi : tour initial tiré du compteur initial en session mêlée ; critère de G-R (une émission continue plus courte que le rebouclage : 166 min pour G-C) ; test (4) (§ 3, § 4.6, § 7) |
| 24. Table du § 4.4 : « tient à 0,33 » sur A-d6 seul | important | Vérifié (`synchro.csv` : A-m6 75,13 %, deux bandeaux 180 / 374) et suivi : table corrigée, front FF1 NOT RUN ; GC-E4 en tête de séance, porte d'interprétation (§ 4.2, § 4.4) |
| 6. Séance B ignorée ; phrase sur la perte du type dense en E1 | important | Suivi : phrase corrigée, plage de GMI 4K publiée (§ 6 bis) |
| 11. Coût au plus fort défini par la paire témoin | important | Suivi : NET*(E1) par rejeu en coset de la même prise ; témoin de contrôle (§ 6 bis) |
| 25. Bornes de mémoire contradictoires (π partagée contre LRU de 8 géométries) | mineur | Vérifié (`geometry.rs` l. 255-256) et suivi : 6 géométries de session + 1 étrangère, π partagée ; borne 96,5 Mio ; test hostile (§ 4.3, § 6 ; CALC § 10) |
| 26. Grandes cellules dépendantes de l'écran | mineur | Vérifié (CALC § 9) et suivi : capacité par écran publiée ; `--program` validé contre l'écran réel ; plage publiée avec l'écran (§ 3, § 6 bis) |
| 27. « À chaque passage » faux pour les types rares | mineur | Vérifié et suivi : « au fil des passages » ; tests sur 32 et 64 chunks (§ 1.3, § 7) |
| 28. Six appels de `same_session` non listés | mineur | Vérifié (l. 986, 998, 1061, 1140, 1157, 1218) et suivi : listés ; test (2) (§ 4.1, § 7) |
| 29. Table T non remise à zéro à une nouvelle époque | mineur | Suivi : remise à zéro ; test (6) (§ 4.2, § 7) |
| 30. Gains des règles : changement de comportement des sessions à un type | mineur | Vérifié (l. 998-1000) et suivi : changement restreint aux sessions mêlées ; test (7) (§ 4.1, § 7) |
| 31. `--program` avec `--single-pass` | mineur | Vérifié (`fast_args.rs`, `sched/fast.rs` l. 395-402) et suivi : refusé, code 2 ; test (8) (§ 3, § 7) |
| 32. « Aucune session adoptée, rien décodé » inexact | mineur | Suivi : phrase reformulée (§ 2) |
| 33. Plan incomplet (`render.rs`, outils, `ff1/front.rs` sous-estimé) | mineur | Vérifié (`render.rs` l. 102, 127 ; `lab-run.sh` l. 318-319) et suivi : ligne `render.rs`, ligne du lot outil, `ff1/front.rs` à 600 lignes, total ≈ 4 450 ± 50 % (§ 7) |
| 34. Tests manquants ; battement caméra / états à 15 i/s | mineur | Suivi : tests (1) à (9) ; plage AE (30, 30) et refus d'une cadence de capture inférieure à la cadence d'états dans le protocole de G (§ 7 ; plan, R-1 (f)) |
| 35. Deux variables changées à la fois (règle et cadrage) ; configuration de décodage non fixée | mineur | Suivi : une règle unique publiée aux deux cadrages, variante prudente à côté (`apres_c0_registre.out` § 3) ; `--neighbor-eq` écrit au registre (§ 6 bis) |
| 36. « 16 px impossible sans refonte » excessif | mineur | Vérifié (`banner.rs` l. 79, 111-112) et suivi : phrase réécrite (§ 1.1, § 8) |
| 17. `types.csv` ne permet pas l'admission D-k2 | mineur | Suivi : colonnes `etats_4_marqueurs`, `blocs_4_marqueurs`, `perdus_4_marqueurs` ; GMI par `ff1-run` (§ 4.6) |

### 10. Points qu'un implémenteur doit trancher

Aucun. Deux choix restent conditionnés, avec leur règle écrite d'avance : M = 32 (§ 4.4 : seulement
si la chaîne échoue à 0,158 en SIMULATION à M = 20 et réussit à M = 32) ; quota par type à la place du
quota commun (§ 6 bis, critère (e)). Les valeurs fixées par cette révision : `MAX_TYPES = 6` ;
p ∈ {16, 32, 64} ; cellules {2, 3, 4, 6, 8, 12} ; disposition du § 1.2 ; clé de session du § 2 ;
tour initial `compteur initial mod tours_before_wrap` en session mêlée ; politique de saut du § 4.5
(8 échecs, `min(8 · 2^j états ; 2 s)`, gardes de 30 s et du type le plus robuste) ; caches du § 6
(6 + 1 géométries) ; `--types exclude-densest` (plus grand NET D5 plein temps ; égalité : plus petite
cellule) ; colonnes de `types.csv` du § 4.6.

## Précisions du lot A5 (2026-12-05)

Réalisation de la révision FF1-H (lots A5-1 et A5-2, tableau du § 7, lignes 1 à 16) ; la
révision n'est pas réécrite. Preuves : `research/reports/FF1_A5_types_meles.md`, pièces
`research/reports/data/ff1_A5/`. **Rien n'est une mesure** ; rien n'a tourné sur le téléphone.

**Livré.** Programme (`ff1/program.rs`, disposition du § 1.2 contrôlée contre la fonction
Python versée sur 20 000 programmes), bandeau (`FLAG_MIXED`, période, `session_key`), cellules
{2, 3, 4, 6, 8, 12}, π partagée et caches de géométries, carrousel à N types et producteur,
rendu par type, front (clé de session aux six appels, table `T`, géométrie par observation,
registre par cellule, filtre de types), décodeurs par cellule et cache LDPC par type, politique
de saut, temps réel, `vorqalux-tx send --program`, `fast-decode --types --skip-policy --resume`
et `types.csv`, `fast-logical` et `fast-synth --program`, `ff1-labreplay ff1-run` sur une capture
mêlée, essai croisé `research/tools/ff1h_croise.sh`, documentation (`FF1_L3_format.md` § 2.9 et § 3,
`ARCHITECTURE.md` § 3.4 et 3.7). Une session à un type est identique au binaire d'avant A5
(vecteurs figés, empreintes du carrousel sur 464 cas, flux de l'application, CSV de
`fast-decode` et de `fast-logical` hors durées, images verrouillées et rangées propres d'un
enchaînement de deux sessions) ; critères d'identité du § 7 sur la capture RÉELLE F-r3 (REJEU) :
`codes.csv` identique octet pour octet, `etats.csv` 621 / 621 lignes et `images.csv` 932 / 932
identiques hors durées, avec et sans `--neighbor-eq` ; rejeu `vq_ffi_fast_replay` de l'extrait
(strict) : empreintes de décodage et de blocs IDENTIQUES (17 états, 1 003 / 1 003 blocs). Ces
contrôles ont été refaits après les corrections de la relecture (rapport, § 6).

| Point de la révision | Précision ou écart | Preuve |
|---|---|---|
| § 3 : `FastParams` porte les types | Le programme passe par `FastCarousel::new_mixed` et `FastProgram { types, slots }` ; `FastParams` reste `Copy` et inchangé à un type | TEST (`sched/fast.rs`) |
| § 3 : journal | La clé `type` de la ligne `state` est déjà prise : le rang s'appelle `type_index` (avec `cell`, `code`, session mêlée seulement) ; l'objet `program` est dans `start.emission.program` (avec `text`, `flags`, `most_robust`) | TEST (`apps/desktop/tests/cli.rs`) |
| § 3 : grammaire | Blancs ASCII tolérés autour d'une entrée ; nombres de 9 chiffres et texte de 256 octets au plus ; un programme à un type doit aussi avoir `p` ∈ {16, 32, 64} | TEST (`program.rs`) |
| § 4.2 : contestation | Chaque bandeau compte comme une lecture (les deux bandeaux concordants d'une image suffisent) ; un septième type DISTINCT LU depuis la dernière remise à zéro (session, époque) est refusé et compté sans contester l'entrée, même si un type lu plus tôt a disparu de la table (corrigé après relecture : la première réalisation ne comptait que les types présents, et deux bandeaux forgés par image faisant tourner les types d'un même résidu n'étaient jamais refusés) ; T remise à zéro à chaque session et époque par la règle d'époque commune au front et à l'assemblage | TEST (`types.rs`, `ff1_mixed.rs`, `ff1_hostile.rs` dont `forged_type_rotation_in_one_residue_keeps_one_pi_per_cell`) |
| § 4.5 : saut | Décision par état ; temps = horodatage capteur, sinon compteur et cadence ; après la fenêtre, un réessai attend son résultat ; en temps réel, la décision dépend de l'ordre de retour des fils LDPC (temps réel ≠ hors ligne en session mêlée dès qu'un type échoue) | TEST |
| § 4.6 : `types.csv` | Définitions fixées : `etats_decodes` = états passés au décodeur ; `etats_4_marqueurs` = états décodés dont TOUTES les observations viennent d'images à 4 marqueurs, critère par image de l'ADR 0013 D-k2 (`apres_c0_regle.py`), sans condition sur les cellules observées (corrigé après relecture : la première définition exigeait aussi toutes les cellules observées, ce qu'aucun état d'une capture réelle ne remplit, 0 sur 621 sur F-r3 : les trois colonnes valaient 0 et chaque type était « non jugeable ») ; ligne « inconnu » (résidus jamais lus) en session mêlée ; ε fixe de 10 % ; `exclude-densest` = plus grand S_t sur l'écran (égalité : plus petite cellule) ; `--resume` publie les octets du magasin (vq-rx ne compte pas les symboles) ; `reprise.json` porte l'identité du fichier (`sha256:` ou `tag:`) et le temps de capture cumulé ne somme que les captures du MÊME fichier, et seulement si sa session est reprise (corrigé après relecture : les captures de tous les fichiers décodés dans le même `--out` étaient sommées) | TEST (`fasttypes.rs`, `ff1h_e2e.rs`) |
| § 5 : `ff1-run` | Rejeu PAR CELLULE : un état n'est rejoué qu'aux codes de sa cellule ; en session mêlée, l'étalonnage figé est commun aux codes de la cellule (nourri par les pilotes et le bourrage du code affiché de chaque état), comme le produit ; colonne `type` en dernier (session mêlée seulement), `types_rejeu.csv` (GMI par type), `suite_blocs.csv` au format commun de `ff1-complete` (`pose,etat,couche,blocs_emis,blocs_decodes`, `--pose`) ; voisins c ± 1 de l'oracle d'identité limités à la même grille | TEST (`labreplay/tests/ff1_run.rs`) ; SIMULATION pleine résolution : 0 désaccord produit / rejeu sur 340 états (G-C), 260 (G-A) |
| § 6 : borne des π | Le CALC § 10 (« ≤ 64,5 Mio ») est une approximation dépassée de peu (64,51 Mio, balayage exact) : bornes écrites et testées 65 Mio pour la session + 32 Mio étrangère = 97 Mio (au lieu de 96,5) ; pic relevé sous alternance hostile 94,5 Mio. Corrigé après relecture : l'invariant « une π par cellule » n'était tenu que DANS le cache ; une géométrie évincée mais encore tenue (géométrie adoptée, étrangère, décodeur de cellule) faisait reconstruire une seconde π de même `D` (sonde de la relecture : 128,5 Mio tenus au pire écran, 193 Mio avec les décodeurs, pour 96,5 mesurés). Désormais le cache se souvient (références faibles) des π qu'il a construites et les reprend ; la géométrie adoptée et l'étrangère passent par lui ; un décodeur de cellule dont la π diffère est remplacé ; `geometry_cache_bytes` compte aussi la géométrie adoptée et `live_permutation_bytes` mesure toutes les π vivantes issues du front, où qu'elles soient tenues (une par `D`) | TEST (`geometry.rs`, `front.rs`, `ff1_hostile.rs`) |
| § 6 : « une seule borne, celle des π » | Inexact : chaque décodeur de l'étage garde aussi `8·D` octets de positions de cellules (autant que sa π) ; un décodeur par cellule et par époque, d'où une seconde borne écrite et testée, `SESSION_POSITIONS_BYTES_BOUND` = 65 Mio (même balayage que les π), qui s'ajoute : front et étage ≤ 97 + 65 = 162 Mio au pire écran admis. Les travaux en vol du temps réel (files bornées) peuvent encore tenir les π de la session précédente pendant un changement de session : non compté dans ces bornes | TEST (`receiver.rs`, `ff1_hostile.rs`) |
| § 4.3 : géométrie de l'état | Hors ligne, un état clos dont la géométrie du type n'était plus connue était abandonné sans compte. Corrigé après relecture : l'assemblage cumule les géométries des types de l'époque (6 au plus, et 6 types au plus par époque, ci-dessus) et compte un tel état (`states_without_geometry`, résumé de `fast-decode`) au lieu de le perdre en silence | TEST (`ff1_hostile.rs`) |
| § 6 bis (e) | Tenu (≤ 1,15) sur 2 chunks en une fenêtre et sur 32 et 64 chunks en une et deux fenêtres (pire 1,133). **Non tenu** dans le cas dégénéré de deux fenêtres d'un chunk (W = 1) : 1,07 à 1,48 (G-A, 20 compteurs initiaux), 1,04 à 1,20 (G-C), et, **étendue publiée après relecture, dès TROIS fenêtres** pour G-A : le récepteur limité à c2:0 (`s_t·(1 + ε)` = 0,2497, juste sous 1/4) demande 5 visites de chaque fenêtre au lieu de 4, soit 1,17 (3 fenêtres) à 1,234 (13 fenêtres, 100 Mio), vers 5 × 0,2497 ≈ 1,25, contre 1,10 pour le récepteur de tous les types ; G-C reste sous 1,15 (c2:2 ≤ 1,10, c8:0 ≤ 1,04 jusqu'à 13 fenêtres). Tout fichier de plus de 64 chunks (16 Mio) passe en plusieurs fenêtres. La variante « Q_t proportionnel » ne change pas le nombre de visites : non implémentée ; la règle écrite d'avance (« sinon le quota par type ») est donc formellement déclenchée. **À décider par le lot** : un quota par type (passage qui garantit `⌈(K + 2)(1 + ε)·s_t⌉` symboles du type t par chunk), ou le refus ou l'avertissement de `--program` pour un fichier à plusieurs fenêtres quand `s_t·(1 + ε)` tombe juste sous `1/n`. Les fichiers de G (12 Mio et 512 Kio) tiennent en une fenêtre | SIMULATION (`fast-logical`) ; TEST (`sched/fast.rs`, `criterion_e_beyond_two_windows_is_published`, rapports publiés et dérive bornée) |
| § 6 bis (a) à (d) | Essai croisé pleine résolution (3200 × 2000, M = 20, tenue 6, vrai émetteur hors écran, caméras synthétiques, flou 0 et 0,4) : G-C reconstruit par E1, E2, E3, E4 et E5' (0,158 : c8:0 seul, fichier en 41,0 et 44,2 s) ; G-A par E1 et E3 (sans égaliseur, c2:0 seul en 38,2 s), E4 point négatif comme prédit ; (b) `exclude-densest` sur E3 en 2,2 s (G-C) et 38,9 s (G-A) ; (c) `types.csv` = journal à un état près sur toutes les prises ; (d) à 0,158 : 1 741 / 1 741 images verrouillées et avec bandeau, rangées propres 0,61 à 0,63 (**chiffres périmés** : voir « Essai croisé republié » en fin de section, 2026-12-06) | SIMULATION (`data/ff1_A5/`) |
| § 6 bis : plage | G-C : P = 759,4 / 11,3 = **67,0** (NET D5, types lus, avec et sans égaliseur), S = 52,5 % au code affiché (ÉCART consigné après relecture : S est calculé comme 1 − D(E1) / NET plein temps du type c2:3 du programme, et non sur NET*(E1) du rejeu en coset `ff1-run` des états de 2 px de la prise, que `--codes affiche` ne fournit pas ; la définition du § 6 bis reste celle de la séance G) ; G-A : P = 4,4 sans égaliseur, 1,0 avec. La caméra synthétique est trop clémente avec l'égaliseur (cellules de 2 px lues sans perte à 0,475) : la SIMULATION valide la chaîne, pas la frontière des types, et ne vaut jamais prédiction de marge (D-k5) (**incomplet** : plage en types admis au flou 0,4 = 7,2 ; voir « Essai croisé republié » en fin de section, 2026-12-06) | SIMULATION |
| § 4.4 : M = 32 | La chaîne réussit à 0,158 à M = 20 en SIMULATION : la règle n'est pas déclenchée, le registre garde M = 20 ; M = 32 non essayé (NOT RUN) | SIMULATION |
| § 7, ligne 10 : `selftest.rs` | Non modifié : l'auto-test ne couvre que P0 ; une émission mêlée est contrôlée par `--offscreen --verify` | TEST |
| § 7, ligne 8 : `fastrealtime.rs` | Non modifié : la bibliothèque porte tout ; `--types`, `--skip-policy` et `--resume` sont refusés avec `--realtime` (décodage hors ligne seulement) | TEST |
| § 2 : compatibilité | Phrase « bandeaux refusés comptés » vérifiée par la relecture : elle ne vaut que pour un récepteur antérieur DÉJÀ verrouillé sur une session à un type. Sans session adoptée, un récepteur antérieur ne verrouille rien (l'amorçage échoue sur `ReservedFlags`, ou sur `CellPx` pour une cellule de 6 px et plus), ne compte aucun bandeau refusé, ne panique pas et rend NOTHING_RECEIVED « pas de trame FF1 reconnue » (diagnostic trompeur, mais l'ancien binaire ne peut plus changer) | REJEU (binaire d'avant A5 sur une capture mêlée de `fast-synth`, SIMULATION) |
| `fast-logical --hostile` en session mêlée | Le tour de départ tiré du compteur peut placer les ESI émis dans la plage des « ESI hauts jamais émis » des blocs hostiles (compteur 13 900 de G-A : premier ESI 0xF0BAF4) ; corrigé après relecture : les ESI forgés partent du premier ESI émis (décalage nul à un type, blocs hostiles inchangés) | TEST (`fastlogical.rs`) |
| Grandes cellules, petit format | À M = 8 et 0,3 à 0,4 px capteur par px écran, des rangées sont écartées (bande de règle de 1,6 à 2 px) et c12:3 perd des états à demi observés ; en pleine résolution, c8 et c12 sans perte jusqu'à 0,317 | TEST, SIMULATION |

**NOT RUN** : toute mesure physique (séance G et ses prises), le temps réel sur l'appareil,
Android (`FastSession`, rapport par type dans l'instantané, affichage : lot G-2), le chemin
fenêtre de `vorqalux-tx --program` (compilé, non lancé), l'identité arm64, M = 32. Le registre
de G n'est pas modifié par ce lot.

**Critère (e) au-delà d'une fenêtre : tranché (lot G0, 2026-12-06 ; reste n° 2 du lot A5).**
Mécanisme (CALCUL, `crates/sched/src/fast.rs`) : le carrousel visite les fenêtres l'une après
l'autre, et une visite se termine quand chaque chunk de la fenêtre a reçu `Q = ⌈(K + 2)(1 + ε)⌉`
symboles, tous types confondus ; la fenêtre n'est revue qu'un tour plus tard. Un type qui porte la
part `s_t` des symboles de données (son propre tourniquet) n'apporte à chaque chunk, par visite,
qu'environ `s_t·Q` symboles, soit `x_t = s_t·Q/(K + 2)` de son besoin (moins un bloc au chunk le
moins servi). Un récepteur limité à ce type a donc besoin de `⌈1/x_t⌉` visites de chaque fenêtre,
séparées d'un tour, et son rapport tend vers `⌈1/x_t⌉·x_t` quand le nombre de fenêtres croît (1 en
une fenêtre ; jusqu'à 2 quand `x_t` tombe juste sous 1). **Constat nouveau** : le pire n'est pas le
type rare mais le type DENSE (G-A, c2:3, `x` = 0,85, deux visites : 1,35 à 2 fenêtres, 1,47 à 3,
1,57 à 5, 1,65 à 13 ; P-C, c2:3 : 1,46 à 1,83) ; c2:0 de G-A (`x` = 0,250, 0,247 au pire chunk) :
1,13 à 1,23 ; G-C : ≤ 1,15 jusqu'à 13 fenêtres (c2:3 1,150 à 13 fenêtres ; au-delà, 1,157 à 40
fenêtres, CALCUL de la relecture, averti) ; le récepteur de tous les types : 1,06 à
1,10. Programmes tirés (200, graines 0 à 199, fenêtres de 16 chunks) : en une fenêtre, 200 / 200
sous 1,15 (pire 1,045) ; en 2, 3, 5 et 13 fenêtres, 55, 38, 28 et 26 / 200 seulement (pire type seul
1,50 à 1,93 ; tous les types ≤ 1,10). Le récepteur `vq-rx` réel le confirme (G-A en 3 fenêtres,
`ff1h_e2e.rs`).

Variantes mesurées AVANT de choisir (modèle de comptage identique au carrousel état par état, test
`model_matches_the_carousel` ; tableau complet : `research/reports/data/ff1_A5/critere_e_variantes.md`,
produit par `crates/sched/tests/criterion_e.rs`, `criterion_e_variants_table` ; extrait : rapport du
lot A5, § 5 point 5) :
- *PassageRobuste* (visite allongée de 2 % au plus pour que le type le plus robuste finisse en un
  nombre entier de visites) : corrige c2:0 de G-A (1,01) mais pas c2:3 (1,37 à 1,67) ; tirages en 2,
  3, 5, 13 fenêtres : 57, 38, 29, 26 / 200 sous 1,15 ;
- *PassageOptimal* (`Q' ∈ [Q ; 1,02·Q]` minimisant le pire rapport prédit) : G-A inchangé (aucun
  `Q'` n'y aide), G-C dégradé (c2:3 1,164 à 13 fenêtres) ; tirages : 60, 44, 32, 30 ;
- *QuotaProportionnel* (quota par type `⌈(K + 2)(1 + ε)·s_t⌉`, variante de la révision) : corrige
  c2:0, pas c2:3 (1,36 à 1,66) ; tour allongé de 10 % (G-C) à × 3,6 (P-C : un type d'un bloc par
  état doit toucher chaque chunk) ; tirages : 26, 15, 12, 10 ;
- *QuotaEntier* (quota par type en visites entières) : types de G-A ≤ 1,17, mais le récepteur de
  tous les types 1,16 à 1,28 et P-C au tour × 7,2 ; tirages : 12, 4, 0, 0 ;
- *FenetresParType* (chaque type parcourt les fenêtres à son rythme) : chaque type seul ≤ 1,10, mais
  le récepteur de tous les types 1,23 à 2,08 (les types avancent à des vitesses différentes ; arrivé
  quand ils servent la même fenêtre, il attend le plus rapide) et N fenêtres ouvertes à la fois à
  l'émetteur ; tirages : 20, 18, 13, 12 ;
- *VisitesCourtes* (huit visites de `⌈Q/8⌉` par fenêtre et par tour) : G-A et G-C sous 1,15 de 2 à
  13 fenêtres, mais P-C au-delà (c8:3, c12:3, c4:3 jusqu'à 1,25), tirages 189, 177, 183, 173 / 200
  (des récepteurs ne finissent pas en trois durées idéales), récepteur de tous les types dégradé
  jusqu'à + 2,9 % (+ 2,2 % pour G-A à 13 fenêtres) ; surtout, ce récepteur ouvre alors tous les
  chunks du fichier (832 au lieu de 128 à 13 fenêtres ; `ff1_limits` suit 2 W blocs) et l'émetteur
  reconstruit chaque encodeur RaptorQ huit fois par tour (cache de 2 W encodeurs).

Aucune ne tient : tant que toutes les fenêtres sont visitées en commun (borne de mémoire de
l'émetteur, cache de 2 W encodeurs, et du récepteur de tous les types, 2 W chunks ouverts), le
récepteur de tous les types impose une visite de `Q` à `1,02·Q`, donc `x = s_t·[1,100 ; 1,122]` pour
chaque type ; avec `s_t` = 0,773 (c2:3 de G-A), `x` ∈ [0,850 ; 0,867] : deux visites, rapport vers
1,70 ; aucune règle de fin de passage n'y échappe. **Décision** : le carrousel est gardé tel quel
(une session à un type, et une session mêlée, émettent les mêmes états qu'au lot A5) ; l'émetteur
AVERTIT. `FastCarousel::criterion_e_prediction` simule le modèle de comptage de la session à émettre
(compteur initial réel, récepteur limité à chaque type et récepteur de tous les types, arrivées 0,
0,37 et 1,71 tour, pire des trois, donc un MINORANT du pire cas sur toutes les arrivées : relecture
du lot G0, CALCUL sur 24 arrivées réparties sur deux tours, jusqu'à 1,365 contre 1,119 prédits pour
G-C sur 4 chunks à `--window 2`, écart < 0,042 au-delà de 192 chunks ; budget de 20 000 000 états,
rapports minorants au-delà) ;
`vorqalux-tx send --program` affiche avant l'émission une ligne `! critère (e) : fichier en G
fenêtre(s) ; un récepteur limité à <type> finirait en <r> fois sa durée idéale (seuil 1,15) …` par
récepteur au-delà de 1,15, et écrit la prédiction dans `emission.criterion_e` (bilan JSON, ligne
`start` du journal ; absente à un type). ÉCART à la demande du lot (avertir « à 3 fenêtres ou plus
») : l'avertissement est donné dès DEUX fenêtres (deux fenêtres : `--window` explicite seulement ; W
= 1 : 1,40 à 1,61), jamais en une fenêtre, où l'écart à l'idéal ne vient que de la granularité des
états d'un très petit fichier (G-C, 512 Kio : récepteur de tous les types, 12,3 états idéaux, 1,06
ou 1,22 selon le compteur initial ; P-C sur 2 chunks : 1,25). **W = 1** (deux fenêtres d'un chunk, `--window 1` seulement) : non corrigé, couvert
par l'avertissement. **Fenêtres réelles** : `vorqalux-tx` prend W = 128 jusqu'à 128 chunks (32 Mio),
W = 64 au-delà : un fichier tient en UNE fenêtre jusqu'à 32 Mio et passe à trois fenêtres ou plus
au-delà (la phrase « plus de 64 chunks (16 Mio) » de la ligne § 6 bis (e) vaut pour `fast-logical`,
W = 64 par défaut). **Séance G** : G-A (12 Mio, 48 chunks) et G-C (512 Kio, 2 chunks) tiennent en
une fenêtre ; prédiction : G-A 12 Mio : c2:3 1,011, c2:0 1,011, tous les types 1,019 ; G-C 512 Kio :
chaque type 0,95 à 1,05, tous les types 1,061 ou 1,224 selon le compteur initial tiré par l'émetteur
(granularité : 12,3 états idéaux, fichier fini en 13 ou 15 états ; TEST de la relecture, compteurs 0,
7, 123 456 789 et 3 000 000 001 ; la valeur « 1,142, 7 états idéaux » d'abord écrite était fausse) ;
aucun avertissement (une fenêtre) : en une fenêtre, `emission.criterion_e` ne juge rien ; ni le carrousel, ni les
états, ni les durées de rafale du registre ne changent. Preuves : TEST (`criterion_e.rs` : modèle =
carrousel, prédiction = modèle au milliardième ; `fast.rs` ;
`ff1h_e2e.rs::criterion_e_beyond_one_window_is_predicted_for_the_warning` ; `fast_prod.rs`), CALCUL
(tableau) ; aucune mesure.

**Essai croisé republié : chiffres qui remplacent ceux des lignes « § 6 bis (a) à (d) » et « § 6 bis :
plage » ci-dessus (lot G0, 2026-12-06 ; note ajoutée par le lot G0-bis).** Les lignes du tableau citent
le binaire d'AVANT la correction des colonnes « 4 marqueurs » ; les pièces versées
(`research/reports/data/ff1_A5/`, `LISEZMOI.md` ; rapport A5 § 4) sont celles du binaire final. SIMULATION,
caméra synthétique trop clémente avec l'égaliseur ; aucune mesure. G-C : E5' (0,158, c8:0 seul) finit
le fichier en 41,2 s (flou 0, 12,4 Kio/s) et 44,1 s (flou 0,4, 11,6 Kio/s), et non 41,0 et 44,2 s ; E1
en 0,7 s (731,6 Kio/s) ; E4 en 4,7 s (109,7 Kio/s) ; `exclude-densest` sur E3 en 2,1 s (et non 2,2) ;
à 0,158, 1 741 / 1 741 images verrouillées et avec bandeau, rangées propres 0,617 (flou 0) et 0,660
(flou 0,4). G-A : E3 sans égaliseur, c2:0 seul, fichier en 38,1 s (et non 38,2) ; condition 5 en
39,1 s (et non 38,9). **Plage de G-C** (NET D5) : P = 759,4 / 11,3 = 67,0 en types lus aux deux flous,
avec et sans égaliseur ; en types admis (D-k2 SANS la clause (a)), 67,0 au flou 0 mais **7,2 au flou
0,4** (759,4 / 105,5, r_min = E4) : c8:0 est REFUSÉ en E5' (60 / 1 089 blocs perdus sur 4 marqueurs,
borne de Clopper-Pearson 0,0679 > 2 %), alors qu'il est admis au flou 0 ; S = 52,5 % au code affiché ;
G-A : P = 4,4 sans égaliseur, 1,0 avec. Décisions du registre de G du 2026-12-06 (ADR 0013 Rév. j,
`ARCHITECTURES_plan.md` R-9) : contiguïté par rang, P publiée en lecture retenue et en lecture stricte
(égales ici : E5 n'a pas été filmé) ; clause (a) avec la GMI AVEC égaliseur (`ff1-run --neighbor-eq`),
jamais lancée dans l'essai croisé : aucune admission de l'essai croisé n'est une admission D-k2
complète (bilans rejoués, valeurs inchangées : `LISEZMOI.md`). La prédiction du registre pour E5'
(c8:0 admis) est gardée, et la SIMULATION au flou 0,4 qui la contredit est écrite à côté (décision D5).

## Précision du 2026-12-28 : réglages par défaut de l'émission du bureau

Les décisions et les mesures ci-dessus ne sont pas réécrites : elles valent pour les réglages qu'elles
citent. Seuls les défauts de l'application de bureau changent, à partir de sa version 0.3.5 ; le format
FF1 et sa révision H ne changent pas, et les récepteurs publiés lisent l'ancien et le nouveau signal.

| Émission par défaut | Avant la 0.3.5 | Depuis la 0.3.5 |
|---|---|---|
| `send --profile fast` sans choix de types | un seul type, `c2:1`, 8 rafraîchissements par état | `c2:3x4,c2:2x3,c4:3x4,c6:0x5`, 50 ms par état |
| interface | `c2:3x4,c2:2x3,c4:3x4,c8:0x5`, 6 rafraîchissements par état | la même que ci-dessus |

- C'est le programme par défaut des téléphones et de l'émetteur Web. Les 50 ms sont converties en un nombre
  entier de rafraîchissements de l'écran (3 à 60 Hz, 6 à 120 Hz), une marge noire de 8 px entoure la
  trame, et le module suit la règle commune (`fit_surface`) : 20 px sur un écran 1920 × 1080, au lieu de 10
  dans l'interface.
- `--hold auto` demande ces 50 ms ; `--hold 8` et `--hold 6` restent admis.
- Avec `--program`, `--code`, `--cell` ou `--single-pass`, rien ne change : même signal qu'avant, 8
  rafraîchissements par état sauf `--hold` contraire.
