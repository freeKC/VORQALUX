# ADR 0011 : FEC souple par blocs (codes LDPC du labo, décodeur entier reproductible, brouillage et CRC32C par bloc)

Date : 2026-12-03 ; Statut : accepté pour la crate `vq-softfec` (`crates/softfec`), qui n'est
branchée nulle part. Le profil rapide qui l'utilisera (modulation, rendement, longueur,
correspondance avec l'image) reste à décider après les mesures physiques.

Révision du même jour, après deux relectures adverses : voies inactives d'un lot rendues « non
convergées », entrée des vecteurs figés du décodeur entier figée (σ en bits), vecteurs du labo
étendus aux mots de code non nuls, seuils interpolés avec IC, plancher entier / flottant mesuré
(il n'est pas nul), mots faux à syndrome nul trouvés aussi en 16 128 bits, bornes d'intégrité
par point, marges du test de seuil revues et mesurées, débit présenté dans les deux régimes de
charge. Les affirmations corrigées sont signalées dans le texte.

## Contexte

P0 (cellules binaires, RS(96,60) en décision dure) est la référence fonctionnelle, validée sur
matériel à ≈ 12–15 Kio/s utiles ; les objectifs sont 100, puis 500, puis 1 024 Kio/s utiles.
Le labo (`research/lab/`) a évalué des codes à décision souple. Tous ses chiffres sont SYNTHÉTIQUES
(canal BI-AWGN ou BSC tiré par le programme) ou de SIMULATION (canal `vq-sim`) ; **aucun n'est
une mesure physique** :

- SYNTHÉTIQUE (`research/lab/docs/CODES.md` §4.1, seuils revalidés à BLER 1 %) : RS(255,k) en décision
  dure est à 3,3–8,4 dB de la limite de Shannon à entrée binaire ; les LDPC IRA du labo à
  0,60–1,72 dB en 16 128 bits et 1,05–2,16 dB en 2 016 bits. Sur le même canal binaire
  symétrique, RS(255,191) supporte p = 1,09 %, LDPC(16128,12096) p = 2,54 %.
- SIMULATION (CODES.md §6.4–6.5, jeu de validation, 2560 × 1440) : avec le meilleur LDPC au lieu
  de RS(255,191) dur, `bin-c2` passe de 1,9 à 567,8 [410,0 ; 568,1] Kio/s utiles, `pam8-c4` de 0
  à 418,4, `p0-c1` de 0 à 451,5. Aucune condition simulée n'atteint 1 024 Kio/s à cette résolution.
- Exigences du labo pour le futur transport (CODES.md §9) : brouillage de chaque mot par une
  suite pseudo-aléatoire connue du récepteur (sans lui, l'estimation du labo peut se tromper de
  presque 100 points de BLER sur un canal asymétrique) ; contrôle d'intégrité par bloc (les LDPC
  courts convergent parfois vers un AUTRE mot de code) ; identité de bloc ; un code par classe
  pour tous les récepteurs ; étalonnage aveugle des LLR.
- Défaut constaté par le labo pendant sa mise au point : 242 blocs entièrement effacés comptés
  « décodés » (un LLR nul décidé « 0 » donnait le mot nul).
- Le coût de décodage LDPC sur le téléphone n'a jamais été mesuré (NOT RUN) ; le décodeur du
  labo est scalaire en `f32`.

Quelle que soit la modulation retenue après les mesures physiques, le profil rapide aura besoin
d'un code à décision souple dans le PRODUIT, testé et reproductible : c'est l'objet de cet ADR.

## Décision

1. **Crate `vq-softfec`**, autonome (dépend de `vq-wire` pour le seul CRC32C, et de `thiserror`),
   membre du workspace, **non branchée** : rien ne change dans `vq-wire`, `vq-phy`, `vq-rx`,
   `vq-ffi` ni les applications ; P0 est intact.
2. **Mêmes codes que le labo, bit à bit.** `LdpcCode::standard(n, num, den)` recopie la
   construction IRA du labo (SplitMix64, graine canonique, profils et α par défaut) pour
   n ∈ {2 016, 16 128} et les rendements 1/4, 1/3, 1/2, 2/3, 3/4, 5/6. Preuve :
   `tests/vectors/lab_ldpc_vectors.txt`, PRODUIT PAR LE CODE DU LABO (crate d'essai
   `crates/softfec/labref/`, qui dépend de `vq-lab-core` par chemin sans rien modifier dans
   `research/lab/`) : empreinte SHA-256 de la liste d'arêtes de H des 12 codes, 24 mots de code, 36
   décodages du `MinSum` du labo sur le mot nul et 36 sur des mots de code NON nuls dont les LLR
   portent des valeurs injectées (NaN, ± inf, ± 0, ± 1e30, 1e-30) : convergence, itérations,
   empreinte des décisions ; vérifiés par `tests/lab_conformance.rs`. Seul ajout : `ira` refuse un degré de colonne > 200 (borne du
   décodeur entier ; degré maximal des codes standard : 10).
3. **Deux décodeurs.** (a) `FloatMinSum`, référence `f32`, copie du `MinSum` du labo : mêmes
   décisions et mêmes itérations sur les mêmes LLR (72/72 vecteurs du labo). (b) `IntMinSum`,
   décodeur du PRODUIT : LLR d'entrée `i8` à l'échelle `LLR_SCALE` = 8 pas par népère (saturation
   à ± 127, `−128` lu `−127` pour garder la plage symétrique), messages ligne → colonne `i8`,
   a posteriori `i16`, min-somme normalisé par couches (`R = min(127, (α₈·min + 128) >> 8)`,
   α₈ = 230 jusqu'au rendement 1/2, 205 au-delà, soit les α 0,9 / 0,8 du labo), 50 itérations au
   plus, arrêt dès que le syndrome est nul en fin d'itération, égalité décidée « 1 ». Aucun
   flottant dans la boucle.
   - **Reproductibilité** : uniquement des opérations entières dont Rust définit exactement le
     résultat, sans débordement possible (`|L| ≤ 127·(1 + degré) < 32 767`), ordre de parcours
     fixé, ni table de hachage ni fil ni flottant ; la vectorisation d'opérations entières
     élément par élément ne change pas le résultat. Décisions, itérations et a posteriori sont
     donc identiques bit à bit sur x86_64 et arm64. `tests/int_vectors.rs` fige 39 cas
     (entrée → issue, empreintes des décisions et des a posteriori) ; l'ENTRÉE est figée elle
     aussi (σ en bits `f64` et graine dans chaque ligne) : la vérification ne fait appel à
     aucune fonction de la libm de la plateforme, et elle distingue une différence d'ENTRÉE
     (LLR reconstruits) d'une différence de SORTIE du décodeur. Les vecteurs produits en
     profil de test (opt-level 1) sont reproduits à l'identique par le binaire optimisé et
     vectorisé (`softfec_bench selftest`, x86_64). Sur arm64 : NOT RUN (commande ci-dessous).
   - **Lots** : le cœur traite `W` blocs côte à côte (« voies », mêmes indices de colonnes, donc
     aucun accès indirect par voie) en opérations sur `[i16; W]` que LLVM vectorise (SSE2, NEON)
     sans `unsafe` ni intrinsèque. `IntMinSum::decode` est ce cœur à `W = 1`,
     `IntMinSum::decode_batch` à `W = 16` par défaut (8 disponible) ; une voie convergée est
     gelée, et chaque voie donne exactement le résultat du décodage seul (tests). Une voie sans
     bloc (lot partiel) rend toujours « non convergé, 0 itération » (test). Mémoire de
     travail réutilisable, dimensionnée par le code seulement (aucune allocation par bloc).
4. **Bloc complet (`BlockCodec`)**, format normatif de la crate :
   - information (`k` bits) = charge utile de longueur FIXE `k/8 − 4` octets + CRC32C de la
     charge (gros-boutiste, même CRC que les paquets V1), octets MSB d'abord ;
   - encodage IRA systématique, puis brouillage `t_i = c_i ⊕ s_i` par la suite
     `s_i = (mix64(key + (⌊i/64⌋+1)·G) >> (i mod 64)) & 1`, `key = mix64(scramble_seed ^
     0x5346_4543_5343_5231)` : un contenu constant ne donne pas un motif constant (test) ;
     l'émetteur DOIT donner une graine différente à chaque bloc ;
   - décodage : LLR `i8` des bits ÉMIS → débrouillage → décodeur entier ; la charge utile n'est
     rendue que si le syndrome est nul ET le CRC juste. Erreurs distinctes : `InvalidLength`,
     `Erased` (tous les LLR nuls, refusé avant décodage), `NotConverged`, `CrcMismatch` (syndrome
     nul sur un mot faux) ; aucune panique sur une longueur fausse (tests). Ni le mot
     d'information tout à 0 ni le tout à 1 n'a un CRC juste, pour chaque capacité (test).
   - Décodage par lots `decode_batch_into` (16 blocs) : mêmes issues que bloc par bloc.
5. **Capacité utile d'un bloc** (octets, CALCUL `k/8 − 4`) :

   | n | 1/4 | 1/3 | 1/2 | 2/3 | 3/4 | 5/6 |
   |---|---|---|---|---|---|---|
   | 2 016 | 59 | 80 | 122 | 164 | 185 | 206 |
   | 16 128 | 500 | 668 | 1 004 | 1 340 | 1 508 | 1 676 |

   Le CRC coûte 4 octets par bloc : 6,3 % de l'information de LDPC(2016,504), 0,24 % de
   LDPC(16128,13440) (CALCUL).

## Preuves

Banc : `cargo run --release -p vq-softfec --example softfec_bench -- <commande> --out DIR`
(CSV dans `DIR` ; commandes `speed`, `threshold`, `grid`, `floor`, `integrity`, `degenerate`,
`tune`, `selftest`). Sorties de référence de cette décision : `D:/dev/VORQALUX/work/softfec/runs/`
(hors dépôt ; `final/` pour la première version, `revue/` et `speed_charge1/` pour la révision).
Tous les taux d'erreur ci-dessous sont SYNTHÉTIQUES (BI-AWGN simulé), sur des graines de mesure
distinctes de la graine qui a servi à choisir `LLR_SCALE` (`tune`).

### Seuils à BLER 1 % (SYNTHÉTIQUE)

Deux mesures complémentaires. Écart = distance à la limite de Shannon à entrée binaire, en dB
d'Es/N0 ; « labo » = écart revalidé publié dans CODES.md §4.1 pour le décodeur du labo (autre
générateur de bruit, autres graines).

- **Passage à 1 % interpolé** (`softfec_bench grid`, après la revue adverse) : les deux
  décodeurs sur les MÊMES blocs (30 000 par point en 2 016 bits, 4 000 en 16 128) en 9 points
  espacés de 0,05 dB autour du seuil du labo ; passage à 1 % interpolé (log du BLER linéaire en
  dB) ; IC à 95 % par bootstrap APPARIÉ (1 000 rééchantillonnages des blocs, le même pour les deux
  décodeurs), ce qui donne aussi la perte de l'entier comme différence appariée.
- **σ sûr revalidé** (`softfec_bench threshold`, méthode du labo) : dichotomie à nombres
  aléatoires communs (4 000 / 1 000 blocs par point), revalidation à bruit indépendant avec 4 ×
  plus de blocs et recul par pas de 0,5 % en σ (≈ 0,044 dB) jusqu'à BLER ≤ 1 %. C'est un σ SÛR
  (BLER ≤ 1 % vérifié), plus pessimiste que le point à 1 % d'au plus un pas : ses écarts de
  « perte » (−0,025 à +0,047 dB dans la première version de cet ADR) étaient surtout des artefacts
  de ce pas de 0,044 dB, comme l'a relevé la revue.

| Code | écart flottant interpolé [IC 95 %] (dB) | écart entier interpolé [IC 95 %] (dB) | perte de l'entier, appariée [IC 95 %] (dB) | σ sûr revalidé flottant / entier (dB) | labo (dB) |
|---|---|---|---|---|---|
| LDPC(2016,504) | 2,169 [2,156 ; 2,182] | 2,168 [2,156 ; 2,178] | −0,001 [−0,008 ; +0,006] | 2,19 / 2,17 | 2,16 |
| LDPC(2016,672) | 1,773 [1,761 ; 1,784] | 1,772 [1,759 ; 1,784] | −0,001 [−0,006 ; +0,004] | 1,83 / 1,80 | 1,80 |
| LDPC(2016,1008) | 1,463 [1,447 ; 1,479] | 1,467 [1,452 ; 1,482] | +0,004 [−0,002 ; +0,011] | 1,48 / 1,47 | 1,45 |
| LDPC(2016,1344) | 1,178 [1,166 ; 1,192] | 1,179 [1,167 ; 1,193] | +0,001 [−0,003 ; +0,005] | 1,17 / 1,22 | 1,19 |
| LDPC(2016,1512) | 1,113 [1,100 ; 1,125] | 1,115 [1,103 ; 1,127] | +0,002 [−0,001 ; +0,006] | 1,15 / 1,15 | 1,12 |
| LDPC(2016,1680) | 1,017 [1,004 ; 1,031] | 1,019 [1,009 ; 1,030] | +0,002 [−0,004 ; +0,007] | 1,05 / 1,05 | 1,05 |
| LDPC(16128,4032) | 1,724 [1,710 ; 1,736] | 1,724 [1,709 ; 1,740] | −0,000 [−0,009 ; +0,010] | 1,76 / 1,76 | 1,72 |
| LDPC(16128,5376) | 1,309 [1,295 ; 1,322] | 1,305 [1,292 ; 1,319] | −0,004 [−0,009 ; +0,002] | 1,34 / 1,34 | 1,35 |
| LDPC(16128,8064) | 0,884 [0,872 ; 0,894] | 0,887 [0,876 ; 0,895] | +0,003 [−0,003 ; +0,009] | 0,89 / 0,89 | 0,88 |
| LDPC(16128,10752) | 0,662 [0,652 ; 0,673] | 0,667 [0,658 ; 0,677] | +0,005 [+0,000 ; +0,011] | 0,67 / 0,67 | 0,71 |
| LDPC(16128,12096) | 0,638 [0,629 ; 0,648] | 0,642 [0,631 ; 0,653] | +0,004 [−0,002 ; +0,010] | 0,64 / 0,64 | 0,65 |
| LDPC(16128,13440) | 0,560 [0,550 ; 0,571] | 0,559 [0,548 ; 0,569] | −0,001 [−0,005 ; +0,003] | 0,57 / 0,57 | 0,60 |

Lecture : **à BLER 1 %**, la perte du décodeur entier est comprise entre −0,004 et +0,005 dB,
toutes les bornes d'IC à moins de 0,011 dB : objectif ≤ 0,2 dB atteint À CE BLER. Les écarts du
flottant interpolés diffèrent de ceux publiés par le labo de −0,048 à +0,013 dB, le plus souvent
du côté optimiste, ce qui est attendu : le labo publie un σ sûr, plus pessimiste que le point à
1 % d'au plus un pas de 0,044 dB (autre générateur de bruit, autres graines). Mais la
perte n'est PAS nulle à tous les BLER : voir le plancher ci-dessous.

### Plancher : entier contre flottant aux faibles BLER (SYNTHÉTIQUE)

`softfec_bench floor` : les deux décodeurs sur les MÊMES blocs, à +0,5 et +1 dB du seuil du
labo, 200 000 blocs par point en 2 016 bits et 50 000 en 16 128 bits ; test exact de McNemar
sur les paires discordantes. Extrait :

| Code | point | échecs flottant / entier | discordants (flottant seul / entier seul) | McNemar p |
|---|---|---|---|---|
| LDPC(16128,4032) | +0,5 dB | 26 / 45 | 0 / 19 | < 0,001 |
| LDPC(16128,4032) | +1 dB | 11 / 16 | 0 / 5 | 0,062 |
| LDPC(16128,8064) | +1 dB | 1 / 7 | 0 / 6 | 0,031 |
| LDPC(2016,1008) | +1 dB | 19 / 33 | 1 / 15 | 0,001 |
| LDPC(2016,672) | +0,5 dB | 31 / 42 | 5 / 16 | 0,027 |

Sur les 24 points (`runs/revue/floor2016.csv`, `floor16128.csv`) : en 2 016 bits, 585 échecs du
flottant contre 646 de l'entier (paires discordantes 30 / 91, test du signe p ≈ 2·10⁻⁸) ; en
16 128 bits, 57 contre 97 (discordantes 2 / 42, p ≈ 10⁻¹⁰). **Aux BLER de 10⁻⁵ à 10⁻³, le
décodeur entier fait environ 1,1 fois (2 016 bits) à 1,7 fois (16 128 bits) plus de blocs faux
que le flottant.** Exprimé en dB, c'est de l'ordre de 0,27 dB pour LDPC(16128,4032) à BLER ≈
5·10⁻⁴ (CALCUL : interpolation entre deux points à 45 et 16 échecs, très incertaine ; dans un
plancher, l'équivalent en dB a peu de sens). L'objectif « ≤ 0,2 dB » est donc atteint au seuil
à 1 % mais PAS dans le plancher de LDPC(16128,4032).

Pourquoi (TEST, crate de diagnostic hors dépôt `work/softfec/diag`, LDPC(16128,4032) à +0,5 dB,
mêmes 50 000 blocs) : la quantification et la saturation des LLR d'ENTRÉE n'y sont pour rien
(flottant sur entrées quantifiées à 8 pas par népère : 26 échecs ; bornées à ± 15,9 : 26) ; plus
d'itérations n'y font rien (entier à 100 itérations : 44). C'est surtout la saturation des
MESSAGES internes à ± 127 (± 15,9 népères) : une copie scalaire du décodeur entier reproduit les
45 échecs, et en tombe à 32 avec des messages bornés à 255 (même résultat à 511 et 4 095) ; les
6 restants tiennent à la résolution de 1/8 de népère. Correctif possible, NON fait ici (il
change le décodeur du produit, ses vecteurs figés et toutes les mesures) : messages `i16` bornés
à 255, ce qui double la mémoire des messages (arêtes × W octets de plus) et impose un degré de
colonne ≤ 128 pour garder `|L| < 32 767` ; son coût en débit est à mesurer.

### Intégrité (SYNTHÉTIQUE, vrais blocs : charges et graines pseudo-aléatoires, brouillage, CRC)

`softfec_bench integrity` (version revue) : 50 000 blocs par point en 2 016 bits à seuil du
labo −1 / −0,25 / 0 / +0,5 / +1 dB, et 20 000 en 16 128 bits à −0,25 / 0 / +0,5 / +1 dB (en
16 128 bits, le point −1 dB de la première version avait un BLER de 100 % : aucun bloc n'y
convergeait, il ne renseignait pas sur les mots faux ; il est retiré). Le poids d'un mot faux est
sa distance au mot émis. Tableau complet : `runs/revue/integrity.csv`.

| | blocs | BLER au seuil du labo | mots faux à syndrome nul, tous arrêtés par le CRC | poids observés | rendus faux |
|---|---|---|---|---|---|
| 2 016 bits (6 codes × 5 points) | 1 500 000 | 0,78 à 1,13 % | 316 (0 à 44 par point) | 4 à 48 | **0** |
| 16 128 bits (6 codes × 4 points) | 480 000 | 0,27 à 1,16 % | 9 : LDPC(16128,8064) 7 (poids 11 ×4, 13 ×2, 26), (16128,10752) 1 (poids 8), (16128,13440) 1 (poids 7) | 7 à 26 | **0** |

- **Les mots faux à syndrome nul existent aussi en 16 128 bits** (la première version de cet ADR
  affirmait le contraire sur la foi d'un point sans convergence ; la revue a trouvé le mot de
  poids 11 de LDPC(16128,8064), retrouvé ici en vrais blocs et dans `floor`). Ils sont plus rares
  qu'en 2 016 bits, où les codes de rendement élevé ont des mots de poids 4 (LDPC(2016,1680)) et
  5 (LDPC(2016,1512)) ; ils ne disparaissent pas quand le rapport signal/bruit monte : jusqu'à
  14 par 50 000 blocs à +0,5 dB et 4 à +1 dB en 2 016 bits ; dans `floor` (mot nul,
  200 000 blocs), 6 à 12 par 200 000 à +1 dB pour les rendements 1/3 à 5/6 (≈ 3 à 6·10⁻⁵ par
  bloc) ; en 16 128 bits, 1 à 2 par 50 000 à +0,5 dB pour LDPC(16128,8064).
- **Borne par point** du taux de blocs rendus faux (0 observé) : 6,0·10⁻⁵ (50 000 blocs) et
  1,5·10⁻⁴ (20 000 blocs), à 95 %. Les bornes regroupées (2,0·10⁻⁶ sur 1,5 M blocs en 2 016
  bits, 6,2·10⁻⁶ sur 480 000 en 16 128) dépendent du mélange de points et en particulier des
  blocs qui n'ont jamais convergé (pour eux le CRC n'est pas consulté) : elles ne valent que pour
  ce mélange.
- **Barrière du CRC, mesurée** : sur les mots faux à syndrome nul effectivement rencontrés, 0
  passe le CRC ; borne à 95 % de P(CRC juste | mot faux) : < 0,94 % sur 316 cas (2 016 bits),
  < 28 % sur 9 cas (16 128 bits), < 0,67 % en regroupant les 447 cas des deux campagnes (122 dans
  la première, autres graines). C'est tout ce que la mesure établit.
- **CALCUL** (non mesuré) : si le CRC32C se comporte comme un contrôle aléatoire de 32 bits sur
  ces mots faux, la probabilité de rendre une charge fausse est le taux de mots faux à syndrome nul
  × 2⁻³², soit au plus ≈ 8,8·10⁻⁴ × 2⁻³² ≈ 2·10⁻¹³ par bloc au pire point mesuré
  (LDPC(2016,1344) à −0,25 dB). L'hypothèse n'est pas démontrée pour ces motifs d'erreur de
  faible poids (distance de Hamming du CRC32C à ces longueurs non étudiée ici).
- Au seuil du labo, le BLER des vrais blocs brouillés (0,78 à 1,13 % en 2 016 bits, 0,27 à
  1,16 % en 16 128) est cohérent avec l'évaluation « mot nul » des seuils ci-dessus.

### Test de non-régression du seuil (`tests/threshold.rs`)

Marges revues après la revue adverse (qui avait montré qu'en 16 128 bits, avec 96 blocs, la
marge valait 1 bloc) : 2 016 bits, 400 blocs, au plus 8 blocs faux au point facile et 8 de plus
que le flottant au seuil ; 16 128 bits, 96 blocs, au plus 3 et 4. Robustesse et sensibilité
MESURÉES par le balayage ignoré `false_alarm_and_sensitivity` (SYNTHÉTIQUE, 300 graines
indépendantes, perte de l'entier simulée par un σ décalé sur le même bruit) :

| Code | fausses alarmes, décodeur correct | perte 0,1 dB détectée | perte 0,2 dB détectée | anciennes marges : fausses alarmes |
|---|---|---|---|---|
| LDPC(2016,1008) | 0 / 300 | 1 / 300 | 240 / 300 | 0 / 300 |
| LDPC(2016,1680) | 0 / 300 | 9 / 300 | 272 / 300 | 0 / 300 |
| LDPC(16128,4032) | 0 / 300 | 214 / 300 | 300 / 300 | 2 / 300 |
| LDPC(16128,10752) | 0 / 300 | 173 / 300 | 300 / 300 | 0 / 300 |

Fausses alarmes : 0 sur 300 par code (borne à 95 % : 1 %) ; l'ancienne marge échouait sur 2
tirages sur 300 pour LDPC(16128,4032) dans ce balayage (la revue en avait compté 9 sur 300 sur
ses propres graines). Le test détecte une perte de 0,2 dB (toujours en 16 128 bits, 80 à 91 % des
tirages en 2 016 bits) et ne détecte une perte de 0,1 dB qu'en 16 128 bits et une fois sur deux
ou trois : c'est un garde-fou contre un décodeur cassé ou dégradé de l'ordre de 0,2 dB, pas une
mesure fine (celle-ci se fait avec `softfec_bench grid`).

### Entrées dégénérées (TEST, `softfec_bench degenerate` et `tests/block.rs`)

Pour les 12 codes : LLR tous nuls → `Erased` ; tous saturés faux, tous à +127, tous à −128 →
`NotConverged` (50 itérations) ; tous saturés justes → charge exacte. Moitié effacée : rendue
exacte quand l'information restante suffit (une position sur deux effacée aux rendements 1/4 et
1/3 ; parité effacée aux rendements ≤ 1/2 ; information effacée seulement pour LDPC(2016,504)),
sinon `NotConverged` ; jamais une charge fausse.

### Débit de décodage (TEST, ce PC, 1 fil)

i9-13980HX, médiane de 5 passes après une passe de chauffe, un seul fil, LLR pré-calculés (la
quantification et le bruit ne sont pas comptés). Points : σ du seuil revalidé publié par le
labo, puis +1 dB et +3 dB d'Es/N0 ; 512 blocs de 2 016 bits ou 64 de 16 128 bits par passe (mot
nul ; mêmes blocs pour tous les décodeurs, mêmes itérations moyennes à ± 1 %). Les décodeurs
sont mesurés EN ALTERNANCE (une passe de chacun à tour de rôle) et le rapport au labo est
calculé PASSE PAR PASSE (médiane, minimum et maximum des 5 rapports appariés dans le temps).
Kio/s utiles = Mbit/s codés × charge utile du bloc / n × (1 − BLER).

**La charge de la machine change les rapports, pas seulement les valeurs absolues.** Sous une
charge de 100 %, l'alternance ne protège pas : les rapports du bloc seul sont biaisés vers le
bas de 25 à 40 % (constat de la revue adverse, confirmé ci-dessous). La première version de cet
ADR disait « ± 30 % d'une passe à l'autre ; seules les comparaisons entrelacées sont fiables » :
c'était faux, la dispersion réelle dépassait ± 30 % (par exemple 6,98 à 26,65 Mbit/s pour le
lot sur LDPC(16128,10752) à +1 dB) et les rapports eux-mêmes étaient biaisés.

Deux régimes, à +1 dB pour n = 16 128 (rapport au décodeur du labo ; entre crochets, minimum et
maximum des rapports passe par passe) :

| Code | entier, 1 bloc, machine chargée (cette mesure) | entier, 1 bloc, machine calme (revue) | lot 16, machine chargée (cette mesure) | lot 16, machine calme (revue) |
|---|---|---|---|---|
| LDPC(16128,4032) | 1,41 [1,19 ; 1,67] | 2,05 [1,79 ; 2,61] | 4,08 [3,17 ; 4,78] | 4,61 |
| LDPC(16128,5376) | 1,53 [1,42 ; 1,90] | 2,21 | 6,46 [3,76 ; 7,67] | 6,23 |
| LDPC(16128,8064) | 2,35 [1,82 ; 3,35] | 2,94 [2,79 ; 3,02] | 8,00 [7,53 ; 11,93] | 7,67 |
| LDPC(16128,10752) | 2,01 [1,57 ; 2,51] | 3,05 [2,96 ; 3,15] | 6,15 [4,02 ; 7,60] | 7,86 |
| LDPC(16128,12096) | 1,54 [1,40 ; 2,68] | 2,64 | 7,59 [5,08 ; 8,80] | 6,90 |
| LDPC(16128,13440) | 1,79 [1,32 ; 2,43] | 2,46 | 4,46 [3,63 ; 7,34] | 6,53 |

- « Machine chargée » : TEST de cette révision (`labref speed`, `runs/speed_charge1/`), charge
  relevée toutes les 20 s pendant toute la mesure : 97 à 100 % la plupart du temps, trois
  relevés à 49–73 % ; débit absolu du labo à +1 dB : 1,87 à 4,35 Mbit/s codés selon le code.
- « Machine calme » : TEST de la revue adverse sur la même machine (charge 10 à 26 %, mêmes
  LLR, même σ, médiane de 5 passes, sa propre crate d'essai) ; je n'ai pas pu obtenir de
  période calme pour la refaire moi-même (charge relevée 94 à 100 % par d'autres agents pendant
  toute cette révision) : ces chiffres sont les siens, reproduits tels quels.
- n = 2 016, machine chargée, +1 dB : entier seul / labo 1,09 à 1,76 ; lot 16 / labo 4,6 à 6,2.

Objectif « décodeur entier au moins 3 fois plus rapide que le labo à +1 dB pour n = 16 128 » :
**atteint en décodage par lots** dans les deux régimes (× 4,1 à × 8,0 chargée, × 4,6 à × 7,9
calme) ; **pour un bloc seul, non atteint** : × 2,0 à × 3,1 sur machine calme (atteint de
justesse pour le rendement 2/3 seulement, × 3,05, et presque pour 1/2, × 2,94), × 1,4 à × 2,4
sur machine chargée. Le flottant de la crate a le débit du labo (rapport médian 0,95 à 1,05,
même code), ce qui valide la comparaison.

Où part le temps du bloc seul (analyse de l'assembleur et des compteurs du banc, pas de
profileur disponible sur ce poste) : à +1 dB, LDPC(16128,8064) fait ≈ 7,5 itérations de 54 431
arêtes, soit ≈ 11 ns par arête et par itération (première campagne, machine chargée ; ≈ 9,5 ns
dans celle-ci, 4,24 Mbit/s, CALCUL). Chaque arête suit une
chaîne de dépendances (lecture indirecte de `L[c]`, soustraction, mise à jour min1 / min2 /
indice, puis écriture indirecte) qu'aucune instruction vectorielle ne peut traiter sans
« gather » ; le contrôle du syndrome ajoute une passe en fin d'itération. Ce qui resterait à
faire pour un bloc seul : une structure quasi-cyclique (QC-LDPC) qui rend contiguës les colonnes
de lignes voisines et permet de vectoriser À L'INTÉRIEUR d'un bloc (codes différents de ceux du
labo, donc à réévaluer), ou des intrinsèques SIMD (interdits par le lint `unsafe_code`). Le
récepteur ayant de nombreux blocs par image, le chemin retenu pour le débit est le lot :
`BlockCodec::decode_batch_into`.

Bloc complet (banc de la crate, `softfec_bench speed`, débrouillage et CRC compris, machine
chargée, `runs/speed_charge1/speed.csv`) : `bloc_lot16` à +1 dB donne 8,6 à 55 Mbit/s codés
selon le code, soit pour n = 16 128 : 678 (1/4), 952 (1/3), 523 (1/2), 1 479 (2/3), 1 315 (3/4),
1 750 (5/6) Kio/s utiles par fil. Ces valeurs absolues sont peu fiables : l'ordre même des codes
change d'une campagne à l'autre (la première version donnait 337, 589, 892, 1 514, 2 010 et
2 340 Kio/s, sous une charge comparable ; LDPC(16128,8064) varie ici de 6,2 à 17,5 Mbit/s d'une
passe à l'autre). Lot de 8 : 0,5 à 1,0 fois le lot de 16 sur ce PC. Le téléphone n'est pas
mesuré (NOT RUN).

## Ce qui n'est PAS décidé (attend les mesures physiques)

- **Modulation** (binaire, PAM, Haar P1) et donc le nombre de bits par cellule et le modèle de
  LLR : le verdict du labo est « non tranché » en simulation.
- **Rendement et longueur retenus** : 2 016 bits (moins de latence, mémoire de lot plus petite ;
  mots faux à syndrome nul plus fréquents, de poids descendant jusqu'à 4, tous arrêtés par le
  CRC) contre
  16 128 bits (0,4 à 0,5 dB de mieux ; mots faux plus rares mais présents, poids 7 à 26) ; le
  choix dépend du BLER réel, de la place dans l'image et du PLANCHER d'erreur (taux de mots faux
  à syndrome nul, plancher un peu plus haut du décodeur entier), à mesurer au BLER visé.
- **Correspondance blocs ↔ cellules de l'image** (bits de fin d'état perdus, blocs par état ou
  à cheval sur plusieurs états) et **entrelacement** (le labo montre en simulation un gain de la
  permutation par état, et une perte pour Haar si les étages sont mélangés).
- **Étalonnage des LLR sur le téléphone** : modèle, échelle effective, étalonnage aveugle par
  pilotes ou décision rétroactive (CODES.md §9.5) ; `LLR_SCALE` n'a été choisi que sur BI-AWGN.
- **Format des paquets au-dessus** : symboles RaptorQ de 256 octets dans la charge utile
  (par exemple 6 symboles et 140 octets d'en-tête par bloc LDPC(16128,13440), CALCUL), identité
  du bloc (CODES.md §9.3 : dans l'en-tête, ou par la graine de brouillage dérivée de l'identité,
  ce qui fait rejeter un bloc lu avec une mauvaise identité : débrouillé avec la mauvaise suite,
  le mot ressemble à du bruit et le décodeur ne converge pas, `NotConverged` pour 5 graines
  fausses × 4 codes dans `tests/block.rs` (TEST), le CRC n'étant qu'un dernier recours),
  dérivation de la graine.
- **Un code par classe pour tous les récepteurs** (CODES.md §9.4).
- **Largeur de lot et nombre de fils sur le téléphone** (16 voies occupent ≈ 1,6 Mio pour
  LDPC(16128,8064) ; le cache L2 des cœurs du S24+ est plus petit que celui de ce PC).

## Conséquences

- Coût de décodage sur le téléphone : **NOT RUN**. Le binaire arm64 de l'exemple est construit
  (`cargo ndk -t arm64-v8a --platform 26 build --release --offline -p vq-softfec --example
  softfec_bench`, `CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/softfec-android`) ; à pousser plus
  tard avec `adb push …/aarch64-linux-android/release/examples/softfec_bench
  /data/local/tmp/` puis `adb shell 'cd /data/local/tmp && chmod +x softfec_bench &&
  ./softfec_bench selftest && ./softfec_bench speed --out sf --passes 5'`. `selftest` vérifie
  sur arm64 les 39 vecteurs figés du décodeur entier.
- Unidirectionnalité inchangée : aucun canal de retour, rien n'est négocié ; le récepteur
  rejette seul ce qu'il ne sait pas décoder.
- La crate ne fait aucune E/S, n'utilise ni `unsafe` ni dépendance nouvelle ; le décodeur
  flottant reste une référence de test, pas un chemin produit.
- Le décodeur du labo (`vq-lab-core`) n'est pas remplacé : le labo garde son évaluation ; la
  conformité est vérifiée par vecteurs.

## Alternatives écartées

- **RS(255,k) en décision dure (prolongement de P0)** : 3,3 à 8,4 dB de la limite (labo,
  SYNTHÉTIQUE) ; c'est l'écart qui interdit les cellules denses.
- **RS à effacements guidés par la fiabilité** : évalué par le labo (SIMULATION) ; il récupère
  une partie de l'écart (`bin-c2` 2560 × 1440 : 328 Kio/s contre 270 en RS dur et 568 en LDPC)
  mais reste loin du LDPC et suppose lui aussi un CRC par bloc.
- **Turbo-codes** : NON évalués (ni par le labo ni ici). Performances comparables aux LDPC aux
  longueurs visées, mais décodage BCJR séquentiel moins propice à la vectorisation par lots ;
  aucune donnée pour les départager.
- **Codes polaires (décodage SCL + CRC)** : NON évalués. Intéressants pour les blocs courts ;
  coût du décodage par liste non mesuré.
- **LDPC normalisés (5G NR BG1/BG2, DVB-S2)** : NON évalués. Profils optimisés par évolution de
  densité et structure quasi-cyclique, probablement meilleurs de quelques dixièmes de dB aux
  rendements 1/4 et 1/3 et plus faciles à paralléliser au sein d'un bloc ; ils demanderaient des
  tables volumineuses et une nouvelle évaluation par le labo. La priorité était de reprendre
  EXACTEMENT ce que le labo a mesuré ; une famille QC-LDPC reste une piste (CODES.md §8, point 6).
- **Décodeur flottant en production** : les opérations `f32` de base sont elles aussi
  déterministes, mais le décodeur entier occupe deux à quatre fois moins de mémoire et se
  vectorise par lots ; il ne perd rien de mesurable au seuil à 1 %, mais son plancher est un peu
  plus haut (1,1 à 1,7 fois plus de blocs faux aux BLER de 10⁻⁵ à 10⁻³, section Plancher) :
  à revoir avec les messages `i16` si le BLER visé est dans le plancher.
- **Arrêt au syndrome nul au milieu d'une itération** (syndrome tenu à jour à chaque
  changement de signe) : essayé dans une première version, abandonné ; il économise en moyenne
  une demi-itération, mais il faudrait tenir un syndrome par voie à chaque arête pour que les
  lots donnent le même résultat que le décodage seul. L'arrêt en fin d'itération est celui du
  labo.
