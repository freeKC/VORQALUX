# FF1, lot « hauts rendements » : codes alignés 2/3 à 5/6 et rejeu des rafales au cadrage serré

Date : 2026-12-03 (soir). Cadre : ADR 0012 (D4, D5, D7, « Débits visés », « Précisions du lot
L3 »), après le lot L3 (`research/reports/FF1_L3_format.md`). **Aucun chiffre de ce rapport n'est un
transfert ni une mesure de bout en bout.** Étiquettes : TEST (logiciel), SIMULATION (canal
BI-AWGN synthétique), REJEU (décodage hors ligne d'images réellement filmées, en mode coset :
les codes n'ont jamais été affichés, le succès d'un bloc est jugé contre les bits affichés),
CALCUL (arithmétique explicite), NOT RUN. Les débits sont NETS, métrique « Débits visés » de
l'ADR : symboles de données de 256 octets par état × états/s ÷ (1 + ε) × 0,998, ε toujours
indiqué ; ce sont des taux de blocs mesurés en REJEU **convertis par CALCUL** (« REJEU + CALCUL ») :
le transport (fontaine, `FastCarousel`, W = 64, `vq-rx`) n'a jamais tourné sur ces pertes (lot L4
de l'ADR : NOT RUN). Toutes les durées viennent d'un PC partagé (32 fils, un autre rejeu actif) :
**machine chargée**.

Règles de calcul (`net_rates.py`, README des pièces) : un NET à ε fixé n'est publié que si ε
couvre les pertes mesurées p selon la **règle D5 de l'ADR** (3 σ, K = 1 026, K + 2 symboles,
blocs perdus indépendants ; ε_D5 reproduit la table D5 à 0,1 point près et l'étend à m = 6, 7, 8,
`d5_table.csv`) ; la **borne basse par états** suit la convention de `STATUS.md` et de
`LAB_seanceA.md` §6.3 : NET(10 %) × q_bas / q, q_bas = Wilson 95 % par états, **états supposés
indépendants** ; on indique aussi si ε = 10 % couvre, par D5, des pertes égales à 1 − q_bas.

Pièces : `research/reports/data/ff1_hauts_rendements/` (README, scripts, CSV). Sorties complètes hors
dépôt : `D:/dev/VORQALUX/work/ff1/HR/`.

## 1. En bref

| Question | Réponse | Étiquette |
|---|---|---|
| Codes alignés de rendement élevé | 4 codes EXPÉRIMENTAUX dans une table à part, `FF1_EXPERIMENTAL_CODES` : id 3 LDPC(18576, 12384) 2/3, id 4 LDPC(16512, 12384) 3/4 (m = 6), id 5 LDPC(18040, 14432) 4/5 (m = 7), id 6 LDPC(19776, 16480) 5/6 (m = 8). **Le produit les refuse** (`Ff1CodeSet::Decided`, défaut : ids 3 à 15 réservés, comme avant le lot) ; seuls les outils de labo, bancs et tests les admettent, explicitement (`Ff1CodeSet::WithExperimental`). `FF1_CODES` (ids 0 à 2) et `STANDARD_CODES` inchangés. Conformes au code du labo ; seuils à ±0,03 dB des LDPC(16128) de même rendement (4/5 : aucune référence du labo) ; plancher de l'entier **non détectable avec ces effectifs** (≤ 6 échecs par point) | TEST, SIMULATION |
| 1 024 Kio/s NET, rafale du soir, tenue 8 (14,95 états/s) | **dépassé en REJEU + CALCUL** au rendement 2/3 : 16 814 / 16 815 blocs, 284 / 285 états, **1 196,7 Kio/s à ε = 10 %** (ε_D5 = 1,2 %), borne basse par états **1 180,7** (ε = 10 % couvre aussi, par D5, les pertes de la borne) ; 3/4 : 0,69 % de blocs perdus, 1 339,1 [1 314,6]. Codes décidés : 4/7 1 013,6 [1 000,1], sous 1 024 | REJEU + CALCUL |
| Validation croisée (moitiés, ordre d'affichage) | règle prudente (rendement le plus élevé à ≤ 1 % de pertes sur la sélection, ε = 10 % ; règle définie a posteriori) : 2/3 puis 3/4 choisis, pertes de la moitié retenue 0 % et 1,32 %, couverts par D5 ; NET nominal 1 196,7 et 1 339,1. Les règles « NET maximal » ne sont **pas** couvertes dans un sens sur deux (cinq combinaisons rafale × règle sur six). Deux plis seulement, moitiés hétérogènes (les 97 visites à une image sont toutes dans la première) | REJEU + CALCUL |
| Tenue 6 (19,96 états/s) | 160 états (8 s) : 1/3 à 3/4 sans aucune perte ; **3/4 : 1 788,1 Kio/s à ε = 10 %**, borne basse 1 746,2 ; codes décidés : 1/2 1 190,6 [1 162,7], 4/7 1 353,6 [1 321,8] ; 1,49 image par état, 81 états vus une seule fois | REJEU + CALCUL |
| Cadrage 0,843 (A-r2, 149 états) | 2/3 : 1,87 % de blocs perdus, 1 187,2 Kio/s à ε = 10 % (ε_D5 = 5,9 %), borne basse 1 142,8 **mais ε = 10 % ne couvre pas, par D5, les pertes de la borne** (5,5 % → 12,9 %) ; 3/4 : 44 % perdus | REJEU + CALCUL |
| Tenue à la main (A-r1-main2) | 24 des 221 états affichés jamais vus (images perdues à l'écriture) : 12,2 % de blocs perdus pour TOUS les codes de 1/3 à 2/3, ε = 10 % ne couvre pas (ε_D5 de 21 à 25 %) | REJEU + CALCUL |
| Ce qui limite | aux rendements ≤ 2/3 : rien de visible (1 bloc perdu) ; à 3/4 et 4/5 : surtout les états vus par UNE seule image (fenêtre d'images entièrement impures) ; à 5/6 : toute la rafale (les visites à deux images portent 48 % des blocs perdus). L'étalonnage pèse dès 3/4 (variante aveugle x3 : 0,058 % au lieu de 0,69 %, choisie sur les mêmes états) | REJEU |
| Images entièrement impures (alerte « 832 / 932 ») | 100 images : 1 à 31 impaires, 76 à 238 paires, 492 et 495. **Compatible avec le journal de l'émetteur** : ce sont exactement les images dont le début d'exposition tombe sur un changement d'état (écart ≤ 0,35 ms contre ≥ 8,13 ms pour toutes les autres) ; la phase ne bouge qu'aux états prolongés par l'émetteur. Mécanisme dans l'image non vérifié | CALCUL |
| Décodage sur le téléphone | ESTIMATION depuis les débits arm64 mesurés (minimum des points mesurés) : 2/3 ≈ 0,27 fil à 15 états/s (itérations majorées), 0,36 à 20 états/s ; 5/6 ≈ 1,2 à 1,6 fil ; temps réel NOT RUN | CALCUL |

Le résultat principal est donc un REJEU coset d'une rafale de 31 s (19 s de tenue 8, 8 s de
tenue 6), un cadrage, un téléphone sur support, converti en NET par CALCUL : **les taux de blocs
décodés, convertis par la formule de l'ADR, dépassent 1 024 Kio/s** ; ce n'est ni un transfert
(transport NOT RUN, lot L4 NOT RUN), ni la tenue dans le temps, ni la généralité du cadrage, et
les codes qui le permettent à 15 états/s ne sont décidés par aucun ADR.

## 2. Codes ajoutés (A, `crates/softfec`)

### 2.1 Contraintes et choix (CALCUL, `codes.csv`)

`LdpcCode::standard(n, num, den)` exige `n % den = 0` ; l'alignement impose `k = 96 + 2 048·m`
(charge `8 + 256·m` octets, `k % 8 = 0` toujours vrai) et `n = k·den/num` entier, seule condition
contraignante. Pour `m ≤ 12` : 2/3 existe à tout `m` ; 3/4 seulement à `m` ∈ {3, 6, 9, 12} ;
4/5 à tout `m` ; 5/6 seulement à `m` ∈ {3, 8} ; 7/8 seulement à `m` ∈ {4, 11} (9 472 ou
25 856 bits, loin des longueurs mesurées : non retenu). Les profils et α du labo s'appliquent tels
quels (2/3 : (3:3, 10:1) ; ≥ 3/4 : (3:5, 10:1) ; α = 0,8). 4/5 à `m` = 7 est retenu comme
rendement intermédiaire : sa construction est la même que celle des autres, mais le labo ne l'a
jamais évalué (pas de LDPC(16128, ·) : 16 128 n'est pas divisible par 5).

| Id | Code | m | Charge | Blocs / état M = 20 (M = 12) | Bourrage M = 20 (M = 12) | Symboles / état M = 20 (M = 12) |
|---|---|---|---|---|---|---|
| 2 (rappel) | (18088, 10336) 4/7 | 5 | 1 288 o | 60 (70) | 17 220 (15 890) | 299 (349) |
| 3 | (18576, 12384) 2/3 | 6 | 1 544 o | 59 (69) | 6 516 (306) | 353 (413) |
| 4 | (16512, 12384) 3/4 | 6 | 1 544 o | 66 (77) | 12 708 (10 626) | 395 (461) |
| 5 | (18040, 14432) 4/5 | 7 | 1 800 o | 61 (71) | 2 060 (1 210) | 426 (496) |
| 6 | (19776, 16480) 5/6 | 8 | 2 056 o | 55 (64) | 14 820 (16 386) | 439 (511) |

(1 102 500 et 1 282 050 cellules de données en 2 px ; symboles = blocs × m − 1 ; valeurs aussi
figées par le test `adr_table_d4_blocks_and_padding` de `vq-fast`.) Le 5/6 perd 0,75 bloc par
état à l'arrondi : il ne porte que 3 % de symboles de plus que le 4/5.

**Séparation produit / labo.** Les identifiants 3 à 6 ne sont décidés par aucun ADR (l'ADR 0012
D4 ne décide que 0 à 2 et réserve les autres). Ils sont donc dans une table à part
(`FF1_EXPERIMENTAL_CODES`) et ne sont admis que par un jeu explicite, `Ff1CodeSet` :
`Decided` (défaut, seul jeu du produit) ou `WithExperimental` (outils de labo, bancs, tests).
`LdpcCode::ff1`, `ff1_codes`, `ff1_symbols_per_block`, `Ff1Format::validate` / `capacity`,
`Ff1Geometry::new`, `Ff1Header::from_message` / `decode_bits` et `Ff1ReceiverConfig::default()`
restent sur les ids 0 à 2 et refusent 3 à 15 (`FormatError::Code`) ; les variantes `*_in(…, set)`,
`Ff1Front::with_codes` et le champ `Ff1ReceiverConfig::codes` donnent l'accès explicite. Un ADR
futur reste libre d'attribuer d'autres paramètres aux ids 3 à 6 sans qu'un récepteur déjà
construit n'ouvre de session sur eux.

### 2.2 Conformité et tests (TEST)

- Vecteurs du labo : `labref vectors-ff1-hr` → `tests/vectors/lab_ldpc_ff1_hr_vectors.txt`
  (matrices H, 8 mots de code, 12 décodages du mot nul et 12 de mots non nuls à valeurs
  spéciales, produits par `vq_lab_core`), vérifiés par
  `lab_conformance.rs::ff1_high_rate_codes_match_the_lab` ; fichier régénéré au passage du
  correcteur : seul l'en-tête change (il nomme désormais la commande `vectors-ff1-hr`), corps
  identique ; `vectors-ff1` : fichier identique à celui du lot L3.
- Vecteurs figés de l'entier : 12 lignes ajoutées EN FIN de `int_decoder_vectors.txt` (les
  51 lignes existantes inchangées, `git diff` : +12 / −0) ; contrôle 48 → 60 cas (ce contrôle de
  l'arithmétique du décodeur exerce les codes expérimentaux sans les rendre admissibles).
- `BlockCodec` : le test des codes FF1 couvre les 7 codes (charge `8 + 256·m`, CRC32C,
  brouillage, mauvaise graine refusée, lots de 16 = décodages seuls à 0,85 × la limite).
- Table : identifiants dans l'ordre, `k = 96 + 2 048·m` contrôlé pour chaque entrée, ids 3 à 15
  refusés par le jeu du produit, 7 à 15 par les deux jeux ; `m` alignés de 3/4, 5/6 et 7/8
  recalculés sans terme tautologique.
- Seuils : `threshold.rs::ff1_high_rate_codes_hold_the_threshold_of_their_rate` (2/3, 3/4, 5/6 ;
  96 blocs par code ; référence : seuil du labo du LDPC(16128) de même rendement) et, à part,
  `ff1_4_5_code_holds_its_own_float_threshold_self_referenced` : pour 4/5, la référence est le
  seuil du flottant DU PRODUIT (0,5851, 2 000 blocs) ; ce test ne contrôle que l'entier contre le
  flottant et la non-régression, il ne détecterait pas un code 4/5 plus faible que prévu (même
  limite que le 4/7 du lot L3, auto-référencé lui aussi).

### 2.3 Seuils, plancher, débit (SIMULATION, `softfec_bench ff1 --ids 3,4,5,6`)

| Code | σ à BLER 1 % flottant / entier (écart à la limite) | Référence LDPC(16128) | Plancher +0,5 dB / +1 dB, échecs fl. / ent. sur 10 000 | Sur 50 000 (2/3 et 5/6) |
|---|---|---|---|---|
| (18576) 2/3 | 0,7101 / 0,7101 (0,665 dB) | 0,7101 / 0,7095 | 2 / 2 ; 1 / 2 | 5 / 6 ; 2 / 4 (réf. 9 / 10 ; 1 / 3) |
| (16512) 3/4 | 0,6282 / 0,6282 (0,650 dB) | 0,6280 / 0,6280 | 0 / 0 ; 0 / 0 | - |
| (18040) 4/5 | 0,5851 / 0,5851 (0,574 dB) | aucune | 0 / 0 ; 0 / 0 | - |
| (19776) 5/6 | 0,5548 / 0,5550 (0,537 dB) | 0,5531 / 0,5536 | 0 / 0 ; 0 / 0 | 2 / 3 ; 1 / 1, **dont 2 / 2 et 1 / 1 mots faux à syndrome nul** (réf. 2 / 2 ; 0 / 1, aucun mot faux) |

Plancher de l'entier (ADR 0011 : 1,1 à 1,7 fois plus de blocs faux que le flottant) : **non
détectable avec ces effectifs** (au plus 6 échecs par point). Les écarts observés vont dans le
sens de l'ADR 0011 : au 2/3 sur 50 000 blocs, 5 contre 6 et 2 contre 4 (référence 9 contre 10 et
1 contre 3) ; sur données réelles (§4.5), le flottant décode presque toujours autant ou un peu
plus. Aucun test apparié (McNemar) n'a été fait : les paires discordantes ne sont pas
enregistrées, et avec 10 contre 14 échecs au total au 2/3 aucun test ne conclurait. Plancher de
l'entier à haut rendement : **non mesuré** (question ouverte, §9).

Mots faux à syndrome nul : au 5/6 aligné, 6 des 7 échecs simulés sur 50 000 blocs sont des mots
faux (3 par décodeur sur 100 000 décodages, les deux décodeurs voyant les mêmes blocs), contre
**0 sur 5 échecs** pour la référence LDPC(16128, 13440) ; et 3 mots faux dans le rejeu du soir
(§4.5). Cela évoque un plancher STRUCTUREL du code (mots de faible poids), distinct du plancher
de l'entier ; le CRC32C par bloc est la seule protection (dans la chaîne produit, ces blocs sont
refusés par le CRC : 0 charge fausse). Le 5/6 aligné n'est pas recommandé, pour ses pertes ET
pour cette raison.

Débit sur un fil (`softfec_hr_speed_machine_chargee.csv`, sortie `ff1_speed.csv` du banc,
machine chargée, dispersion forte) : `bloc_lot16` 7,4 à 10,1 Mbit/s codés au seuil, 27,6 à 49,8 à
+1 dB.

## 3. Format et outil (B, C)

- `vq-fast` (TEST) : format inchangé ; seule la porte d'entrée des identifiants de code change
  (§2.1). Tests : boucle idéale réduite (`ff1_loop.rs`, 7 codes × c ∈ {2, 3}, 40 états, 0 perte,
  0 bit faux, codes expérimentaux admis explicitement), caméra dégradée (`ff1_degraded.rs`, codes
  3 à 6 en 2 px, 0 bloc perdu, 0 faux), bandeau par ailleurs valide annonçant un identifiant 3 à
  15 (`ff1_hostile.rs`) : refusé par le récepteur par défaut (aucune session, aucun état, aucune
  panique, même répété ; `FormatError::Code`), 3 à 6 admis seulement avec `WithExperimental`, 7 à
  15 jamais ; tests unitaires du format et du bandeau étendus de même (le test d'origine qui
  refuse le code 3 est rétabli) ; vecteurs dorés : 2 réglages AJOUTÉS à la fin (code 4 en 2 px,
  code 6 en 3 px à M = 12 ; `git diff` : +16 / −0). Boucle idéale complète 3200 × 2000 des codes 3
  à 6 (`ff1_bench ideal`, 200 états) aux **quatre** réglages M ∈ {20, 12} × c ∈ {2, 3}
  (`ideal_hr.csv`, 16 lignes) : 0 bloc perdu, 0 bit faux partout (M = 20, 2 px : 11 800 / 13 200
  / 12 200 / 11 000 blocs).
- `ff1-labreplay` : options `--calibs`, `--combines`, `--decoders` (appliqué à tous les codes),
  `--split-visits` (un état affiché deux fois compte deux fois, ordre CHRONOLOGIQUE des
  étalonnages), sorties `state_obs.csv` et `state_codes.csv` ; codes ajoutés : ids 3 à 6 et
  LDPC(16128, ·) 3/4 et 5/6. Une restriction valide qui laisse un fichier vide (« moyenne »
  absente de `--combines`, « entier_lot16 » absent de `--decoders`, décodeurs de diagnostic sans
  étalonnage oracle) est signalée par un AVERTISSEMENT sur la sortie d'erreur et dans
  `summary.txt`. **Non-régression** (REJEU, A-d1, sans option, binaire final) : 2 142 lignes de
  `blocks.csv` sur 2 142 identiques à `ff1_L1/blocks.csv` (écart 0, `compare_A-d1.txt`), 1 656
  lignes nouvelles ; les 9 lignes des codes 0 à 2 de `ff1_blocks.csv` identiques à
  `ff1_L3/ad1_ff1_chain.csv`. A-r2 rejoué : les 24 lignes communes avec
  `replay_seanceA_r2/blocks.csv` sont identiques ; le verdict « ECHEC » du comparateur est sans
  objet (690 lignes de variantes non rejouées, note en tête de `compare_A-r2.txt`). Rafale du soir
  en visites réunies (§4.6) : les 6 lignes de la méthode figée sont identiques au rejeu complet
  de l'orchestrateur (`replay_soir_r1`, binaire `1da6dfc`). Front produit identique bit à bit au
  labo sur les trois rafales (503 698 125 + 297 597 427, 303 513 525, 415 175 081 cellules).
- Durée (machine chargée) : rafale du soir, 4 étalonnages, 12 codes : 752 s (condition 1) +
  276 s (conditions 2 et 3) = 1 028 s ; le rejeu complet de la même rafale par l'outil sans
  restriction (23 variantes, 6 codes) a pris 81 min (`STATUS.md`). Un rejeu restreint à la seule
  méthode figée sans comparaison au labo : 186 à 199 s (condition 1).
- `softfec_bench ff1 --ids` refuse désormais tout identifiant illisible ou inconnu (au lieu d'un
  CSV vide) et ne mesure le débit que des codes expérimentaux de la liste.

## 4. Rafale du soir A-r1 (3840 × 2160, 1,047, sur support, HDR coupé) : RÉSULTAT PRINCIPAL

### 4.1 Alertes du labo (vérifiées, elles ne faussent pas le rejeu)

- « identification 832 / 932 » : les 100 images non identifiées n'ont **aucune** rangée propre
  ni bandeau lu (`clean_row_fraction` 0) : images **1 à 31 impaires, puis 76 à 238 paires**, plus
  492 et 495 ; les images 32 à 75 sont toutes propres (changement de parité entre les deux
  fenêtres). CALCUL (`phase.py`, `phase_soir.csv`, aucune image relue) : en recalant l'horloge du
  capteur sur celle de l'émetteur par les 832 images identifiées (décalage compatible à ±8,1 ms
  près, commun à toutes les images), les 100 images entièrement impures sont **exactement** celles
  dont le début d'exposition tombe sur un changement d'état (écart ≤ 0,35 ms), toutes les autres
  en sont à ≥ 8,13 ms : séparation complète. À 30 i/s et 15 états/s, la phase est verrouillée ;
  elle ne bouge que d'un rafraîchissement (8,33 ms) quand l'émetteur prolonge un état : états
  prolongés aux images 32-33 et 40-41 (sortie de la première fenêtre), 72 à 76 (entrée dans la
  seconde, d'où le changement de parité), 239-240 (sortie), 489-490 et 496 (images 492, 495), et
  quatre autres sans effet visible. 98 des 100 images impures sont à une même position de phase
  (modulo une période d'image, pas de 8,33 ms) sur les quatre visitées. Le mécanisme dans l'image
  (balayages du capteur et du panneau de vitesses voisines, de sorte que chaque rangée enjambe le
  changement) reste une HYPOTHÈSE non vérifiée sur les images ; la fréquence d'apparition hors de
  cette rafale n'est pas mesurée. Conséquence : 97 visites de `bin-c2-h8` (états 47 à 62 et 85 à
  165 du premier passage) n'ont qu'UNE image. Aucun état affiché n'est perdu (285 / 285,
  160 / 160, 45 / 45 vus).
- « captés 0,000 » : le critère du labo exige une image avec ≥ 99 % des cellules de données
  valides. Ici chaque image identifiée a au plus 97,9 % de rangées propres (médiane 96,75 % ;
  A-r2 et A-r1-main2 : 99,75 %), sans lien avec la parité (médianes 96,75 % et 96,69 %) :
  ≈ 3 % des rangées ne sont propres dans aucune image (réunion par état : médiane 96,9 %, min
  91,2 %), leurs cellules sont des effacements (LLR 0) que le code absorbe. Cause non établie
  (hypothèse : lecture des règles à 1,047 px capteur par px écran).
- États/s : états AFFICHÉS ÷ durée corrigée par le journal de l'émetteur (`conditions.csv`) :
  285 / 19,0687 s = **14,946** (13 états prolongés), 160 / 8,0167 s = **19,958**, 45 / 3,0083 s.
  L'écran tournait à 119,9999 Hz : 15 états/s nominaux, et non 14,475 (écran à 115,8 Hz de
  l'ADR). Un état affiché non évalué compterait pour tous ses blocs perdus (aucun ici). Le cycle
  de `bin-c2-h8` a 255 états : 30 ont été affichés deux fois (second passage), soit 285 états
  affichés, évalués comme 285 visites (`--split-visits`, §4.6).

### 4.2 Binaire 2 px, tenue 8 (285 visites, méthode figée a-hist64x2-w8, moyenne, entier par lots de 16)

Permutation : blocs comptés sur la permutation d'état du labo (`etat-labo`, coset) ; colonne
« π FF1 » : chaîne produit (`ff1_blocks.csv` : π FF1, `BlockCodec`, CRC32C ; `chaine_produit.csv`).

| Code | États complets | Blocs (`etat-labo`) | p | p, π FF1 | ε_D5 | NET ε = 10 % | ε = 6,8 % | ε = 5 % | NET à ε_D5 | Borne basse à 10 % (couvre ?) |
|---|---|---|---|---|---|---|---|---|---|---|
| (18720) 1/3 | 285 | 16 530 / 16 530 | 0 | 0 | 0,3 % | 586,5 | 604,0 | 614,4 | 643,2 | 578,7 (oui) |
| (16576) 1/2 | 285 | 18 810 / 18 810 | 0 | 0 | 0,2 % | 891,6 | 918,3 | 934,0 | 978,8 | 879,7 (oui) |
| (18088) 4/7 | 285 | 17 100 / 17 100 | 0 | 0 | 0,4 % | 1 013,6 | 1 044,0 | 1 061,9 | 1 110,6 | 1 000,1 (oui) |
| **(18576) 2/3** | 284 | 16 814 / 16 815 | 0,006 % | 0,006 % | 1,2 % | **1 196,7** | 1 232,5 | 1 253,7 | 1 301,1 | **1 180,7** (oui : 5,3 %) |
| (16512) 3/4 | 280 | 18 680 / 18 810 | 0,69 % | 0,75 % | 3,5 % | 1 339,1 | 1 379,2 | 1 402,8 | 1 423,0 | 1 314,6 (oui : 7,0 %) |
| (18040) 4/5 | 268 | 16 807 / 17 385 | 3,33 % | 3,32 % | 9,2 % | 1 444,1 | non couvert | non couvert | 1 455,2 | 1 402,6 (**non** : 13,9 %) |
| (19776) 5/6 | 237 | 14 202 / 15 675 | 9,40 % | 9,26 % | 20,9 % | non couvert | non couvert | non couvert | 1 354,5 | non couvert |

« Couvre ? » : ε = 10 % couvre-t-il, par D5, des pertes égales à 1 − q_bas (ε_D5 requis entre
parenthèses) ; q_bas = 0,987 aux codes ≤ 2/3 (m_eff = 285). La borne basse est une borne de
Wilson par états, ÉTATS SUPPOSÉS INDÉPENDANTS, sur UNE rafale : ce n'est pas une garantie (les
pertes viennent en grappes, §4.3). LDPC(16128, ·), non alignés (taux de blocs seulement) : 2/3
19 380 / 19 380, 3/4 0,69 % perdus, 5/6 9,49 %. Chaîne produit : 2/3 16 814 / 16 815 (1 non
convergé), 3/4 141 non convergés, 4/5 577 blocs perdus dont 1 mot faux arrêté par le CRC, 5/6
1 452 non convergés ; 0 charge fausse à tous les codes.

Sensibilité (mêmes 285 visites ; pertes de blocs) :

| Étalonnage | 2/3 | 3/4 | 4/5 | 5/6 |
|---|---|---|---|---|
| a-hist64x2-w8 (figé) | 0,006 % | 0,69 % | 3,33 % | 9,40 % |
| a-hist64x4-w8 | 0 | 0,19 % | 2,30 % | 7,05 % |
| a-hist64x3-w8 | 0 | 0,058 % | 2,04 % | 5,27 % |
| o-hist (oracle, une table pour la rafale) | 0,006 % | 0,46 % | 3,27 % | 9,76 % |

L'oracle `o-hist` n'est pas une borne haute ici : table unique (sans zones ni fenêtre), il fait
moins bien que les variantes aveugles à zones. L'étalonnage pèse donc dès 3/4. Ces écarts ne
justifient pas de changer la méthode figée sur cette rafale (la variante x3 serait choisie et
jugée sur les mêmes états) : à juger sur des données neuves.

### 4.3 Ce qui limite (REJEU, `pertes.csv`, `pertes_etats.csv`, `apparie_combines.csv`)

| Code | Visites à 1 image : incomplètes / 97, blocs perdus / blocs | Visites à 2 images : incomplètes / 188, blocs perdus / blocs |
|---|---|---|
| 2/3 | 1, 1 / 5 723 (état 102, erreur dure 5,0 %) | 0, 0 / 11 092 |
| 3/4 | 4, 124 / 6 402 (erreur dure médiane 5,5 %) | 1, 6 / 12 408 |
| 4/5 | 12, 436 / 5 917 | 5, 142 / 11 468 |
| 5/6 | 22, 766 / 5 335 | 26, 707 / 10 340 |

Lecture : aux rendements ≤ 2/3, rien ne limite visiblement (un seul bloc perdu). À 3/4 et 4/5,
les pertes se concentrent sur les visites à une image (fenêtre des images entièrement impures,
§4.1), surtout celles dont l'erreur dure dépasse 4 % (médiane de la rafale 2,7 %) ; à 3/4 la
concentration n'est qu'à la limite de la signification (4 visites incomplètes sur 5 dans un
groupe qui compte 34 % des visites : probabilité binomiale ≈ 0,05). À 5/6, les visites à deux
images portent 48 % des blocs perdus : toute la rafale limite. Les visites à une image ne sont
pas de moindre qualité en médiane (erreur dure médiane 2,73 % contre 2,67 % aux visites à deux
images, états différents) : c'est leur queue (erreur dure > 4 %) qui perd des blocs.

Moyenne contre meilleure image (rejeu de contrôle APPARIÉ, mêmes visites, `--combines
meilleure,moyenne`, contrôle : les 3 420 lignes « moyenne » sont identiques au rejeu principal) :
sur les 188 visites à deux images, la moyenne et la meilleure image seule font jeu égal à 2/3 et
3/4 (une seule visite discordante à chacun de ces deux codes), et la moyenne fait mieux à 4/5 (11 326
contre 11 236 blocs ; 6 visites complètes avec la moyenne seule contre 0, test du signe
p = 0,03) et à 5/6 (9 633 contre 9 344 ; 14 contre 5, p = 0,06). La phrase de la première
version (« c'est la seconde image qui sauve ces états, pas la moyenne ; l'erreur est surtout
fixe ») n'était pas établie ; elle est retirée : la moyenne apporte quelque chose aux rendements
élevés, et rien n'a été mesuré sur la part fixe ou temporelle de l'erreur.

### 4.4 Tenue 6 (20 états/s filmés à 30 i/s) et binaire 3 px

- Tenue 6, 160 visites : 1,494 image par état (81 états vus une fois, 79 deux fois) ; toutes les
  observations ont ≥ 95 % de rangées propres ; 2 images entièrement impures seulement ; cadence
  effective 19,958 états/s (2 états prolongés). Méthode figée : 1/3 à 3/4 sans aucune perte ;
  NET à ε = 10 % [borne basse] : 1/3 783,2 [764,8] ; 1/2 1 190,6 [1 162,7] ; 4/7 1 353,6
  [1 321,8] ; 2/3 1 598,0 [1 560,5] ; **3/4 1 788,1 [1 746,2]** (ε = 10 % couvre les pertes des
  bornes : ε_D5 requis 5,6 à 7,0 %) ; 4/5 : 1,22 % perdus (π FF1 : 1,06 %), 1 928,5 [1 866,5,
  ε = 10 % ne couvre pas les pertes de la borne : 10,5 %] ; 5/6 : 3,11 %, ε_D5 = 9,2 %, 1 987,3
  [1 905,7, non couvert : 16,2 %]. Sur 8 s seulement (m_eff = 160), et la phase n'y a pas produit
  de fenêtre d'images impures : rien ne dit qu'une fenêtre comme celle de la tenue 8 n'y
  arriverait pas.
- Binaire 3 px, 45 visites : tous les codes jusqu'à 5/6 sans perte ; 5/6 : 648,0 à ε = 10 %
  [borne 597,1 ; 45 états seulement : ε = 10 % ne couvre pas les pertes de la borne].

### 4.5 Décodeur flottant (référence)

Mêmes LLR `i8` (méthode figée), décodeur flottant du labo (`FloatMinSum`) au lieu de l'entier
par lots, sur les trois rafales. Blocs corrects, flottant − entier : rafale du soir, tenue 8 :
0 de 1/3 à 3/4 (2/3 : 16 814 des deux côtés), +6 à 4/5 (16 813), +10 à 5/6 (14 212 ; mots faux
3 entier, 2 flottant), +2 et +3 aux LDPC(16128) 3/4 et 5/6 ; tenue 6 : 0 sauf 4/5 (−1) ; 3 px :
0 ; A-r2 : 0 au 1/3 et au 4/7, **+1 au 1/2** (9 834 / 9 834), +2 à 2/3 (8 629), +4 à 3/4, −2 au
LDPC(16128, 10752) (2 mots faux de chaque côté) ; A-r1-main2 : au plus +27 (5/6, 0,22 % des
blocs). L'écart ne dépasse pas 0,07 % des blocs sur la rafale du soir et ne change aucune
conclusion de ce rapport ; il ne mesure pas le plancher de l'entier (§2.3).

### 4.6 Visites séparées ou réunies (REJEU de contrôle, `apparie_visites.csv`)

Tous les rejeux du lot passent `--split-visits` : la méthode figée y est appliquée en VISITES
SÉPARÉES et dans l'ordre CHRONOLOGIQUE (la fenêtre causale de 8 états de l'étalonnage suit
l'ordre d'affichage), alors que les rejeux L1 et L3 réunissaient les passages d'un même état et
ordonnaient par numéro d'état. Rejeu de contrôle de la condition 1 SANS l'option (méthode figée
seule) : sur les 225 états vus une seule fois, blocs corrects identiques à tous les codes
jusqu'à 4/5 (225 / 225 états), 223 / 225 à 5/6 ; les 30 états revus, réunis, sont mieux observés
(4/5 : 1 830 / 1 830 contre 3 481 / 3 660 en deux visites). Totaux réunis (255 états) : 2/3
15 044 / 15 045, 3/4 16 700 / 16 830 (les mêmes 130 blocs perdus). Le compte en visites
séparées est donc le plus prudent des deux, et c'est le seul qui compte chaque état affiché
comme le fait le débit (285 états affichés en 19,07 s).

## 5. Rafales de la séance A (même méthode, mêmes codes)

- **A-r2** (4080 × 3060, 0,843, 149 états, 14,83 états/s) : 1/3 8 642 / 8 642, 581,8 [567,2] ; 1/2
  9 833 / 9 834, 884,5 [862,2] ; 4/7 8 939 / 8 940, 1 005,6 [980,2] : identiques au rejeu précédent
  et à `STATUS.md` ; **2/3 : 8 627 / 8 791 (1,87 %, π FF1 1,79 %, 139 / 149 états), 1 187,2 Kio/s
  à ε = 10 %** (ε_D5 = 5,9 % ; 6,8 % couvre, 5 % non), NET à ε_D5 1 233,8, borne basse 1 142,8
  mais ε = 10 % **ne couvre pas**, par D5, les pertes de la borne (1 − q_bas = 5,5 % demande
  12,9 %) ; 3/4 : 44 % perdus ; 4/5 et 5/6 : 0 bloc. a-hist64x3-w8 : 2/3 0,16 %, 3/4 20 %. Au
  cadrage large, 2/3 passe encore en ponctuel, sans marge de rendement et sans borne couverte.
- **A-r1-main2** (tenue à la main, 1,01 à 1,03, 337 images perdues à l'écriture) :
  `bin-c2-h8` 197 états vus sur 221 affichés, **12,2 % de blocs perdus pour tous les codes de 1/3
  à 2/3** (les 24 états jamais vus), aucun ε ≤ 10 % ne couvre (ε_D5 de 21,1 % au 1/3 à 24,6 % au
  2/3 ; NET à ε_D5 : 1/2 802,3, 2/3 1 054,9, en supposant des pertes indépendantes, ce qu'elles ne
  sont pas). Sur les 197 états vus : 2/3 perd l'état 102 (1 bloc) et trois états vus sur 3,9 à
  6,4 % de leurs rangées ; 3/4 en perd 7 (a-hist64x3-w8 : les 3 mêmes états partiels). Tenue 6 :
  75 états vus sur 159 (56,6 % perdus) ; 3 px : 34 / 44. Ce sont des pertes de COUVERTURE (images
  non écrites), pas de décodage.

## 6. Validation croisée du rendement (REJEU + CALCUL, `xval.csv`)

Sélection et évaluation sur des états disjoints. Moitiés dans l'ordre d'affichage (première
image de chaque visite) ; deux plis seulement. Les moitiés sont hétérogènes : en tenue 8, les 97
visites à une image sont TOUTES dans la première moitié (images 0 à 237), aucune dans la seconde
(colonnes `visites_1_image_*`). La validation croisée ne porte que sur les visites ÉVALUÉES
(aucun état jamais vu sur la rafale du soir ni sur A-r2 ; les 24 de A-r1-main2 n'y entrent pas).
Trois règles, toutes jugées par D5 : `eps_d5` (code de NET maximal à l'ε_D5 des pertes de la
sélection), `eps10` (ε = 10 %, NET maximal parmi les codes que 10 % couvre sur la sélection),
`prudente` (ε = 10 %, rendement le plus élevé dont les pertes de la sélection sont ≤ 1 % ;
**règle définie après avoir vu les deux autres échouer**, donc a posteriori, à éprouver sur une
rafale neuve). « Couvert » : l'ε choisi couvre, par D5, les pertes de la moitié retenue ; le NET
indiqué est le NET NOMINAL de la rafale à cet ε, pas une mesure propre à la moitié.

| Rafale, condition | Règle | Choisi sur 1ʳᵉ moitié → évalué sur 2ᵉ | Choisi sur 2ᵉ → évalué sur 1ʳᵉ |
|---|---|---|---|
| soir, tenue 8 | prudente | 2/3 : 0 perte, couvert, NET nominal **1 196,7** | 3/4 : 1,32 % (ε_D5 4,7 %), couvert, **1 339,1** |
| soir, tenue 8 | eps10 | 3/4 : 0,06 %, couvert, 1 339,1 | 4/5 : 5,03 % (ε_D5 11,9 %), **non couvert** |
| soir, tenue 8 | eps_d5 | 4/5 (ε 11,9 %) : 1,63 %, couvert, 1 419,7 | 4/5 (ε 5,75 %) : 5,03 %, **non couvert** |
| soir, tenue 6 | prudente | 3/4 : 0, couvert, 1 788,1 | 4/5 : 2,44 % (ε_D5 7,1 %), couvert, 1 928,5 |
| soir, tenue 6 | eps10 | 4/5 : 0, couvert, 1 928,5 | 5/6 : 4,98 % (ε_D5 12,3 %), **non couvert** |
| soir, tenue 6 | eps_d5 | 4/5 (ε 7,1 %) : 0, couvert, 1 980,4 | 4/5 (ε 0,3 %) : 2,44 %, **non couvert** |
| A-r2 | prudente | 4/7 : 0, couvert, 1 005,6 | 2/3 : 3,57 % (ε_D5 9,4 %), couvert, 1 187,2 |
| A-r2 | eps10 | 2/3 : 0,18 %, couvert, 1 187,2 | 2/3 : 3,57 % (ε_D5 9,4 %), couvert, 1 187,2 |
| A-r2 | eps_d5 | 2/3 (ε 9,4 %) : 0,18 %, couvert, 1 194,2 | 2/3 (ε 1,75 %) : 3,57 %, **non couvert** |

Choix fait sur A-r1-main2 (états vus seulement), appliqué à toute la rafale du soir : `eps10`
choisit 3/4 en tenue 8 (0,69 % perdus, couvert, 1 339,1) ; `eps_d5` choisit 4/5 avec ε = 13,9 %
en tenue 8 (3,33 %, couvert, 1 394,2) et ε = 18,0 % en tenue 6 (1,22 %, couvert, 1 797,3) ; la
règle prudente ne trouve aucun code à ≤ 1 % sur A-r1-main2 (états partiellement observés).
Binaire 3 px (45 visites, aucune perte) : toutes les règles choisissent 5/6, couvert. Lecture :
**choisir le code de NET maximal sur les états mêmes où on le juge surestime** (dans cinq des six
combinaisons rafale × règle « NET maximal », un sens sur deux n'est pas couvert ; seule A-r2 avec
`eps10` l'est dans les deux sens) ; avec une marge (ε = 10 % et un rendement dont les pertes de
sélection sont ≤ 1 %), le choix a tenu dans les six cas sur les états non vus, ici
2/3 ou 3/4 en tenue 8 (NET nominal 1 196,7 ou 1 339,1 Kio/s). Deux plis, des moitiés
hétérogènes et une règle a posteriori : ce n'est pas une validation au sens fort.

## 7. Lecture par objectif (1 024 Kio/s NET)

| Critère | Tenue 8 (14,95 états/s) | Tenue 6 (19,96 états/s) |
|---|---|---|
| Ponctuel, ε = 10 % (couvert par D5) | **oui** : 2/3 1 196,7 ; 3/4 1 339,1 ; 4/5 1 444,1 ; codes décidés : non (4/7 1 013,6) | **oui** : 1/2 1 190,6 ; 4/7 1 353,6 ; 2/3 1 598,0 ; 3/4 1 788,1 |
| Borne basse par états (convention de `STATUS.md`), pertes de la borne couvertes par 10 % | **oui** : 2/3 1 180,7 ; 3/4 1 314,6 ; 4/5 : borne 1 402,6 mais non couverte | **oui** : 1/2 1 162,7 ; 4/7 1 321,8 ; 3/4 1 746,2 |
| Validation croisée (règle prudente, a posteriori) | **oui** : 2/3 et 3/4 choisis, couverts (1 196,7 et 1 339,1 nominaux) | **oui** : 3/4 et 4/5 choisis, couverts (1 788,1 et 1 928,5 nominaux) |
| Rendement immédiatement supérieur | 3/4 passe (0,69 %, borne couverte) ; 4/5 passe en ponctuel à ε = 10 % (ε_D5 9,2 %) mais pas sa borne ; 5/6 non | 4/5 et 5/6 passent en ponctuel, pas leur borne |
| Autre rafale au cadrage large (A-r2) | 2/3 1 187,2 en ponctuel (1,87 % perdus), borne non couverte ; 3/4 non | NOT RUN (aucune tenue 6 à ce cadrage) |
| Tenue à la main (A-r1-main2) | non : 12 % d'états jamais vus | non : 57 % |

Verdict : à 15 états/s, 1 024 Kio/s NET est **dépassé en REJEU + CALCUL sur une seule rafale**
au rendement 2/3 (codes EXPÉRIMENTAUX, non décidés), ponctuel et borne basse compris ; il ne
l'est pas avec les codes décidés (4/7 : 1 013,6). À 20 états/s, il l'est déjà avec les codes
décidés 1/2 et 4/7, borne basse comprise, sur 160 états (8 s). Dans les deux cas : non établi
comme débit de transfert.

Ce que ces bornes ne couvrent pas : une seule rafale de 31 s (19 s de tenue 8, 8 s de tenue 6),
un seul cadrage, un seul téléphone, une seule heure ; états consécutifs corrélés (les pertes
viennent en grappes : 81 états d'affilée vus une fois), alors que la borne de Wilson et la
règle D5 supposent l'indépendance ; codes jamais affichés (coset) ; aucune trame FF1 filmée
(bandeau, bourrage, brouillage réels NOT RUN) ; transport (fontaine, `FastCarousel`, W = 64,
`vq-rx`) sur ce motif de pertes : lot L4 NOT RUN ; aucun récepteur en temps réel.

## 8. Coût de décodage et temps réel (CALCUL, ESTIMATION, `cout_decodage.csv`)

Itérations du rejeu (méthode figée, tenue 8) et débit `bloc_lot16` MESURÉ sur le Galaxy S24+
(canal synthétique, un fil, `telephone_softfec/speed.csv`) du LDPC(16128, ·) de même rendement,
converti en bits × itérations par seconde. Ce produit n'est pas constant (coût fixe par bloc :
il baisse aux faibles nombres d'itérations, ceux du rejeu) ; on prend le MINIMUM des trois
points mesurés (seuil, +1 dB, +3 dB) : 267,7 M au 2/3 (point +3 dB), 293,6 M au 3/4 (+3 dB),
230,2 M au 5/6 (seuil). Itérations majorées : chaque lot de 16 itère comme le bloc le plus lent
de son état. Le résultat est une ESTIMATION, pas un majorant : codes alignés approchés par le
code de 16 128 bits, 4/5 par la moyenne de 3/4 et 5/6, coût supposé proportionnel à n ×
itérations.

| Code | Itérations moyennes / majorées par lot | États à 50 itérations | Fils arm64 à 15 états/s (moy. / maj.) | à 20 états/s (maj.) |
|---|---|---|---|---|
| 1/2 | 2,22 / 3,12 | 0 % | 0,13 / 0,19 | 0,25 |
| 2/3 | 2,79 / 4,05 | 0,4 % | 0,19 / 0,27 | 0,36 |
| 3/4 | 3,91 / 5,55 | 1,8 % | 0,26 / 0,37 | 0,50 |
| 4/5 | 6,13 / 8,58 | 6,0 % | 0,40 / 0,56 | 0,75 |
| 5/6 | 10,32 / 14,34 | 15,8 % | 0,85 / 1,18 | 1,57 |

Selon cette estimation, le décodage LDPC du 2/3 tient dans environ un quart de fil arm64, loin
des deux fils réservés par l'ADR ; le poste lourd du récepteur reste le front (≈ 61 ms médians
par image sur ce PC chargé, 32 fils, NOT RUN sur le téléphone). Le coût monte vite au-delà de
3/4 (lots à 50 itérations). Temps réel sur le téléphone : NOT RUN. Sur PC (machine chargée,
chaîne produit parallèle) : 8,9 ms par état à 2/3, 12,9 à 3/4, 18,1 à 4/5, 21,6 à 5/6.

## 9. Réserves

- REJEU en coset : un vrai transfert ajoute bandeau, bourrage connu (qui étalonne en plus),
  brouillage, ingestion `vq-rx` ; aucun n'a été filmé. Le succès d'un bloc est jugé contre les
  bits affichés. Les NET sont des CALCULS sur ces taux de blocs ; le transport sur le motif réel
  des pertes (lot L4 de l'ADR, qui doit fixer ε) : NOT RUN.
- La phase caméra / écran (30 i/s, 15 états/s) a produit ici 100 images entièrement impures
  (5,3 s d'une image sur deux), à une position de phase sur quatre ; le lien avec le changement
  d'état est établi par CALCUL sur les journaux, le mécanisme dans l'image est une hypothèse non
  vérifiée, et la fréquence d'apparition sur d'autres rafales n'est pas mesurée.
- Tenue 6 : 160 états ; A-r2 : 149 ; 3 px : 45 ; les bornes ont la statistique de ces effectifs.
- ε est dimensionné par la règle D5 sur des pertes de blocs mesurées ici et supposées
  indépendantes ; elles ne le sont pas (grappes d'états).
- Les débits supposent l'écran à 120 Hz exacts (15 états/s nominaux) ; à 115,8 Hz, retirer 3,5 %.
- Les identifiants 3 à 6 et le choix 4/5 m = 7 sont expérimentaux, non décidés par un ADR ; le
  produit les refuse.
- Plancher du décodeur entier à haut rendement : non mesuré (≤ 6 échecs par point simulé) ;
  plancher structurel probable du 5/6 aligné (mots faux à syndrome nul).
- Seuil du 4/5 auto-référencé (aucun code 4/5 évalué par le labo).
- Variantes aveugles a-hist64x3/x4-w8 meilleures que la méthode figée aux rendements élevés,
  mais choisies sur les mêmes états : à juger sur des données neuves ; `o-hist` n'est pas une
  borne haute.

## 10. Propositions pour l'ADR 0012 (texte proposé, l'ADR n'est pas modifié)

> **Précisions du lot « hauts rendements » (proposition).** Codes FF1 3 à 6 (2/3 et 3/4 à
> m = 6, 4/5 à m = 7, 5/6 à m = 8) ajoutés comme EXPÉRIMENTAUX, refusés par le récepteur du
> produit tant que cet ADR ne les décide pas. REJEU aveugle coset de la rafale du soir (3840 ×
> 2160, 1,047 px capteur par px écran, sur support, HDR coupé, 285 états de tenue 8, 160 de
> tenue 6), converti en NET par CALCUL : au rendement 2/3, 1 196,7 Kio/s à ε = 10 %, borne basse
> par états 1 180,7 ; tenue 6 au rendement 3/4 : 1 788,1 [1 746,2]. Transport sur ce motif de
> pertes (L4) : NOT RUN.
> - **Réglage par défaut** : R (1/2, id 1) à la place de S ? Condition de D7 (≤ 3 % de pertes
>   aveugles sur ≥ 100 états, séance A) : remplie sur A-r2 (1 / 9 834, 149 états, séance A) et
>   sur la rafale du soir (0 / 18 810, 285 états, sur support, hors séance A) ; **non remplie** sur
>   A-r1-main2 (séance A, tenue à la main, 42,8 % d'images perdues à l'écriture : 12,2 % de blocs
>   perdus en comptant les 24 états affichés jamais vus). Exclure ou non la tenue à la main est un
>   choix laissé à l'orchestrateur ; S reste le repli (cadrage inconnu).
> - **Réglage « 1 Mio/s »** : id 3 (2/3, m = 6), tenue 8, ε = 10 %, M = 20, 3840 × 2160 ; il
>   demande d'abord de DÉCIDER l'id 3 dans cet ADR (D4), puis de le valider en séance B sur trame
>   FF1 réelle et par la simulation du lot L4. 3/4 (id 4) et la tenue 6 restent des leviers
>   mesurés une fois, non retenus par défaut.
> - **Tenue** : 8 par défaut ; tenue 6 à rejouer sur ≥ 500 états avant toute adoption.
> - **Consigne de cadrage** : ≥ 1,0 px capteur par px écran mesuré sur la HAUTEUR, téléphone sur
>   support (la tenue à la main a perdu 11 à 53 % des états), HDR coupé ; contrôle à
>   l'acquisition : aucune image entièrement impure sur 2 s (sinon décaler la phase, par exemple
>   en prolongeant un état d'un rafraîchissement, ou changer de tenue). Le lien entre images
>   impures et phase est établi par CALCUL sur une rafale (`phase.py`) ; le remède n'est pas testé.
> - **ε** : 10 % par défaut pour 1/2 à 2/3 ; pertes aveugles mesurées : 0 à 0,006 % (soir), 0,01
>   à 1,87 % (A-r2, ε_D5 jusqu'à 5,9 %), 12,2 % sur A-r1-main2 (non couvert : pertes de
>   couverture) ; à redimensionner par la table D5 étendue (m = 6 à 8, `d5_table.csv`) sur les
>   pertes aveugles de la séance B, puis par L4.

## 11. Validation (TEST)

Sur l'arbre final (passage du correcteur, 20 h ; machine chargée) :

- `cargo fmt -p vq-fast -p vq-softfec -- --check` : propre ; `cargo clippy --workspace
  --all-targets --offline -- -D warnings` : aucun avertissement.
- `cargo test --workspace --offline --no-fail-fast` (19 h 54 – 20 h 02) : **621 réussis, 0 échec,
  17 ignorés** (référence 616 / 0 / 17 ; +5 : `ff1_high_rate_codes_and_their_alignment_constraints`,
  `ff1_high_rate_codes_match_the_lab`, `ff1_high_rate_codes_hold_the_threshold_of_their_rate`,
  `ff1_4_5_code_holds_its_own_float_threshold_self_referenced`,
  `unknown_code_id_in_a_valid_banner_is_refused` ; les tests existants étendus aux codes 3 à 6 et
  au refus par défaut).
- Outils hors workspace (`--release --offline`, `.target/ff1-labreplay`, `Cargo.lock` du labo
  copié puis supprimé) : `ff1-labreplay` 2 tests réussis, `softfec-labref` 0 test ; avertissements
  `clippy` préexistants non touchés (deux dans `labreplay/src/ff1.rs`, lot L3 ; un dans
  `labref/src/main.rs`, commande `speed`). `labreplay/src/main.rs` : lignes du lot formatées à la
  main au style `rustfmt` (l'outil hors workspace n'est pas couvert par `cargo fmt -p` ; un
  `rustfmt` du fichier entier toucherait du code ancien, `mod oracle`).
- Non-régression A-d1 relancée avec le binaire final : 2 142 / 2 142 lignes identiques ; chaîne
  produit des codes 0 à 2 identique à `ad1_ff1_chain.csv`.
- Fins de ligne : fichiers touchés et créés en LF (scripts Python : sortie standard forcée en LF ;
  la première version des pièces avait six CSV en CRLF) ; `git diff --stat` et
  `--ignore-cr-at-eol` concordent. Rien n'est écrit dans `research/lab/`, dans les dossiers de séance ni
  dans l'ADR.

## 12. Pièces et commandes

Pièces (`research/reports/data/ff1_hauts_rendements/`) : voir README. Commandes principales :

```text
labref vectors-ff1-hr crates/softfec/tests/vectors/lab_ldpc_ff1_hr_vectors.txt
cargo test -p vq-softfec --test int_vectors -- --ignored regenerate     (lignes ajoutées à la fin)
cargo test -p vq-fast --test ff1_golden -- --ignored regenerate         (réglages ajoutés à la fin)
softfec_bench ff1 --ids 3,4,5,6 --out DIR ; softfec_bench ff1 --ids 3,6 --blocks 2000,50000 --out DIR
ff1_bench ideal --states 200 --only M,c,K        (M = 20, 12 ; c = 2, 3 ; K = 3 à 6)
ff1-labreplay run --capture … --campaign research/lab/campaigns/seance1/profil_rapide_ecranA.json --lab …
   --conds 1 --calibs a-hist64x2-w8,a-hist64x4-w8,a-hist64x3-w8,o-hist --decoders entier_lot16
   --combines moyenne --split-visits --out DIR
ff1-labreplay run … --conds 1 --calibs a-hist64x2-w8 --decoders entier_lot16
   --combines meilleure,moyenne --split-visits --no-lab-compare --out DIR      (contrôle apparié)
ff1-labreplay run … --conds 1 --calibs a-hist64x2-w8 --decoders entier_lot16
   --combines moyenne --no-lab-compare --out DIR                               (visites réunies)
python -I -X utf8 net_rates.py d5|codes|table|xval|states|obs|chain --repo . --name … --lab <étape> --replay DIR…
python -I -X utf8 apparie.py combines|visites DIR DIR ; python -I -X utf8 phase.py <étape>
```

## 13. Relecture adverse : ce qui a changé

- Format : les codes 3 à 6 ne sont plus admis par le produit (table séparée, `Ff1CodeSet`) ; le
  test d'origine qui refuse le code 3 est rétabli.
- NET : couverture par la règle D5 (au lieu de p/(1 − p) + 1 point) ; borne basse à la convention
  de `STATUS.md` (la précédente, ε = 1 % sans division par q, dépassait le ponctuel et n'était pas
  une borne basse) ; verdicts de couverture et validation croisée refaits : la tenue 6 au 5/6
  (2ᵉ → 1ʳᵉ moitié) n'est plus couverte ; le 4/5 à ε = 7,5 % choisi sur A-r1-main2 ne l'aurait pas
  été (D5 demande 9,2 %) ; les bornes basses du 2/3 sur A-r2 et des 4/5 et 5/6 ne sont pas
  couvertes par ε = 10 %.
- Wording : « garanti » et « sait tirer » retirés ; étiquette « REJEU + CALCUL » ; L4 NOT RUN.
- Images impures : indices corrigés, analyse de phase sur les journaux (CALCUL) au lieu d'une
  hypothèse énoncée comme un fait ; « de qualité moindre » restreint à la queue.
- Moyenne contre meilleure image : mesuré par un rejeu apparié ; la phrase non établie est retirée.
- Visites séparées : effet mesuré par un rejeu de contrôle sans l'option (§4.6).
- Boucle idéale des codes 3 à 6 aux quatre réglages M × c (au lieu de M = 20, c = 2 seulement).
- Coût de décodage : « majorant » remplacé par « estimation », point mesuré le plus défavorable.
- Outil et banc : avertissements sur les restrictions qui vident une sortie ; `--ids` strict ;
  lignes neuves de l'outil de rejeu au style `rustfmt` ; tests de table sans terme tautologique ;
  test 4/5 renommé auto-référencé ; en-tête des vecteurs HR corrigé ; pièces en LF.
