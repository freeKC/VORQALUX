# VORQALUX Optical Lab : évaluation hors ligne des codes à décision souple

Ce document décrit `vqlab codes` (rejeu du **codage** sur des captures existantes) et
`vqlab codes-bench` (banc synthétique des mêmes codes), leurs hypothèses, leurs limites, et les
premiers résultats, tous obtenus **en simulation**.

> État au 2026-12-03 : **aucune mesure physique** n'a été faite par le labo. Les chiffres du §4
> sont SYNTHÉTIQUES (canaux BI-AWGN et BSC tirés par le programme, vérité exacte) ; ceux des §5
> et §6 viennent de `vqlab simulate` (canal `vq-sim`, luminance seule). Ils valident la chaîne et
> ordonnent les hypothèses ; ils ne disent rien du matériel réel. Ce qui n'a pas été exécuté est
> marqué NOT RUN.
>
> Révision après relecture adverse (2026-12-03) : intervalles conservateurs par états et jeu de
> validation indépendant (§2.7, §6.5), témoin d'empaquetage `suite3` pour l'entrelacement (§2.6,
> §6.3), information à la résolution de la GMI (§2.4), seuils revalidés à bruit indépendant
> (§4.1), coût en fils par rendement (§4.2), brouillage érigé en exigence (§2.1, §7), mémoire et
> lots (§7). Tous les chiffres des §4 à §6 ont été régénérés avec le binaire corrigé.
>
> Ajouts du 2026-12-03 (verdict multi-récepteurs) : résultats par flux `codes_states.csv` (§3),
> intervalle conservateur par états partagé avec `vqlab analyze` (`analyze::states_wilson95`,
> §2.7), `binary_mix` codé évalué par classe (test `binary_mix_coded_classes_and_per_state_rows`)
> et exigences pour le futur transport (§9). Les chiffres des §4 à §6 sont inchangés.
>
> Ajout du 2026-12-03 (3840 × 2160) : rejeu `vqlab codes` de l'étape A-d1 SIMULÉE (campagne de
> séance `seance1/modulations_ecranA.json`, écran A 3200 × 2000 à 120 Hz), jeu de sélection et
> deux jeux de validation indépendants (§10). Ce lot ne modifie les §1 à §9 que par deux renvois
> (§6.4, §8) ; le bloc `vqremote.sh codes` du §3 vient d'un autre lot (déchargement).
> Révision du §10 après relecture adverse (2026-12-03) : comparaison entre tailles refaite sur la
> MÊME émission (A-d5 et A-d6 simulées, §10.5), sensibilité des rendements intermédiaires à
> l'entrelacement et 3e jeu de validation de la relecture (§10.3, §10.4), sources et arrondis
> corrigés.

Code : `research/lab/crates/vq-lab-core/src/ldpc.rs` (codes LDPC, décodeur, capacités),
`llr.rs` (LLR calibrés, GMI), `softcode.rs` (collecte, entrelacement, évaluation, sorties),
`codebench.rs` (banc synthétique), `analyze.rs` (seul ajout : l'observateur
`SoftObservation` / `analyze_capture_with`), `apps/vqlab/src/codes.rs` (commandes). Tests :
`ldpc::tests`, `llr::tests`, `softcode::tests`, `codebench::tests`, `tests/codes.rs`.

## 1. Pourquoi

MODULATIONS.md §8.6 (SIMULATION) : à fine échelle, le code limite plus que la modulation.
`bin-c2` en capture 2560 × 1440 porte ≈ 626 Kio/s d'information mais ≈ 1 à 2 Kio/s utiles avec
RS(255,191) en décision dure (BER ≈ 3 %, au-delà de ce que corrige RS par octets). Les objectifs
(100, 500, 1 024 Kio/s utiles) dépendent donc du code autant que de la modulation, et juger une
modulation sur `utile_final` avec un seul code dur avantage celles qui ont peu d'erreurs.

## 2. Méthode

### 2.1 Rejeu du codage : bits connus et code en coset

Les conditions **non codées** affichent le flux pseudo-aléatoire `STREAM_DATA` (FORMAT.md §2),
les conditions **codées** des mots RS connus : dans les deux cas l'analyse connaît les bits
émis `t`. Soit `C` un code linéaire binaire et un émetteur qui brouille chaque mot par une
séquence connue `s` (il émet `c ⊕ s`, code « en coset ») : pour tout mot `c`, le choix
`s = t ⊕ c` fait émettre exactement `t`. Le récepteur débrouille en multipliant chaque LLR par
`1 − 2 s_i`. Pour un décodeur **symétrique**, comme min-somme (opérations sur les signes et les
modules) ou RS à syndromes (`vq_wire::RsCodec`), décoder `c` sous ce brouillage revient
EXACTEMENT à décoder le mot nul à partir des LLR `λ_i · (1 − 2 t_i)`, et le succès ne dépend
pas de `c`. Pour un tel émetteur, ce n'est pas une approximation de canal symétrique : les bits
physiquement émis sont ceux de la capture, et l'égalité est vérifiée bloc à bloc (§4.3, 0 écart
sur 4 800 blocs synthétiques ; test `zero_word_decoding_equals_codeword_decoding_for_every_rate`).

**Exigence pour le futur émetteur** : l'estimation ne vaut QUE pour un émetteur qui brouille
chaque mot de code par une séquence pseudo-aléatoire connue du récepteur. Ce n'est pas une
hypothèse de confort. Sur un canal asymétrique ou à interférence entre voisins, un émetteur sans
brouillage a un taux d'erreur de bloc qui dépend du message, et la méthode peut se tromper de
presque 100 points. Contre-exemple de la relecture, réexécuté à l'identique lors de la correction
(outil indépendant hors dépôt `revue-codes d` ; SYNTHÉTIQUE, LDPC(2016,1008), 3 000 blocs,
bruit σ0 = 0,62 sur les 0 et σ1 = 1,30 sur les 1) : méthode du labo 0,8687, vrai émetteur
brouillé 0,8670, émetteur sans brouillage 0,0077 (message nul) ou 0,9813 (message tout à 1) ;
interférence entre voisins (β = 0,25, σ = 0,62) : méthode 0/3 000, émetteur brouillé 0/3 000,
sans brouillage avec le message 0101… 2 931/3 000. Le test
`coset_estimate_requires_a_scrambling_transmitter` (`tests/codes.rs`, 200 blocs) reproduit le
cas asymétrique : méthode ≈ émetteur brouillé (écart < 0,15), et message nul sans brouillage
< 0,1 alors que la méthode prédit > 0,6. Le brouillage par mot est donc une exigence du
protocole de transport (FORMAT.md / transport), pas un détail d'implémentation.

« Bloc correct » = le décodeur rend le mot nul. LDPC : syndrome nul ET toutes les décisions à
0 ; un syndrome nul sur un autre mot est compté à part (`undetected`, erreur non détectée par
le code seul). Règle d'égalité : un LLR a posteriori exactement nul (bit effacé que le décodage
n'a pas informé) est décidé « 1 », donc compté faux : sans elle, un bloc entièrement effacé
serait déclaré décodé à l'itération 0 (défaut constaté pendant la mise au point : 242 blocs
« décodés » à tous les rendements sur `pam4-c1`, corrigé, test
`erased_block_is_never_a_success`).

**Exactitude « aux égalités près » (enquête G du 2026-12-07).** Cette règle d'égalité est la
seule opération du décodeur entier (`vq_softfec::IntMinSum`, min-somme normalisé par couches)
qui n'est pas symétrique sous la translation au mot nul : ramené au mot nul, il suit exactement
la même trajectoire que le décodage du vrai mot, au signe près (vérifié sur 123 210 blocs de
captures réelles, chaque bit, à chaque itération), mais un a posteriori nul là où le bit de code
vaut 1, lu JUSTE par le décodage du vrai mot, est lu FAUX au mot nul. Le décodage au mot nul
peut donc manquer l'arrêt du décodage réel et, quand celui-ci s'arrêtait à la dernière itération
permise, perdre le bloc ; l'inverse n'arrive pas (sauf arrêt réel antérieur sur un autre mot de
code, refusé par le CRC). L'estimation de la méthode est donc légèrement PESSIMISTE au seuil, et
seulement là : de l'ordre de 0,1 à 0,5 % des blocs décodés pour les états entre 0 et 100 % de
pertes, 0 pour les états sans perte (DIAGNOSTIC sur les captures de la séance G ; test
`coset_egalites.rs` de `vq-softfec`, SIMULATION sur canal entier). Les 0 écarts du §4.3 ne le
contredisent pas : le défaut demande un arrêt réel exactement à la dernière itération.

**Rejeu d'une rafale du produit (`ff1-labreplay ff1-run`), depuis le 2026-12-07.** Le rejeu en
coset sert de contrôle croisé du code AFFICHÉ et d'estimation pour les codes non affichés :

- code affiché : le mot émis est connu (`c = t ⊕ s`, `s` = suite de brouillage du bloc). Le
  rejeu ramène les LLR par la seule suite `s` (exactement l'entrée du décodeur de `BlockCodec`)
  et compte un bloc correct quand les décisions valent `c`. Même décodeur, même règle d'égalité
  que le produit : issue et itérations sont celles du décodage LDPC du produit, bloc pour bloc
  (un bloc entièrement effacé, tous LLR nuls, est rendu non décodé à 0 itération, comme par
  `BlockCodec`, qui le refuse avant décodage).
  C'est ce que mesurent `coset_corrects` de `types_rejeu.csv`, les colonnes du coset de
  `produit_rejeu.csv` et les itérations du code affiché (`state_codes.csv`, `blocks.csv`) ;
- codes non affichés : les bits affichés ne sont pas un mot de ces codes, le mot nul reste visé,
  avec le biais pessimiste décrit ci-dessus ;
- colonne au mot nul : le code affiché est AUSSI décodé au mot nul (étalonnage figé), à côté,
  et publié par type dans `verdict.json` → `types[]` (`coset_mot_nul_corrects`,
  `coset_mot_nul_mots_faux`, `produit_seulement_mot_nul`, `coset_seulement_mot_nul`,
  `etats_ecart_mot_nul`) et dans `summary.txt`. C'est la mesure, prise par prise et sur capture
  réelle, du biais qui touche les codes non affichés ; elle n'entre PAS dans le code de retour ;
- pour comparer les codes entre eux dans un même rejeu, lire pour le code affiché
  `coset_mot_nul_corrects` (méthode commune) : le code affiché est compté au mot émis, les autres
  au mot nul.

Codes de retour de `ff1-run` liés à cet accord (les autres sont décrits dans l'en-tête de
`crates/fast/labreplay/src/ff1run.rs`) :

| Code | Signification |
|---|---|
| 0 | référence cohérente ; rejeu réel, rejeu en coset du code affiché et produit rejoué concordent bloc à bloc (un écart au mot nul est permis : il est seulement publié ; un `fast_decode_differ` non nul sans écart en coset laisse 0 ou 6 : `identical` = `compared` reste contrôlé par le bilan) |
| 4 | écart de la CHAÎNE rejouée (`agreement.states_disagree_chain` > 0 : rejeu réel, étalonnage, charges ou décomptes différents du produit rejoué), ou écart du seul rejeu en coset alors que, avec `--fast-decode`, le rapport comparé n'atteste pas la chaîne : produit rejoué différent du rapport (`agreement.fast_decode_differ` > 0), aucun état en commun (`compared` = 0) ou, avec `--neighbor-eq`, rapport produit sans `--neighbor-eq` |
| 6 | référence partiellement incohérente (tableaux écrits sans les états en cause), sans écart de chaîne ni du rejeu en coset (un `fast_decode_differ` non nul sans écart en coset laisse 0 ou 6 : `identical` = `compared` reste contrôlé par le bilan) |
| 7 | écart du SEUL rejeu en coset du code affiché (`agreement.states_disagree_coset_only` > 0), chaîne identique au produit rejoué et, avec `--fast-decode`, chaîne attestée par le rapport (`identical` = `compared` > 0, même configuration d'égaliseur) : avec le rejeu au mot émis, ce code ne doit plus sortir et signale un défaut de l'outil ; 8 : la même chose avec une référence partiellement incohérente |

`agreement.states_disagree` garde son sens (somme des deux sortes d'écarts). Le 2026-12-07 : les
pièces de la séance G du 2026-12-06 ont été produites par l'outil d'AVANT ce correctif (commit
gelé `ec2a81c` : mot nul pour tous les codes, pas de colonne au mot nul, écart du seul coset
rendu en code 4) ; leur verdict ne change pas.

Données d'entrée : les bits des conditions non codées sont un PRBS, comme ceux d'un émetteur
brouillé. Les bits des conditions codées sont des mots RS
(octets de charge pseudo-aléatoires, parité déterministe) : statistiquement proches, pas
identiques ; la colonne `data` (`prbs` / `rs`) le dit.

### 2.2 Données retenues

`analyze_capture_with` appelle un observateur à chaque observation de données (un état vu dans
une image) avec les décisions du démodulateur et les symboles émis. `SoftStore` garde, pour
chaque occurrence d'affichage (visite, état), la **meilleure observation** : le plus de symboles
observés, choisie sans la vérité terrain, la première à égalité, selon la règle de
`brut_recu_correct` et `information` (METRIQUES.md §2). Un symbole non observé (rangée
rejetée) donne des bits effacés (LLR nul). Bits par symbole : MSB d'abord, comme le mode codé ;
PAM : bits du code de Gray. Modulations à étages (Haar) : chaque classe (`B`, `E1`…) est évaluée
séparément (codes par étage) et la condition entière sous la classe `*` (LLR de chaque symbole
par le modèle de sa classe). Les symboles de plus de 4 bits ne sont pas pris en charge (aucune
condition actuelle).

### 2.3 LLR calibrés sur des données disjointes

Pour chaque classe et chaque symbole émis `x`, un modèle `p(y | x)` de la valeur souple `y`
(`Decision.soft`) : `gauss` (moyenne et écart-type propres à `x`) ou `hist` (histogramme de
`clamp(32·2ᵇ, 128, 512)` cases sur la plage souple de la classe, lissé de ½ par case). LLR du
bit `j` : `ln Σ_{x : bit_j = 0} p(y|x) − ln Σ_{x : bit_j = 1} p(y|x)`, borné à ± 40.

**Partage** : les occurrences d'état pair sont décodées avec le modèle estimé sur les états
impairs, et réciproquement (`calib_split = etats`). Repli si une seule parité est observée :
symboles d'indice pair / impair (`symboles`, même image, signalé). Les deux modèles sont toujours
évalués en GMI ; `--llr` choisit celui qui nourrit les décodeurs. Le verdict multi-récepteurs à
codes souples (MODULATIONS.md §6.1, amendement 5) retire une émission dont une classe est en
`symboles`, et note une limite de ce partage : la moitié d'états qui CHOISIT le code y est décodée
avec un modèle estimé sur la moitié ÉVALUÉE (quelques paramètres par classe).

### 2.4 Qualité de la calibration : GMI

Sur les données évaluées, `GMI = Σ_j (1 − E[log2(1 + e^{−s · λ̃_j})])` bits par symbole,
`λ̃_j` = LLR signé par le bit émis : à `s = 1` c'est le débit que permet un décodeur binaire
nourri de ces LLR (décodage à métrique binaire) ; `s_opt` maximise sur `s` (≈ 1 : LLR bien
calibrés ; < 1 : trop confiants ; > 1 : trop prudents ; sans erreur, `s_opt` part en butée à 4 et
n'a pas de sens). Comparée à l'information plug-in de METRIQUES.md §5 recalculée sur les mêmes
meilleures observations (`mi_bits`, Miller-Madow, `clamp(16·2ᵇ, 64, 256)` cases). **Attention** :
cette information quantifie `y` en cases deux fois plus larges que le modèle `hist` et sa GMI
(`clamp(32·2ᵇ, 128, 512)`) ; la quantification grossière perd de l'information, et la GMI peut
donc DÉPASSER `mi_bits` au-delà de l'erreur d'estimation (relecture : `p1d3-c1-fins` E2 en
2560 × 1440, I 0,6123 contre GMI `hist` 0,6192 sur 1,68 M de symboles ; reproduit et testé par
`fine_information_bounds_the_hist_gmi`). `gmi.csv` publie donc aussi `mi_fine_bits` (même
information à la résolution du modèle `hist`) et la **borne** `bound_bits` = max(I, I fine, GMI
gauss et hist à `s = 1` et `s_opt`) : chacune minore l'information vraie aux erreurs d'estimation
près, leur maximum est la meilleure estimation disponible. `best.csv` donne `util/I` (I de
METRIQUES, pour la continuité) et `util/B` (rapport à la borne, à préférer). La GMI `hist` reste
≤ I fine aux erreurs d'estimation près (même quantification) ; la GMI `gauss`, qui lit `y` sans
quantification, peut dépasser légèrement les deux. En PAM, l'écart GMI / I contient la perte du
décodage bit à bit (BICM) et l'inadéquation du modèle.
Validation : LLR gaussiens sur canal gaussien binaire synthétique, GMI à 0,01 bit de la capacité
BI-AWGN, `s_opt` à 0,1 de 1 ; LLR volontairement × 3 : `s_opt` < 0,5 (tests `llr::tests`).

### 2.5 Codes

- **LDPC IRA** (`ldpc.rs`) : `H = [H_i | T]`, `T` bidiagonale (accumulateur), encodeur
  systématique exact en temps linéaire. Colonnes d'information de degrés donnés par un profil,
  placées une à une par tirage SplitMix64 à graine fixée `(n, k)`, en remplissant d'abord les
  lignes les moins chargées et en refusant toute ligne qui fermerait un cycle de longueur 4
  (maille ≥ 6 vérifiée par `has_four_cycles` sur chaque code construit). Aucune table externe.
  Longueurs 2 016 et 16 128 bits ; rendements 1/4, 1/3, 1/2, 2/3, 3/4, 5/6.
  Profils (degré : poids) et normalisation `α` retenus : 1/4 → `6:1`, α 0,9 ; 1/3 → `4:1`,
  α 0,9 ; 1/2 → `3:3,10:1`, α 0,9 ; 2/3 → `3:3,10:1`, α 0,8 ; 3/4 et 5/6 → `3:5,10:1`, α 0,8.
  Choisis parmi 4 à 6 candidats par rendement sur le seuil BI-AWGN (graine 1) ; ce n'est pas une
  optimisation par évolution de densité, et la mesure publiée (§4) utilise une autre graine de
  bruit (2).
- **Décodeur** : min-somme normalisé par couches, 50 itérations au plus, arrêt au syndrome nul.
  Implémentation scalaire `f32`, sans SIMD ni quantification.
- **RS(255, k) dur** (`RS(255,k) dur`) : octets = 8 bits consécutifs (MSB d'abord) du flux,
  décisions dures **du démodulateur** (celles du mode codé d'`analyze`), octets touchés par un
  bit effacé déclarés effacés. k = 64, 85, 127, 170, 191, 213, 223 (rendements ≈ 1/4 … 7/8).
- **RS à effacements guidés** (`RS(255,k) eff`) : fiabilité d'un octet = min |LLR| de ses
  bits ; essais successifs en effaçant 0, ¼, ½, ¾ puis toute la marge restante `n − k − v` des
  octets les moins fiables ; un essai réussi est accepté s'il rend le bon mot, sinon l'essai
  suivant est tenté (CRC par bloc supposé parfait, non compté dans le rendement).
- **Bornes** : information plug-in, information fine, GMI et borne de la classe (§2.4), en bit/s.

### 2.6 Entrelacement

Deux choses varient d'un entrelacement à l'autre : l'**empaquetage** (combien de bits de fin
d'état, moins d'un mot, sont perdus) et la **permutation** (qui disperse les erreurs corrélées).
La relecture a montré que la première version confondait les deux : `etats3` concatène trois
états, perd donc moins de bits en fin d'état et affiche plus de blocs que `aucun` ; à taux
d'erreur nul, il « gagnait » mécaniquement (RS(255,223) dur, tous blocs corrects : `bin-c3` 480
blocs en `aucun` contre 484 en `etats3`). D'où quatre variantes, comparables deux à deux à
empaquetage égal :

- `aucun` : le mot `j` prend les bits `[j·n, (j+1)·n)` de l'état (ordre des symboles : rangées
  de cellules, et étages successifs pour Haar) ;
- `etat` : permutation pseudo-aléatoire fixe (Fisher-Yates, graine fixée) des bits de l'état,
  identique pour tous les états : casse les erreurs spatialement corrélées (bords, vignettage,
  rangées mélangées). Même empaquetage que `aucun` ;
- `suiteK` (défaut K = 3) : les bits de K états consécutifs d'une même visite sont concaténés
  dans l'ordre, SANS permutation : témoin d'empaquetage de `etatsK` ;
- `etatsK` : mêmes bits concaténés, puis permutés ; un état affiché mais jamais observé y
  devient un tiers de bits effacés que le code peut encore combler (de même en `suiteK`, mais
  en un seul bloc contigu).

L'effet de la permutation se lit sur `aucun` → `etat` et `suiteK` → `etatsK` ; celui de
l'empaquetage sur `aucun` → `suiteK` (test `concat_has_the_packing_of_states_without_permutation`).

### 2.7 Débits

Base de temps et normalisation par occurrence d'affichage de METRIQUES.md §1–2 : `T` =
`duration_s` de la condition (nominale, ou corrigée par `--txlog`), états affichés `N_aff`.
Blocs affichés = `N_aff × ⌊bits de la classe / n⌋` (`aucun`, `etat`) ; pour `etatsK`, somme
sur les groupes de `⌊K'·bits / n⌋`, les visites étant reconstituées depuis les occurrences
observées (les états affichés hors de ces plages sont comptés perdus). Les blocs d'occurrences
jamais observées sont perdus sans décodage (`blocks_lost`, `⌊bits / n⌋` par état).

- `bler = 1 − blocs corrects / blocs affichés` ;
- trois intervalles à 95 % sont publiés ; une grappe = un flux, c'est-à-dire un état, ou K états
  en `suiteK` / `etatsK` ; les blocs d'un même état partagent l'image, le flou et l'instant, et
  réussissent ou échouent ensemble :
  - **conservateur par états** (`*_ci_*_states`, `analyze::states_wilson95`, fonction partagée
    avec `vqlab analyze` depuis l'amendement 3 de MODULATIONS.md §6.1, retenu dans tous
    les tableaux du §6) : Wilson sur `m_eff = (Σn)² / Σn²` (= nombre de grappes `m` à grappes
    égales), comme si chaque grappe réussissait ou échouait en bloc. La variance d'une moyenne
    pondérée de grandeurs dans [0, 1] ne dépasse pas `p(1 − p) Σw²` : l'intervalle reste valide
    quelle que soit la corrélation ;
  - **par grappes, effectif de Kish** (`bler_ci_lo`, `bler_ci_hi`, `analyze::cluster_wilson95`,
    MODULATIONS.md §6.1) : `n_eff = p(1 − p) / V` borné à `[m, Σn]`. **Défaut relevé en
    relecture** : quand toutes les grappes sont à 0 ou à 1, ou que la dispersion observée ne
    dépasse pas la dispersion binomiale, il retombe sur `n_eff = Σn`, c'est-à-dire l'intervalle
    des blocs indépendants. Avec 2 ou 6 grappes, ne pas OBSERVER d'hétérogénéité ne prouve pas
    l'indépendance : 2 grappes de 554 blocs tous corrects donnaient [0,9965 ; 1] au lieu de
    [0,342 ; 1] (test `states_interval_does_not_fall_back_to_independent_blocks`). La première
    version de ce document appuyait ses conclusions du §6 sur cet intervalle ; elles sont
    reprises au §6.4 ;
  - **blocs indépendants** (`bler_ci_lo_indep`, `bler_ci_hi_indep`) : trop étroit dès que les
    blocs sont corrélés, publié pour mémoire ;
  `clusters`, `n_eff` et `m_eff` sont publiés à côté de chaque intervalle (`codes.csv`,
  `best.csv`) ;
- `utile_octet_s = blocs corrects × k / 8 / T` : c'est `brut affiché × rendement × (1 − bler)`
  aux bits de fin d'état près (moins d'un mot), avec la même base de temps qu'`utile_final` ;
- échantillonnage des LDPC seulement : au plus `--max-blocks` (4 000) blocs décodés,
  régulièrement espacés ; un premier lot de 256 blocs sans aucun succès arrête l'évaluation
  (l'intervalle reflète l'effectif réellement décodé). Les RS, peu coûteux, sont décodés en
  entier ;
- `util/I` (rendement du codage) = meilleur utile × 8 / information de la condition ; `util/B`
  = même rapport à la borne d'information (§2.4) ;
- `decode_mbit_s_per_thread` : bits codés décodés par seconde de calcul cumulée, pendant le
  décodage parallèle (tous les fils, machine partagée) : INDICATIF. La référence sur un fil
  est le banc synthétique (§4.2).

Le « meilleur code » d'une condition est un maximum sur 104 évaluations bruitées ((12 LDPC + 14 RS)
× 4 entrelacements) : il est biaisé vers le haut. « Étages » = somme des meilleurs codes de
chaque classe, chacun choisi séparément (même biais). Pour retirer ce biais de sélection :
`--select-from <autre>/best.json` évalue, sur le jeu courant, les codes choisis sur un AUTRE jeu
(autre graine de canal, autres données) et écrit `heldout.csv` (§6.5). Ne conclure qu'avec les
intervalles conservateurs du jeu de validation.

## 3. Commandes

```sh
# Banc synthétique (SYNTHÉTIQUE) : seuils, coût sur un fil, équivalence mot nul / vrai mot
vqlab codes-bench --out bench --seed 2      # défauts : 2016,16128 ; 1/4…5/6 ; RS k 64…213 ; awgn,bsc ; BLER 1e-2
# Évaluation sur un jeu de captures (mêmes options d'analyse qu'`analyze`)
vqlab codes <jeu> --campaign <campagne> --out res_codes [--screen LxH --refresh Hz] \
      [--align pilots --eq local --purity 0.95 --window 0 --decoder … --txlog …] \
      [--llr gauss|hist] [--lengths 2016,16128] [--rates 1/4,1/3,1/2,2/3,3/4,5/6] \
      [--rs-k 64,85,127,170,191,213,223] [--interleave aucun,etat,suite3,etats3] \
      [--iter 50] [--alpha A] [--max-blocks 4000] [--conds étiquette,…] \
      [--batch N] [--select-from <autre passage>/best.json]
# Sur la machine de calcul (mode B de PROCEDURE.md §0), jeu brut déchargé et vérifié : mêmes
# options que lab-run.sh --codes (run.json → analyze_args, codes_args), résultats rapatriés dans
# <étape>/codes/ avec codes/remote.json (machine, dates, binaire, commit, empreinte du brut)
research/lab/tools/remote/vqremote.sh codes <étape | séance>
```

Sorties de `codes` : `analyse/` (rapport complet d'`analyze`, mêmes options), `gmi.csv` (par
condition et classe : BER dur, I plug-in et Miller-Madow aux résolutions METRIQUES et fine, borne,
GMI gauss et hist avec `s_opt`, GMI par bit, débits brut / information / borne / GMI), `codes.csv`
(par condition, classe, entrelacement et code : blocs affichés, perdus, évaluables, décodés,
corrects, non détectés, itérations moyennes, BLER et ses trois IC, grappes, `n_eff`, `m_eff`,
utile et IC par grappes et conservateur, coût de décodage), `codes_states.csv` (les mêmes
résultats par flux : une occurrence (visite, état) en `aucun` / `etat`, un groupe de K états en
`suiteK` / `etatsK`, ou un état affiché jamais observé ; blocs, décodés, corrects ; matière de la
validation croisée par moitiés d'états du verdict multi-récepteurs à codes souples,
MODULATIONS.md §6.1, amendement 4 ; colonnes : METRIQUES.md §2.2), `best.csv` et `best.json` (meilleur
code par condition avec ses IC, grappes et effectifs, référence RS(255,191) dur, somme par étage,
`util/I`, `util/B`), `heldout.csv` (avec `--select-from`), `codes.json`, `summary_codes.txt` (dont
la non-régression contre le mode codé, §5). Toutes les lignes CSV commencent par les colonnes de
contexte d'`analyze` (`campaign_tag, align, eq, purity, window, txlog`) et `llr`. `--batch N`
relit le jeu par lots de N conditions (mémoire, §7) ; le résultat est identique à une seule passe.

## 4. Validation sur canaux synthétiques (SYNTHÉTIQUE, vérité exacte)

`vqlab codes-bench --out bench --seed 2` (2026-12-03, binaire `D:/dev/VORQALUX/.target/lab-codes/release/vqlab.exe`,
i9-13980HX partagé avec les compilations d'un autre agent : les débits sur un fil varient de
± 30 % d'un passage à l'autre, les seuils sont reproductibles à l'identique). Seuil = plus grand
bruit au taux d'erreur de bloc ≤ 10⁻², par dichotomie géométrique, nombres aléatoires communs,
3 968 blocs par point (n = 2 016) et 496 (n = 16 128) ; à 496 blocs, 10⁻² = 5 blocs : la
résolution du seuil est de l'ordre de 0,1 dB. Limite de Shannon à entrée binaire : σ (ou p) où
la capacité BI-AWGN (BSC) vaut le rendement ; écart AWGN en dB d'Es/N0.

**Revalidation à bruit indépendant** (ajoutée après relecture) : la dichotomie choisit le seuil
sur le même bruit que celui qui le juge, ce qui le rend légèrement optimiste (relecture : à bruit
indépendant, 1,60 % de blocs faux au lieu de 1 % pour LDPC(16128,10752) au σ publié). Chaque seuil
est donc rejugé avec une autre graine et 4 × plus de blocs (15 872 pour n = 2 016, 1 984 pour
n = 16 128) ; si le taux d'erreur de bloc y dépasse 10⁻², le seuil recule par pas de 0,5 % en σ
(≈ 0,044 dB) ou 2 % en p jusqu'à la cible : c'est le « seuil revalidé » (test
`threshold_is_revalidated_on_independent_noise`). Il reste choisi sur un bruit fixé, mais avec un
échantillon 4 fois plus grand et un seul degré de liberté : les écarts revalidés sont à lire à
± 0,05 dB près.

### 4.1 Seuils mesurés

Profils et α : §2.5. BLER à bruit indépendant : au σ (ou p) du seuil de dichotomie, autre graine.

| Code | σ seuil | Es/N0 (dB) | σ limite | écart (dB) | BLER au seuil, bruit indépendant [IC 95 %] | σ revalidé | écart revalidé (dB) | R / C(seuil) | Mbit/s 1 fil au seuil | Mbit/s 1 fil à +1 dB |
|---|---|---|---|---|---|---|---|---|---|---|
| LDPC(2016,504) | 1,2078 | -4,65 | 1,5496 | 2,16 | 0,93 % [0,79 ; 1,09] (15872 blocs) | 1,2078 | 2,16 | 0,673 | 5,95 | 12,38 |
| LDPC(2016,672) | 1,0542 | -3,47 | 1,2966 | 1,80 | 0,83 % [0,70 ; 0,98] (15872 blocs) | 1,0542 | 1,80 | 0,737 | 6,10 | 12,17 |
| LDPC(2016,1008) | 0,8282 | -1,37 | 0,9787 | 1,45 | 0,96 % [0,82 ; 1,12] (15872 blocs) | 0,8282 | 1,45 | 0,815 | 4,66 | 9,47 |
| LDPC(2016,1344) | 0,6681 | 0,49 | 0,7666 | 1,19 | 0,77 % [0,64 ; 0,92] (15872 blocs) | 0,6681 | 1,19 | 0,879 | 4,66 | 11,16 |
| LDPC(2016,1512) | 0,5950 | 1,50 | 0,6771 | 1,12 | 0,98 % [0,83 ; 1,14] (15872 blocs) | 0,5950 | 1,12 | 0,905 | 7,35 | 15,90 |
| LDPC(2016,1680) | 0,5257 | 2,57 | 0,5901 | 1,00 | 1,18 % [1,03 ; 1,36] (15872 blocs) | 0,5231 | 1,05 | 0,935 | 9,44 | 22,35 |
| LDPC(16128,4032) | 1,2715 | -5,10 | 1,5496 | 1,72 | 0,96 % [0,61 ; 1,49] (1984 blocs) | 1,2715 | 1,72 | 0,728 | 3,40 | 7,81 |
| LDPC(16128,5376) | 1,1154 | -3,96 | 1,2966 | 1,31 | 1,31 % [0,90 ; 1,91] (1984 blocs) | 1,1099 | 1,35 | 0,798 | 3,07 | 7,98 |
| LDPC(16128,8064) | 0,8841 | -1,94 | 0,9787 | 0,88 | 0,55 % [0,31 ; 0,99] (1984 blocs) | 0,8841 | 0,88 | 0,880 | 1,91 | 5,81 |
| LDPC(16128,10752) | 0,7103 | -0,04 | 0,7666 | 0,66 | 1,16 % [0,77 ; 1,73] (1984 blocs) | 0,7067 | 0,71 | 0,928 | 1,76 | 6,10 |
| LDPC(16128,12096) | 0,6281 | 1,03 | 0,6771 | 0,65 | 0,50 % [0,27 ; 0,93] (1984 blocs) | 0,6281 | 0,65 | 0,941 | 2,90 | 9,49 |
| LDPC(16128,13440) | 0,5534 | 2,13 | 0,5901 | 0,56 | 1,31 % [0,90 ; 1,91] (1984 blocs) | 0,5507 | 0,60 | 0,961 | 3,64 | 13,12 |
| RS(255,64) dur | 0,5893 | 1,58 | 1,5460 | 8,38 | 1,06 % [0,92 ; 1,24] (15684 blocs) | 0,5863 | 8,42 | 0,301 | 12,31 | 16,61 |
| RS(255,85) dur | 0,5658 | 1,94 | 1,2966 | 7,20 | 1,05 % [0,90 ; 1,22] (15684 blocs) | 0,5629 | 7,25 | 0,389 | 15,08 | 18,61 |
| RS(255,127) dur | 0,5171 | 2,72 | 0,9816 | 5,57 | 0,87 % [0,74 ; 1,03] (15684 blocs) | 0,5171 | 5,57 | 0,554 | 21,54 | 26,85 |
| RS(255,170) dur | 0,4629 | 3,68 | 0,7666 | 4,38 | 0,81 % [0,68 ; 0,96] (15684 blocs) | 0,4629 | 4,38 | 0,709 | 33,68 | 39,55 |
| RS(255,191) dur | 0,4372 | 4,18 | 0,6781 | 3,81 | 1,21 % [1,05 ; 1,39] (15684 blocs) | 0,4350 | 3,86 | 0,783 | 45,97 | 52,39 |
| RS(255,213) dur | 0,4014 | 4,92 | 0,5881 | 3,32 | 0,95 % [0,81 ; 1,11] (15684 blocs) | 0,4014 | 3,32 | 0,857 | 67,92 | 77,34 |

| Code | p seuil | p limite | p*/p | BLER au seuil, bruit indépendant [IC 95 %] | p revalidé | p*/p revalidé | R / C(seuil) | Mbit/s 1 fil au seuil | Mbit/s 1 fil à p/2 |
|---|---|---|---|---|---|---|---|---|---|
| LDPC(2016,504) | 0,1545 | 0,2145 | 1,39 | 0,95 % [0,81 ; 1,11] (15872 blocs) | 0,1545 | 1,39 | 0,660 | 5,36 | 21,17 |
| LDPC(2016,672) | 0,1204 | 0,1740 | 1,45 | 1,03 % [0,88 ; 1,20] (15872 blocs) | 0,1180 | 1,47 | 0,710 | 5,21 | 19,42 |
| LDPC(2016,1008) | 0,0656 | 0,1100 | 1,68 | 0,97 % [0,83 ; 1,14] (15872 blocs) | 0,0656 | 1,68 | 0,769 | 4,10 | 13,26 |
| LDPC(2016,1344) | 0,0310 | 0,0615 | 1,98 | 1,05 % [0,90 ; 1,22] (15872 blocs) | 0,0304 | 2,02 | 0,833 | 5,30 | 12,36 |
| LDPC(2016,1512) | 0,0175 | 0,0417 | 2,38 | 0,81 % [0,68 ; 0,96] (15872 blocs) | 0,0175 | 2,38 | 0,859 | 7,83 | 16,98 |
| LDPC(2016,1680) | 0,0089 | 0,0246 | 2,78 | 0,96 % [0,82 ; 1,12] (15872 blocs) | 0,0089 | 2,78 | 0,899 | 9,82 | 22,85 |
| LDPC(16128,4032) | 0,1665 | 0,2145 | 1,29 | 0,91 % [0,57 ; 1,43] (1984 blocs) | 0,1665 | 1,29 | 0,713 | 3,08 | 15,53 |
| LDPC(16128,5376) | 0,1344 | 0,1740 | 1,29 | 0,66 % [0,38 ; 1,12] (1984 blocs) | 0,1344 | 1,29 | 0,774 | 2,84 | 16,14 |
| LDPC(16128,8064) | 0,0806 | 0,1100 | 1,36 | 0,60 % [0,35 ; 1,05] (1984 blocs) | 0,0806 | 1,36 | 0,840 | 2,09 | 9,27 |
| LDPC(16128,10752) | 0,0420 | 0,0615 | 1,46 | 0,45 % [0,24 ; 0,86] (1984 blocs) | 0,0420 | 1,46 | 0,890 | 2,00 | 6,50 |
| LDPC(16128,12096) | 0,0259 | 0,0417 | 1,61 | 1,21 % [0,81 ; 1,79] (1984 blocs) | 0,0254 | 1,64 | 0,907 | 2,81 | 9,22 |
| LDPC(16128,13440) | 0,0133 | 0,0246 | 1,85 | 0,35 % [0,17 ; 0,73] (1984 blocs) | 0,0133 | 1,85 | 0,928 | 5,40 | 12,80 |
| RS(255,64) dur | 0,0445 | 0,2140 | 4,80 | 1,02 % [0,87 ; 1,19] (15684 blocs) | 0,0437 | 4,90 | 0,340 | 10,49 | 15,41 |
| RS(255,85) dur | 0,0387 | 0,1740 | 4,50 | 1,28 % [1,11 ; 1,46] (15684 blocs) | 0,0379 | 4,59 | 0,436 | 11,14 | 17,43 |
| RS(255,127) dur | 0,0265 | 0,1107 | 4,17 | 0,94 % [0,80 ; 1,10] (15684 blocs) | 0,0265 | 4,17 | 0,605 | 18,03 | 23,36 |
| RS(255,170) dur | 0,0154 | 0,0615 | 3,99 | 0,88 % [0,75 ; 1,04] (15684 blocs) | 0,0154 | 3,99 | 0,753 | 24,96 | 35,98 |
| RS(255,191) dur | 0,0109 | 0,0419 | 3,85 | 0,82 % [0,69 ; 0,98] (15684 blocs) | 0,0109 | 3,85 | 0,820 | 35,99 | 45,17 |
| RS(255,213) dur | 0,0064 | 0,0243 | 3,82 | 1,03 % [0,88 ; 1,20] (15684 blocs) | 0,0062 | 3,89 | 0,884 | 46,58 | 63,91 |

Revalidation : les seuils de dichotomie sont reproduits à l'identique ; à bruit indépendant, le
taux d'erreur de bloc au seuil de dichotomie vaut 0,35 à 1,31 % ; il dépasse 1 % pour 13 points
sur 36, dont 3 seulement avec un intervalle qui exclut 1 % (AWGN LDPC(2016,1680) et RS(255,191),
BSC RS(255,85), de peu). Pour ces 13 points, un seul pas de recul suffit : 0,044 dB en AWGN, 2 %
en p en BSC. La relecture
trouvait, avec son propre générateur et 2 000 blocs, 1,25 à 1,60 % pour 4 des 6 codes longs
(LDPC(16128,10752) : 1,60 % [1,14 ; 2,25]) : ici 1,16 % [0,77 ; 1,73] ; les deux mesures
concordent sur un biais optimiste d'environ 0,05 dB, dans la résolution annoncée.

Lecture (SYNTHÉTIQUE, écarts revalidés) : les LDPC du labo décodent à **0,60 à 1,72 dB** de la
limite de Shannon en 16 128 bits et à **1,05 à 2,16 dB** en 2 016 bits (BLER 10⁻², ± 0,05 dB) ;
les rendements bas (1/4, 1/3)
sont les moins bons : la structure IRA à accumulateur y met 67 à 75 % de nœuds de degré 2, et un
profil optimisé par évolution de densité, une construction PEG complète ou un code protographe
gagneraient probablement plusieurs dixièmes de dB (non essayé). RS(255,k) en décision dure est à
3,3 à 8,4 dB de la limite BI-AWGN (dont 1 à 2 dB imputables à la seule décision dure, perte
classique non isolée ici) et à un facteur 3,8 à
4,9 de la limite du BSC, contre 1,29 à 1,85 pour les LDPC de 16 128 bits : sur le même canal
binaire symétrique, RS(255,191) supporte p = 1,09 %, LDPC(16128,12096) (même rendement) p = 2,54 %
(revalidé).

Erreurs non détectées au seuil (convergence vers un autre mot de code, `undetected`) : 1 à 3 blocs
sur 3 968 pour 3 codes de 2 016 bits sur 6 en AWGN et 5 sur 6 en BSC, aucune pour ceux de
16 128 bits. Un CRC par bloc reste
nécessaire avec les codes courts (il n'est pas compté dans les rendements ci-dessus).

### 4.2 Coût de décodage

Colonnes « Mbit/s 1 fil » : bits codés décodés par seconde sur le fil appelant, 2 Mbit décodés au
seuil puis à +1 dB (AWGN) ou p/2 (BSC). Ordres de grandeur (SYNTHÉTIQUE, ce PC) : LDPC
16 128 bits 1,8 à 3,6 Mbit/s au seuil et 5,8 à 13,1 Mbit/s à +1 dB ; LDPC 2 016 bits 4,7 à 9,4 et
9,5 à 22,4 Mbit/s ; RS dur 12 à 77 Mbit/s (AWGN).

Fils de ce PC nécessaires pour décoder **1 Mio/s utile** (8,389 Mbit/s d'information, donc
8,389 / R Mbit/s codés), avec les débits AWGN ci-dessus. La première version de ce paragraphe
annonçait « une dizaine de fils près du seuil » au rendement 5/6 : c'était l'ordre de grandeur du
rendement 1/2, pas de 5/6 (relecture) ; le tableau donne le compte par rendement.

| Code | Mbit/s codés nécessaires | fils au seuil | fils à +1 dB |
|---|---|---|---|
| LDPC(2016,504) | 33,55 | 5,6 | 2,7 |
| LDPC(2016,672) | 25,17 | 4,1 | 2,1 |
| LDPC(2016,1008) | 16,78 | 3,6 | 1,8 |
| LDPC(2016,1344) | 12,58 | 2,7 | 1,1 |
| LDPC(2016,1512) | 11,18 | 1,5 | 0,7 |
| LDPC(2016,1680) | 10,07 | 1,1 | 0,5 |
| LDPC(16128,4032) | 33,55 | 9,9 | 4,3 |
| LDPC(16128,5376) | 25,17 | 8,2 | 3,2 |
| LDPC(16128,8064) | 16,78 | 8,8 | 2,9 |
| LDPC(16128,10752) | 12,58 | 7,2 | 2,1 |
| LDPC(16128,12096) | 11,18 | 3,9 | 1,2 |
| LDPC(16128,13440) | 10,07 | 2,8 | 0,8 |

Au rendement 5/6, 1 Mio/s demande ≈ 1 fil (2 016 bits) à 3 fils (16 128 bits) près du seuil et
moins d'un fil à +1 dB ; au rendement 1/2, 2 à 9 fils ; au rendement 1/4, 3 à 10 fils. Les débits
sur un fil varient de ± 30 % d'un passage à l'autre (machine partagée). Le récepteur visé est un
téléphone : **son coût n'est pas mesuré (NOT RUN)** ; un décodeur réel serait quantifié (8 bits),
vectorisé et probablement sous-échantillonnerait les itérations.

### 4.3 Équivalence « mot nul + signes » contre « vrai mot de code »

Au seuil AWGN de chaque code, 400 blocs : (a) information aléatoire, encodeur systématique,
bruit `z`, décodage du vrai mot ; puis le même bruit ramené au mot nul par les signes ; (b) mot
nul avec un bruit indépendant.

| Code | σ | écarts à bruit commun | BLER vrai mot [IC 95 %] | BLER mot nul [IC 95 %] |
|---|---|---|---|---|
| LDPC(2016,504) | 1,2078 | 0 | 4/400 [0,004 ; 0,025] | 4/400 [0,004 ; 0,025] |
| LDPC(2016,672) | 1,0542 | 0 | 3/400 [0,003 ; 0,022] | 6/400 [0,007 ; 0,032] |
| LDPC(2016,1008) | 0,8282 | 0 | 1/400 [0,000 ; 0,014] | 4/400 [0,004 ; 0,025] |
| LDPC(2016,1344) | 0,6681 | 0 | 2/400 [0,001 ; 0,018] | 3/400 [0,003 ; 0,022] |
| LDPC(2016,1512) | 0,5950 | 0 | 3/400 [0,003 ; 0,022] | 6/400 [0,007 ; 0,032] |
| LDPC(2016,1680) | 0,5257 | 0 | 4/400 [0,004 ; 0,025] | 11/400 [0,015 ; 0,049] |
| LDPC(16128,4032) | 1,2715 | 0 | 6/400 [0,007 ; 0,032] | 7/400 [0,009 ; 0,036] |
| LDPC(16128,5376) | 1,1154 | 0 | 3/400 [0,003 ; 0,022] | 4/400 [0,004 ; 0,025] |
| LDPC(16128,8064) | 0,8841 | 0 | 5/400 [0,005 ; 0,029] | 5/400 [0,005 ; 0,029] |
| LDPC(16128,10752) | 0,7103 | 0 | 9/400 [0,012 ; 0,042] | 6/400 [0,007 ; 0,032] |
| LDPC(16128,12096) | 0,6281 | 0 | 1/400 [0,000 ; 0,014] | 2/400 [0,001 ; 0,018] |
| LDPC(16128,13440) | 0,5534 | 0 | 4/400 [0,004 ; 0,025] | 2/400 [0,001 ; 0,018] |

Aucun écart en (a) sur 4 800 blocs (issue ET nombre d'itérations identiques bloc à bloc) ; en
(b) les intervalles se recouvrent pour les 12 codes. Au σ du seuil de dichotomie, le mot nul de
LDPC(2016,1680) fait 11/400 [1,5 ; 4,9] % : c'était déjà le signe d'un seuil légèrement
optimiste (§4.1, revalidé à 1,18 % sur 15 872 blocs). Tests : `zero_word_equals_codeword_decoding`
(`codebench`), `zero_word_decoding_equals_codeword_decoding_for_every_rate` (`tests/codes.rs`),
`rs_coset_decoding_equals_true_codeword_decoding` (`softcode`, 200 mots RS(255,191)).

## 5. Non-régression contre le mode codé d'`analyze` (SIMULATION)

Sur les conditions codées RS(255,191) de la campagne simulée du §6 (bits émis = mots RS),
`codes` évalue le même code, sur les mêmes bits, avec le même découpage (sans entrelacement, octets
MSB d'abord) et la même base de temps. Blocs corrects / blocs affichés :

| Condition | 2560 × 1440 `analyze` | 2560 × 1440 `codes` | 1280 × 720 `analyze` | 1280 × 720 `codes` |
|---|---|---|---|---|
| `bin-c2-rs` | 7/3276 | 6/3276 | 0/3276 | 0/3276 |
| `bin-c3-rs` | 1424/1440 | 1424/1440 | 0/1440 | 0/1440 |
| `bin-c4-rs` | 810/810 | 810/810 | 2/810 | 2/810 |
| `bin-c8-rs` | 198/198 | 198/198 | 144/198 | 143/198 |
| `pam4-c4-rs` | 1611/1638 | 1610/1638 | 0/1638 | 0/1638 |
| `p0-c2-rs` | 810/3276 | 810/3276 | 0/3276 | 0/3276 |
| `p1d2-c1-rs` | 810/13140 | 810/13140 | 0/13140 | 0/13140 |
| `p1d2-c2-rs` | 810/3276 | 810/3276 | 125/3276 | 118/3276 |
| `p1d3-c1-rs` | 810/13140 | 810/13140 | 165/13140 | 139/13140 |
| `p1d3-c1-forts-rs` | 810/13140 | 810/13140 | 80/13140 | 69/13140 |
| `p1d3-c1-fins-rs` | 738/13140 | 738/13140 | 0/13140 | 0/13140 |

Les conditions absentes (`pam4-c2-rs`, `pam8-c4-rs`, `p0-c1-rs`) valent 0 des deux côtés aux deux
résolutions. Blocs affichés identiques partout. Écarts expliqués : `analyze` compte un bloc vérifié
dans **n'importe quelle** observation de l'occurrence (union des captures d'un même état), `codes`
ne décode que la **meilleure** observation ; d'où `codes ≤ analyze` toujours (vérifié par
`rs_hard_matches_analyze_coded_mode_on_simulation`), égalité à 2560 × 1440 sauf 2 blocs, et jusqu'à
16 % de moins à 1280 × 720 où l'obturateur déroulant répartit les rangées propres d'un état sur
deux images. Débits : `codes` compte `k` octets par bloc, `analyze` `k − 4` (CRC d'identité) :
rapport 187/191 = 0,979 (123,3 contre 125,9 Kio/s pour 810 blocs). Le CRC n'est pas déduit des
débits de `codes` (§7).

## 6. Application à la campagne de modulations (SIMULATION)

Deux jeux SIMULÉS, sur le même canal `typical` (écran simulé 1920 × 1080 à 60 Hz, 30 i/s, tenue 4,
donc 15 états/s), aux deux capteurs 2560 × 1440 et 1280 × 720 :

- **jeu de sélection** : campagne `comparaison_p1_sim.json` (`comparaison-p1-sim-2`,
  MODULATIONS.md §7), un tour (740 images), graine de canal 1. **Chaque condition non codée n'y a
  que 6 états affichés (une visite, 0,4 s)** ; la calibration des LLR de chaque état se fait sur
  les 3 états de parité opposée ; `suite3` / `etats3` n'y forment que 2 grappes. Ses intervalles
  conservateurs sont donc larges ;
- **jeu de validation** (ajouté après relecture) : campagne `validation_sim.json`
  (`comparaison-p1-sim-validation`) = les mêmes 18 conditions non codées, **2,0 s chacune
  (30 états, une visite)**, autre graine de données (2026120399), graine de canal 2, 1 110 images.
  Les codes choisis sur le jeu de sélection y sont évalués tels quels (`--select-from`, §6.5) :
  estimation sans biais de sélection, sur 5 fois plus d'états.

Scripts et sorties : `D:/dev/VORQALUX/work/lab/phase3-codes/` (`run_sim.sh`, `tables.py`,
`validation_sim.json`) ; jeux `luma.raw` supprimés après analyse (régénérables à l'identique) :

```sh
vqlab simulate comparaison_p1_sim.json --out sim_2560x1440 --screen 1920x1080 --refresh 60 \
      --channel typical --sensor 2560x1440 --fps 30 --frames 740        # idem 1280x720
vqlab codes sim_2560x1440 --campaign comparaison_p1_sim.json --screen 1920x1080 --refresh 60 \
      --out codes_2560x1440_prbs --conds bin-c1,…,p1d3-c1-fins          # 18 conditions non codées
vqlab codes sim_2560x1440 … --out codes_2560x1440_rs --conds bin-c2-rs,…  # 14 conditions codées (§5)
vqlab codes sim_2560x1440 … --out codes_2560x1440_hist --llr hist --conds bin-c2,pam4-c1,pam4-c2,pam4-c4,pam8-c4,p0-c2,p1d2-c2,p1d3-c1,p1d3-c1-fins
vqlab simulate validation_sim.json --out val_2560x1440 --screen 1920x1080 --refresh 60 \
      --channel typical --sensor 2560x1440 --fps 30 --frames 1110 --seed 2   # idem 1280x720
vqlab codes val_2560x1440 --campaign validation_sim.json --screen 1920x1080 --refresh 60 \
      --out codes_2560x1440_val --conds bin-c1,…,p1d3-c1-fins \
      --select-from codes_2560x1440_prbs/best.json
```

Défauts : LLR `gauss`, LDPC 2 016 et 16 128 bits aux six rendements, RS(255, k) dur et à
effacements pour k = 64 … 223, entrelacements `aucun`, `etat`, `suite3`, `etats3`. Durées :
analyse ≈ 50 s par passage ; évaluation des codes ≈ 10 min par passage du jeu de sélection et
≈ 20 min par passage du jeu de validation (tous les fils).

### 6.1 Calibration : GMI contre information

Jeu de sélection. `I (MM)` = information de METRIQUES.md §5 (Miller-Madow) ; `I fine` = même
information à la résolution du modèle `hist` (§2.4).

| Condition | classe | 2560x1440: BER dur | 2560x1440: I (MM) | 2560x1440: I fine | 2560x1440: GMI gauss (s_opt) | 2560x1440: GMI hist | 1280x720: BER dur | 1280x720: I (MM) | 1280x720: I fine | 1280x720: GMI gauss (s_opt) | 1280x720: GMI hist |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `bin-c1` | * | 2,73e-01 | 0,224 | 0,224 | 0,223 (0,98) | 0,224 | 3,94e-01 | 0,043 | 0,043 | 0,046 (1,00) | 0,043 |
| `bin-c2` | * | 3,25e-02 | 0,916 | 0,916 | 0,904 (1,30) | 0,916 | 2,76e-01 | 0,221 | 0,221 | 0,220 (0,98) | 0,221 |
| `bin-c3` | * | 4,03e-06 | 1,000 | 1,000 | 1,000 (0,73) | 1,000 | 1,49e-01 | 0,537 | 0,537 | 0,523 (1,06) | 0,536 |
| `bin-c4` | * | 0,00e+00 | 1,000 | 1,000 | 1,000 (4,00) | 1,000 | 3,21e-02 | 0,914 | 0,914 | 0,903 (1,31) | 0,913 |
| `bin-c8` | * | 0,00e+00 | 1,000 | 1,000 | 1,000 (4,00) | 1,000 | 0,00e+00 | 1,000 | 1,000 | 1,000 (4,00) | 0,999 |
| `pam4-c1` | * | 3,89e-01 | 0,216 | 0,216 | 0,046 (0,51) | 0,176 | 4,53e-01 | 0,042 | 0,042 | -0,016 (0,36) | 0,034 |
| `pam4-c2` | * | 1,93e-01 | 0,990 | 0,990 | 0,796 (1,02) | 0,911 | 3,90e-01 | 0,213 | 0,213 | 0,017 (0,47) | 0,173 |
| `pam4-c4` | * | 8,32e-03 | 1,947 | 1,948 | 1,947 (0,96) | 1,947 | 1,93e-01 | 0,985 | 0,986 | 0,794 (1,02) | 0,906 |
| `pam8-c4` | * | 4,35e-02 | 2,641 | 2,642 | 2,586 (1,21) | 2,619 | 2,70e-01 | 0,989 | 0,989 | 0,674 (0,97) | 0,863 |
| `p0-c1` | B | 6,94e-02 | 0,761 | 0,762 | 0,761 (1,03) | 0,762 | 2,86e-01 | 0,196 | 0,196 | 0,195 (0,90) | 0,196 |
| `p0-c1` | E1 | 4,28e-01 | 0,028 | 0,028 | 0,021 (1,00) | 0,028 | 4,87e-01 | 0,001 | 0,001 | 0,001 (0,99) | 0,001 |
| `p0-c1` | * | 3,38e-01 | 0,211 | 0,211 | 0,206 (1,02) | 0,211 | 4,37e-01 | 0,050 | 0,050 | 0,049 (0,90) | 0,050 |
| `p0-c2` | B | 0,00e+00 | 1,000 | 1,000 | 1,000 (4,00) | 1,000 | 7,48e-02 | 0,744 | 0,744 | 0,742 (1,01) | 0,743 |
| `p0-c2` | E1 | 1,24e-01 | 0,577 | 0,578 | 0,575 (1,17) | 0,578 | 4,27e-01 | 0,027 | 0,027 | 0,021 (1,00) | 0,027 |
| `p0-c2` | * | 9,29e-02 | 0,682 | 0,684 | 0,681 (1,17) | 0,683 | 3,39e-01 | 0,206 | 0,206 | 0,201 (1,01) | 0,206 |
| `p1d2-c1` | B | 1,07e-05 | 1,000 | 1,000 | 1,000 (1,52) | 1,000 | 8,45e-02 | 0,715 | 0,716 | 0,712 (1,05) | 0,713 |
| `p1d2-c1` | E1 | 1,87e-01 | 0,376 | 0,378 | 0,366 (1,13) | 0,378 | 4,34e-01 | 0,023 | 0,023 | 0,018 (1,00) | 0,023 |
| `p1d2-c1` | E2 | 4,70e-01 | 0,006 | 0,006 | 0,003 (1,00) | 0,006 | 4,96e-01 | 0,000 | 0,000 | 0,000 (0,93) | 0,000 |
| `p1d2-c1` | * | 3,87e-01 | 0,137 | 0,138 | 0,133 (1,12) | 0,138 | 4,60e-01 | 0,048 | 0,048 | 0,046 (1,04) | 0,047 |
| `p1d2-c1-forts` | B | 3,32e-03 | 0,986 | 0,987 | 0,987 (1,01) | 0,986 | 1,21e-01 | 0,594 | 0,594 | 0,594 (1,00) | 0,593 |
| `p1d2-c1-forts` | E1 | 7,15e-02 | 0,732 | 0,739 | 0,734 (1,25) | 0,739 | 3,66e-01 | 0,084 | 0,085 | 0,083 (1,04) | 0,084 |
| `p1d2-c1-forts` | E2 | 4,11e-01 | 0,035 | 0,035 | 0,035 (1,02) | 0,035 | 4,82e-01 | 0,002 | 0,002 | 0,002 (1,00) | 0,002 |
| `p1d2-c1-forts` | * | 3,22e-01 | 0,225 | 0,227 | 0,225 (1,12) | 0,227 | 4,40e-01 | 0,052 | 0,052 | 0,052 (1,02) | 0,052 |
| `p1d2-c2` | B | 0,00e+00 | 1,000 | 1,000 | 1,000 (4,00) | 0,999 | 6,73e-05 | 1,000 | 1,000 | 0,999 (1,24) | 0,998 |
| `p1d2-c2` | E1 | 5,97e-05 | 1,000 | 1,000 | 1,000 (1,85) | 1,000 | 1,90e-01 | 0,365 | 0,367 | 0,352 (1,13) | 0,365 |
| `p1d2-c2` | E2 | 2,57e-01 | 0,223 | 0,225 | 0,146 (1,05) | 0,225 | 4,71e-01 | 0,005 | 0,005 | 0,003 (1,00) | 0,005 |
| `p1d2-c2` | * | 1,92e-01 | 0,417 | 0,419 | 0,359 (1,05) | 0,419 | 4,01e-01 | 0,117 | 0,117 | 0,113 (1,12) | 0,117 |
| `p1d3-c1` | B | 0,00e+00 | 1,000 | 1,000 | 1,000 (4,00) | 0,999 | 1,48e-04 | 0,999 | 1,000 | 0,999 (1,60) | 0,998 |
| `p1d3-c1` | E1 | 7,62e-04 | 0,996 | 0,996 | 0,995 (1,75) | 0,996 | 2,01e-01 | 0,341 | 0,343 | 0,323 (1,12) | 0,343 |
| `p1d3-c1` | E2 | 3,07e-01 | 0,155 | 0,156 | 0,075 (1,02) | 0,156 | 4,72e-01 | 0,004 | 0,005 | 0,002 (1,00) | 0,004 |
| `p1d3-c1` | E3 | 4,81e-01 | 0,002 | 0,002 | 0,001 (0,99) | 0,002 | 4,97e-01 | 0,000 | 0,000 | 0,000 (0,87) | 0,000 |
| `p1d3-c1` | * | 4,18e-01 | 0,093 | 0,093 | 0,077 (1,03) | 0,093 | 4,73e-01 | 0,029 | 0,030 | 0,028 (1,11) | 0,029 |
| `p1d3-c1-excursion` | B | 0,00e+00 | 1,000 | 1,000 | 1,000 (4,00) | 0,999 | 5,78e-05 | 1,000 | 1,000 | 1,000 (1,70) | 0,999 |
| `p1d3-c1-excursion` | E1 | 2,02e-03 | 0,990 | 0,991 | 0,989 (1,81) | 0,991 | 2,14e-01 | 0,310 | 0,313 | 0,277 (1,10) | 0,313 |
| `p1d3-c1-excursion` | E2 | 3,12e-01 | 0,162 | 0,164 | 0,064 (1,02) | 0,163 | 4,74e-01 | 0,005 | 0,005 | 0,002 (1,00) | 0,005 |
| `p1d3-c1-excursion` | E3 | 4,80e-01 | 0,002 | 0,002 | 0,001 (0,99) | 0,002 | 4,98e-01 | 0,000 | 0,000 | 0,000 (0,83) | 0,000 |
| `p1d3-c1-excursion` | * | 4,19e-01 | 0,094 | 0,094 | 0,075 (1,04) | 0,094 | 4,74e-01 | 0,029 | 0,029 | 0,027 (1,10) | 0,029 |
| `p1d3-c1-forts` | B | 1,43e-05 | 1,000 | 1,000 | 1,000 (1,12) | 0,999 | 9,57e-03 | 0,964 | 0,964 | 0,963 (1,02) | 0,962 |
| `p1d3-c1-forts` | E1 | 1,38e-04 | 0,999 | 0,999 | 0,999 (0,90) | 0,999 | 1,10e-01 | 0,606 | 0,612 | 0,605 (1,25) | 0,612 |
| `p1d3-c1-forts` | E2 | 1,61e-01 | 0,433 | 0,438 | 0,422 (1,18) | 0,437 | 4,32e-01 | 0,021 | 0,021 | 0,020 (1,01) | 0,021 |
| `p1d3-c1-forts` | E3 | 4,54e-01 | 0,009 | 0,009 | 0,009 (1,00) | 0,009 | 4,93e-01 | 0,000 | 0,000 | 0,000 (0,98) | 0,000 |
| `p1d3-c1-forts` | * | 3,71e-01 | 0,151 | 0,151 | 0,148 (1,14) | 0,151 | 4,60e-01 | 0,040 | 0,041 | 0,040 (1,14) | 0,040 |
| `p1d3-c1-fins` | B | 1,96e-02 | 0,932 | 0,932 | 0,932 (1,00) | 0,931 | 8,00e-02 | 0,716 | 0,716 | 0,715 (0,98) | 0,713 |
| `p1d3-c1-fins` | E1 | 3,15e-04 | 0,998 | 0,999 | 0,998 (0,74) | 0,998 | 7,40e-02 | 0,714 | 0,722 | 0,710 (1,20) | 0,722 |
| `p1d3-c1-fins` | E2 | 1,05e-01 | 0,612 | 0,619 | 0,611 (1,22) | 0,619 | 3,96e-01 | 0,048 | 0,049 | 0,047 (1,06) | 0,049 |
| `p1d3-c1-fins` | E3 | 4,17e-01 | 0,032 | 0,032 | 0,031 (1,02) | 0,032 | 4,86e-01 | 0,001 | 0,001 | 0,001 (1,01) | 0,001 |
| `p1d3-c1-fins` | * | 3,33e-01 | 0,200 | 0,202 | 0,199 (1,12) | 0,201 | 4,45e-01 | 0,052 | 0,052 | 0,051 (1,09) | 0,052 |

Lecture : pour le binaire et Haar, la GMI des LLR gaussiens rejoint l'information à 0,01 bit près
(`s_opt` ≈ 1 à 1,3) : un modèle gaussien par niveau suffit. Pour le PAM, le modèle gaussien perd
beaucoup (`pam4-c2` en 2560 × 1440 : GMI 0,796 contre I = 0,990 ; `pam4-c1` : 0,046 contre 0,216)
alors que l'histogramme reste proche (0,911 et 0,176) : les interférences entre cellules rendent la
loi de chaque niveau non gaussienne. Les étages fins de Haar sans information (E2/E3 de `p1d3-c1`,
< 0,16 bit) ne sont exploitables par aucun code.

Information grossière contre GMI (défaut relevé en relecture) : la GMI dépasse `I (MM)` de plus de
0,001 bit pour 18 classes sur 94 (deux capteurs), jusqu'à 0,008 bit (`p1d3-c1-fins` E1 en
1280 × 720 : I 0,7138, GMI `hist` 0,7219) ; dans tous ces cas sauf un, `I fine` rattrape la GMI
(0,7225). L'exception est `bin-c1` en 1280 × 720 : GMI `gauss` 0,0461 contre I 0,0433 et I fine
0,0435 ; le modèle gaussien lit `y` sans quantification et récupère ce que les deux histogrammes
perdent. La borne publiée (`bound_bits`, colonne « borne » du §6.2) prend le maximum.

### 6.2 Meilleur débit utile atteignable par modulation et par code (jeu de sélection)

`RS dur` = RS(255,191) en décision dure sans entrelacement (référence du mode codé) ; `meilleur` =
meilleur code de la liste sur toute la condition (code, entrelacement) ; `étages` = somme des
meilleurs codes par étage (Haar, sans intervalle) ; `I` = information (METRIQUES §5) ; `borne` =
borne d'information (§2.4). Intervalles à 95 % **conservateurs par états** (§2.7) et nombre de
grappes `m` : 6 états par condition, donc `m` = 6 (`aucun`, `etat`) ou 2 (`suite3`, `etats3`).
Conditions non codées (`prbs`) seulement. Ces « meilleurs » sont biaisés vers le haut : leur
validation est au §6.5.

| Condition | 2560x1440: I | 2560x1440: borne | 2560x1440: RS dur | 2560x1440: meilleur | 2560x1440: étages | 1280x720: I | 1280x720: borne | 1280x720: RS dur | 1280x720: meilleur | 1280x720: étages |
|---|---|---|---|---|---|---|---|---|---|---|
| `bin-c1` | 610,7 | 611,7 | 0,0 [0,0 ; 797,2] | 0 (aucun code) | - | 80,4 | 85,5 | 0,0 [0,0 ; 797,2] | 0 (aucun code) | - |
| `bin-c2` | 624,8 | 625,0 | 1,9 [0,0 ; 201,0] | 568,1 [194,5 ; 568,1] m=2 LDPC(2016,1680) etats3 | - | 99,7 | 99,8 | 0,0 [0,0 ; 184,4] | 0 (aucun code) | - |
| `bin-c3` | 302,5 | 302,5 | 223,8 [136,5 ; 223,8] | 263,5 [90,2 ; 263,5] m=2 RS(255,223) dur suite3 | - | 121,0 | 121,0 | 0,0 [0,0 ; 87,4] | 65,6 [29,5 ; 88,9] m=6 LDPC(16128,5376) etat | - |
| `bin-c4` | 170,5 | 170,5 | 125,9 [76,8 ; 125,9] | 148,1 [50,7 ; 148,1] m=2 RS(255,223) dur suite3 | - | 114,8 | 114,9 | 0,0 [0,0 ; 49,1] | 71,8 [31,3 ; 100,4] m=6 LDPC(2016,1344) etat | - |
| `bin-c8` | 42,6 | 42,6 | 30,8 [18,8 ; 30,8] | 37,0 [12,7 ; 37,0] m=2 RS(255,223) dur suite3 | - | 40,3 | 40,3 | 29,4 [17,1 ; 30,7] | 34,9 [11,9 ; 34,9] m=2 LDPC(2016,1680) etats3 | - |
| `pam4-c1` | 460,4 | 461,2 | 0,0 [0,0 ; 1 479,0] | 0 (aucun code) | - | 88,3 | 88,5 | 0,0 [0,0 ; 1 479,0] | 0 (aucun code) | - |
| `pam4-c2` | 675,1 | 675,6 | 0,0 [0,0 ; 398,6] | 340,7 [116,6 ; 340,8] m=2 LDPC(2016,504) etats3 | - | 118,9 | 119,1 | 0,0 [0,0 ; 500,3] | 0 (aucun code) | - |
| `pam4-c4` | 332,1 | 332,2 | 251,8 [151,9 ; 254,6] | 284,0 [97,2 ; 284,0] m=2 LDPC(2016,1680) suite3 | - | 135,5 | 135,6 | 0,0 [0,0 ; 99,4] | 62,4 [16,2 ; 82,6] m=2 LDPC(2016,504) suite3 | - |
| `pam8-c4` | 450,4 | 450,5 | 0,0 [0,0 ; 148,5] | 410,2 [245,3 ; 418,1] m=6 LDPC(16128,13440) etat | - | 161,9 | 161,9 | 0,0 [0,0 ; 148,5] | 0 (aucun code) | - |
| `p0-c1` | 576,1 | 576,4 | 0,0 [0,0 ; 797,2] | 452,8 [108,7 ; 1 150,5] m=6 LDPC(16128,10752) aucun | 452,8 | 125,9 | 126,2 | 0,0 [0,0 ; 797,2] | 0 (aucun code) | - |
| `p0-c2` | 465,5 | 466,7 | 125,9 [30,0 ; 322,3] | 340,5 [116,5 ; 340,8] m=2 LDPC(2016,1008) etats3 | 399,1 | 132,5 | 132,6 | 0,0 [0,0 ; 198,8] | 72,2 [12,6 ; 252,2] m=6 LDPC(2016,1344) aucun | 84,9 |
| `p1d2-c1` | 374,5 | 375,7 | 125,9 [10,3 ; 940,5] | 161,2 [37,3 ; 424,3] m=6 LDPC(16128,4032) aucun | 273,7 | 97,9 | 98,0 | 0,0 [0,0 ; 797,2] | 52,9 [2,9 ; 594,0] m=6 LDPC(2016,1008) aucun | 56,6 |
| `p1d2-c1-forts` | 614,6 | 619,8 | 125,9 [10,3 ; 940,5] | 433,1 [100,8 ; 1 134,3] m=6 LDPC(16128,10752) aucun | 482,8 | 92,1 | 92,4 | 0,0 [0,0 ; 797,2] | 34,8 [0,5 ; 920,3] m=2 LDPC(2016,1008) suite3 | 37,7 |
| `p1d2-c2` | 284,6 | 285,5 | 125,9 [30,0 ; 322,3] | 169,8 [103,5 ; 169,8] m=6 LDPC(16128,4032) etat | 148,1 | 49,2 | 49,3 | 9,8 [0,3 ; 210,4] | 12,5 [0,2 ; 306,9] m=2 RS(255,170) dur suite3 | 19,3 |
| `p1d3-c1` | 252,3 | 253,3 | 125,9 [10,3 ; 940,5] | 147,0 [12,0 ; 1 098,0] m=6 RS(255,223) dur aucun | 148,1 | 72,8 | 73,0 | 22,4 [0,4 ; 824,2] | 22,8 [0,1 ; 1 358,7] m=2 RS(255,191) eff suite3 | 34,0 |
| `p1d3-c1-excursion` | 255,5 | 256,6 | 125,9 [10,3 ; 940,5] | 147,0 [12,0 ; 1 098,0] m=6 RS(255,223) dur aucun | 148,1 | 73,6 | 73,9 | 24,7 [0,5 ; 826,9] | 25,6 [0,4 ; 961,6] m=6 RS(255,223) dur aucun | 31,8 |
| `p1d3-c1-forts` | 410,9 | 413,1 | 125,9 [10,3 ; 940,5] | 182,1 [37,6 ; 538,0] m=6 LDPC(16128,5376) aucun | 315,4 | 83,0 | 83,6 | 11,2 [0,1 ; 810,8] | 30,3 [1,0 ; 567,7] m=6 LDPC(2016,1008) aucun | 45,7 |
| `p1d3-c1-fins` | 545,0 | 549,7 | 115,2 [8,7 ; 929,0] | 339,6 [81,5 ; 862,8] m=6 LDPC(16128,8064) aucun | 396,9 | 70,1 | 70,9 | 0,0 [0,0 ; 667,0] | 35,4 [1,3 ; 479,6] m=4 LDPC(2016,1008) aucun | 41,5 |

Avec `--llr hist` (2560 × 1440, même jeu, SIMULATION) : `pam4-c2` passe de 340,7 à **454,5**
[155,6 ; 454,5] (m = 2) Kio/s (LDPC(2016,672), `etats3`), `p1d2-c2` de 169,8 à 226,4, `pam8-c4` de
410,2 à 418,4 ; `bin-c2`, `pam4-c4`, `p0-c2`, `p1d3-c1` et `p1d3-c1-fins` sont inchangés (à
1,5 Kio/s près), `pam4-c1` reste à 0. Ces gains `hist` n'ont PAS été rejoués sur le jeu de
validation (NOT RUN). Les conditions codées (bits émis = mots RS, 18 états au lieu de 6,
`best.csv` de `codes_*_rs`) redonnent les mêmes ordres de grandeur que leurs jumelles non codées :
en 2560 × 1440, `bin-c2-rs` 568,1 [346,3 ; 568,1] (m = 6), `pam8-c4-rs` 417,0 [342,5 ; 418,3]
(m = 18), `p0-c2-rs` 340,8 [207,8 ; 340,8] (m = 6) Kio/s ; en 1280 × 720, `bin-c4-rs` 100,5
[75,9 ; 109,6] (m = 18).

### 6.3 Entrelacement

Meilleur code par entrelacement (Kio/s, toute la condition). Comparer `aucun` à `etat` et `suite3`
à `etats3` (même empaquetage) ; `aucun` → `suite3` est l'effet du seul empaquetage (§2.6).

| Condition | 2560x1440 aucun | 2560x1440 etat | 2560x1440 suite3 | 2560x1440 etats3 | 1280x720 aucun | 1280x720 etat | 1280x720 suite3 | 1280x720 etats3 |
|---|---|---|---|---|---|---|---|---|
| `bin-c1` | 0,0 | 0,0 | 0,0 | 0,0 | 0,0 | 0,0 | 0,0 | 0,0 |
| `bin-c2` | 566,0 | 566,0 | 566,0 | 568,1 | 0,0 | 0,0 | 0,0 | 0,0 |
| `bin-c3` | 261,3 | 261,3 | 263,5 | 263,5 | 57,6 | 65,6 | 58,2 | 50,2 |
| `bin-c4` | 147,0 | 147,0 | 148,1 | 148,1 | 71,3 | 71,8 | 70,2 | 69,7 |
| `bin-c8` | 35,9 | 35,9 | 37,0 | 37,0 | 30,5 | 31,3 | 31,0 | 34,9 |
| `pam4-c1` | 0,0 | 0,0 | 0,0 | 0,0 | 0,0 | 0,0 | 0,0 | 0,0 |
| `pam4-c2` | 339,6 | 340,4 | 339,6 | 340,7 | 0,0 | 0,0 | 0,0 | 0,0 |
| `pam4-c4` | 283,0 | 283,0 | 284,0 | 284,0 | 62,3 | 58,0 | 62,4 | 41,8 |
| `pam8-c4` | 381,6 | 410,2 | 383,0 | 397,9 | 0,0 | 0,0 | 0,0 | 0,0 |
| `p0-c1` | 452,8 | 0,0 | 439,7 | 0,0 | 0,0 | 0,0 | 0,0 | 0,0 |
| `p0-c2` | 268,2 | 339,6 | 273,2 | 340,5 | 72,2 | 0,0 | 69,7 | 0,0 |
| `p1d2-c1` | 161,2 | 0,0 | 156,3 | 0,0 | 52,9 | 0,0 | 51,8 | 0,0 |
| `p1d2-c1-forts` | 433,1 | 0,0 | 423,3 | 0,0 | 34,4 | 0,0 | 34,8 | 0,0 |
| `p1d2-c2` | 147,0 | 169,8 | 147,0 | 169,8 | 12,3 | 0,0 | 12,5 | 0,0 |
| `p1d3-c1` | 147,0 | 0,0 | 145,9 | 0,0 | 22,4 | 0,0 | 22,8 | 0,0 |
| `p1d3-c1-excursion` | 147,0 | 0,0 | 145,9 | 0,0 | 25,6 | 0,0 | 25,0 | 0,0 |
| `p1d3-c1-forts` | 182,1 | 0,0 | 182,1 | 0,0 | 30,3 | 0,0 | 30,0 | 0,0 |
| `p1d3-c1-fins` | 339,6 | 0,0 | 327,3 | 0,0 | 35,4 | 0,0 | 34,4 | 0,0 |

À code fixé (le meilleur de la condition au §6.2), taux d'erreur de bloc (corrects / décodés,
blocs affichés) :

| Condition | capteur | code | aucun | etat | suite3 | etats3 |
|---|---|---|---|---|---|---|
| `bin-c2` | 2560x1440 | LDPC(2016,1680) | 0,009 (1094/1104, 1104 aff.) | 0,002 (1102/1104, 1104 aff.) | 0,011 (1096/1108, 1108 aff.) | 0,000 (1108/1108, 1108 aff.) |
| `bin-c3` | 2560x1440 | RS(255,223) dur | 0,000 (480/480, 480 aff.) | 0,000 (480/480, 480 aff.) | 0,000 (484/484, 484 aff.) | 0,000 (484/484, 484 aff.) |
| `bin-c4` | 2560x1440 | RS(255,223) dur | 0,000 (270/270, 270 aff.) | 0,000 (270/270, 270 aff.) | 0,000 (272/272, 272 aff.) | 0,000 (272/272, 272 aff.) |
| `bin-c8` | 2560x1440 | RS(255,223) dur | 0,000 (66/66, 66 aff.) | 0,000 (66/66, 66 aff.) | 0,000 (68/68, 68 aff.) | 0,000 (68/68, 68 aff.) |
| `pam4-c2` | 2560x1440 | LDPC(2016,504) | 0,005 (2204/2214, 2214 aff.) | 0,000 (2213/2214, 2214 aff.) | 0,006 (2202/2216, 2216 aff.) | 0,000 (2215/2216, 2216 aff.) |
| `pam4-c4` | 2560x1440 | LDPC(2016,1680) | 0,000 (552/552, 552 aff.) | 0,000 (552/552, 552 aff.) | 0,000 (554/554, 554 aff.) | 0,000 (554/554, 554 aff.) |
| `pam8-c4` | 2560x1440 | LDPC(16128,13440) | 0,363 (65/102, 102 aff.) | 0,020 (100/102, 102 aff.) | 0,353 (66/102, 102 aff.) | 0,049 (97/102, 102 aff.) |
| `p0-c1` | 2560x1440 | LDPC(16128,10752) | 0,750 (138/552, 552 aff.) | 1,000 (0/276, 552 aff.) | 0,758 (134/554, 554 aff.) | 1,000 (0/277, 554 aff.) |
| `p0-c2` | 2560x1440 | LDPC(2016,1008) | 0,251 (827/1104, 1104 aff.) | 0,001 (1103/1104, 1104 aff.) | 0,255 (825/1108, 1108 aff.) | 0,001 (1107/1108, 1108 aff.) |
| `p1d2-c1` | 2560x1440 | LDPC(16128,4032) | 0,763 (131/552, 552 aff.) | 1,000 (0/276, 552 aff.) | 0,771 (127/554, 554 aff.) | 1,000 (0/277, 554 aff.) |
| `p1d2-c1-forts` | 2560x1440 | LDPC(16128,10752) | 0,761 (132/552, 552 aff.) | 1,000 (0/276, 552 aff.) | 0,767 (129/554, 554 aff.) | 1,000 (0/277, 554 aff.) |
| `p1d2-c2` | 2560x1440 | LDPC(16128,4032) | 0,783 (30/138, 138 aff.) | 0,000 (138/138, 138 aff.) | 0,783 (30/138, 138 aff.) | 0,000 (138/138, 138 aff.) |
| `p1d3-c1` | 2560x1440 | RS(255,223) dur | 0,938 (270/4380, 4380 aff.) | 1,000 (0/4380, 4380 aff.) | 0,939 (266/4380, 4380 aff.) | 1,000 (0/4380, 4380 aff.) |
| `p1d3-c1-excursion` | 2560x1440 | RS(255,223) dur | 0,938 (270/4380, 4380 aff.) | 1,000 (0/4380, 4380 aff.) | 0,939 (266/4380, 4380 aff.) | 1,000 (0/4380, 4380 aff.) |
| `p1d3-c1-forts` | 2560x1440 | LDPC(16128,5376) | 0,799 (111/552, 552 aff.) | 1,000 (0/276, 552 aff.) | 0,800 (111/554, 554 aff.) | 1,000 (0/277, 554 aff.) |
| `p1d3-c1-fins` | 2560x1440 | LDPC(16128,8064) | 0,750 (138/552, 552 aff.) | 1,000 (0/276, 552 aff.) | 0,760 (133/554, 554 aff.) | 1,000 (0/277, 554 aff.) |
| `bin-c3` | 1280x720 | LDPC(16128,5376) | 0,583 (25/60, 60 aff.) | 0,333 (40/60, 60 aff.) | 0,583 (25/60, 60 aff.) | 0,500 (30/60, 60 aff.) |
| `bin-c4` | 1280x720 | LDPC(2016,1344) | 0,438 (155/276, 276 aff.) | 0,366 (175/276, 276 aff.) | 0,464 (148/276, 276 aff.) | 0,500 (138/276, 276 aff.) |
| `bin-c8` | 1280x720 | LDPC(2016,1680) | 0,182 (54/66, 66 aff.) | 0,076 (61/66, 66 aff.) | 0,235 (52/68, 68 aff.) | 0,000 (68/68, 68 aff.) |
| `pam4-c4` | 1280x720 | LDPC(2016,504) | 0,266 (405/552, 552 aff.) | 0,317 (377/552, 552 aff.) | 0,267 (406/554, 554 aff.) | 0,520 (266/554, 554 aff.) |
| `p0-c2` | 1280x720 | LDPC(2016,1344) | 0,841 (176/1104, 1104 aff.) | 1,000 (0/276, 1104 aff.) | 0,847 (170/1108, 1108 aff.) | 1,000 (0/277, 1108 aff.) |
| `p1d2-c1` | 1280x720 | LDPC(2016,1008) | 0,961 (155/4000, 4434 aff.) | 1,000 (0/267, 4434 aff.) | 0,962 (152/4000, 4434 aff.) | 1,000 (0/267, 4434 aff.) |
| `p1d2-c1-forts` | 1280x720 | LDPC(2016,1008) | 0,975 (101/4000, 4434 aff.) | 1,000 (0/267, 4434 aff.) | 0,975 (102/4000, 4434 aff.) | 1,000 (0/267, 4434 aff.) |
| `p1d2-c2` | 1280x720 | RS(255,170) dur | 0,973 (29/1092, 1092 aff.) | 1,000 (0/1092, 1092 aff.) | 0,973 (30/1094, 1094 aff.) | 1,000 (0/1094, 1094 aff.) |
| `p1d3-c1` | 1280x720 | RS(255,191) eff | 0,989 (48/4380, 4380 aff.) | 1,000 (0/4380, 4380 aff.) | 0,989 (49/4380, 4380 aff.) | 1,000 (0/4380, 4380 aff.) |
| `p1d3-c1-excursion` | 1280x720 | RS(255,223) dur | 0,989 (47/4380, 4380 aff.) | 1,000 (0/4380, 4380 aff.) | 0,989 (46/4380, 4380 aff.) | 1,000 (0/4380, 4380 aff.) |
| `p1d3-c1-forts` | 1280x720 | LDPC(2016,1008) | 0,978 (89/4000, 4428 aff.) | 1,000 (0/267, 4428 aff.) | 0,978 (88/4000, 4432 aff.) | 1,000 (0/267, 4432 aff.) |
| `p1d3-c1-fins` | 1280x720 | LDPC(2016,1008) | 0,974 (115/2952, 4428 aff.) | 1,000 (0/269, 4428 aff.) | 0,975 (101/4000, 4432 aff.) | 1,000 (0/267, 4432 aff.) |

Lecture (SIMULATION, jeu de sélection) :

- **Empaquetage** : à taux d'erreur nul, `suite3` et `etats3` affichent quelques blocs de plus
  que `aucun` et `etat` (`bin-c3` : 484 contre 480 blocs RS(255,223), `bin-c4` 272 contre 270,
  `bin-c8` 68 contre 66). Les « meilleurs codes » `RS(255,223) … etats3` de la première version
  pour `bin-c3`, `bin-c4` et `bin-c8` venaient de là ; ils sont désormais `suite3` (premier à
  égalité), et le gain (+0,8 à +3 %) n'est pas un effet d'entrelacement.
- **Permutation, 2560 × 1440** : à empaquetage égal, elle réduit le taux d'erreur de bloc quand
  les erreurs sont groupées : `bin-c2` LDPC(2016,1680) 0,009 → 0,002 (`aucun` → `etat`) et 0,011
  → 0,000 (`suite3` → `etats3`) ; `pam8-c4` LDPC(16128,13440) 0,363 → 0,020 et 0,353 → 0,049 ;
  `p0-c2` LDPC(2016,1008) 0,251 → 0,001 ; `pam4-c2` LDPC(2016,504) 0,005 → 0,000. En débit utile,
  le gain n'est net que pour `pam8-c4` (381,6 → 410,2), `p0-c2` (268,2 → 339,6) et `p1d2-c2`
  (147,0 → 169,8) ; ailleurs, < 1 %. Avec 6 états (2 grappes en `suite3` / `etats3`), aucune de
  ces différences de BLER n'est établie sur le jeu de sélection. Le jeu de validation (30 états)
  les reproduit dans le même sens, et les établit pour trois conditions (intervalles
  conservateurs disjoints, `aucun` → `etat`, m = 30) : `pam8-c4` LDPC(16128,13440) 365/510 →
  510/510 (BLER [0,155 ; 0,463] → [0 ; 0,114]), `p0-c2` LDPC(2016,1008) 2 982/4 000 → 4 000/4 000
  ([0,133 ; 0,432] → [0 ; 0,114]), `p1d2-c2` LDPC(16128,4032) 154/690 → 690/690 ; pour `bin-c2`
  (3 945 → 3 999 sur 4 000) et `pam4-c2` (3 988 → 3 999), même sens, non établi.
- **Permutation, 1280 × 720** : elle aide le binaire (`bin-c3` 0,583 → 0,333, `bin-c4`
  0,438 → 0,366, `bin-c8` 0,182 → 0,076 et 0,235 → 0,000) et nuit à `pam4-c4` (0,266 → 0,317 et
  0,267 → 0,520).
- **Haar** : la classe `*` permutée mélange dans chaque mot les étages grossiers fiables et les
  étages fins sans information, et plus rien ne décode (0 sur le premier lot de 267 à 277 blocs) ;
  les codes doivent alors être **par étage** (colonne « étages »), ou l'ordre naturel conservé
  (`aucun` / `suite3` : les mots restent dans un étage). Exception : `p1d2-c2` en 2560 × 1440, où
  l'étage E2 garde 0,22 bit et où le mélange au rendement 1/4 (169,8) bat la somme par étage
  (148,1).

### 6.4 Ce que cela change pour les objectifs (SIMULATION seulement)

Décomposition du gain sur toute la condition (classe `*`, Kio/s, jeu de sélection) : référence du
mode codé, puis meilleur RS dur (rendement et entrelacement choisis), meilleur RS à effacements
guidés, meilleur LDPC souple.

| Condition | capteur | RS(255,191) dur `aucun` | meilleur RS dur | meilleur RS à effacements | meilleur LDPC |
|---|---|---|---|---|---|
| `bin-c2` | 2560 × 1440 | 1,9 | 269,8 (RS(255,127) dur etats3) | 328,0 (RS(255,127) eff etats3) | 568,1 (LDPC(2016,1680) etats3) |
| `bin-c2` | 1280 × 720 | 0,0 | 0 | 0 | 0 |
| `bin-c3` | 2560 × 1440 | 223,8 | 263,5 (RS(255,223) dur suite3) | 263,5 (RS(255,223) eff suite3) | 251,2 (LDPC(2016,1680) suite3) |
| `bin-c3` | 1280 × 720 | 0,0 | 0 | 0 | 65,6 (LDPC(16128,5376) etat) |
| `bin-c4` | 2560 × 1440 | 125,9 | 148,1 (RS(255,223) dur suite3) | 148,1 (RS(255,223) eff suite3) | 141,5 (LDPC(2016,1680) aucun) |
| `bin-c4` | 1280 × 720 | 0,0 | 38,8 (RS(255,85) dur suite3) | 45,3 (RS(255,127) eff suite3) | 71,8 (LDPC(2016,1344) etat) |
| `pam4-c2` | 2560 × 1440 | 0,0 | 0 | 0 | 340,7 (LDPC(2016,504) etats3) |
| `pam4-c2` | 1280 × 720 | 0,0 | 0 | 0 | 0 |
| `pam4-c4` | 2560 × 1440 | 251,8 | 257,9 (RS(255,213) dur etat) | 265,7 (RS(255,213) eff etat) | 284,0 (LDPC(2016,1680) suite3) |
| `pam4-c4` | 1280 × 720 | 0,0 | 0 | 0 | 62,4 (LDPC(2016,504) suite3) |
| `pam8-c4` | 2560 × 1440 | 0,0 | 151,3 (RS(255,85) dur etats3) | 169,8 (RS(255,85) eff etats3) | 410,2 (LDPC(16128,13440) etat) |
| `pam8-c4` | 1280 × 720 | 0,0 | 0 | 0 | 0 |
| `p0-c1` | 2560 × 1440 | 0,0 | 8,0 (RS(255,64) dur aucun) | 55,8 (RS(255,64) eff aucun) | 452,8 (LDPC(16128,10752) aucun) |
| `p0-c1` | 1280 × 720 | 0,0 | 0 | 0 | 0 |
| `p0-c2` | 2560 × 1440 | 125,9 | 147,5 (RS(255,223) dur suite3) | 147,5 (RS(255,223) eff suite3) | 340,5 (LDPC(2016,1008) etats3) |
| `p0-c2` | 1280 × 720 | 0,0 | 0,3 (RS(255,64) dur aucun) | 4,7 (RS(255,64) eff aucun) | 72,2 (LDPC(2016,1344) aucun) |
| `p1d2-c1-forts` | 2560 × 1440 | 125,9 | 140,5 (RS(255,223) dur suite3) | 142,1 (RS(255,223) eff suite3) | 433,1 (LDPC(16128,10752) aucun) |
| `p1d2-c1-forts` | 1280 × 720 | 0,0 | 0 | 0 | 34,8 (LDPC(2016,1008) suite3) |
| `p1d3-c1-fins` | 2560 × 1440 | 115,2 | 123,0 (RS(255,223) dur suite3) | 124,0 (RS(255,191) eff aucun) | 339,6 (LDPC(16128,8064) aucun) |
| `p1d3-c1-fins` | 1280 × 720 | 0,0 | 2,5 (RS(255,64) dur aucun) | 6,2 (RS(255,64) eff aucun) | 35,4 (LDPC(2016,1008) aucun) |

Une partie du gain ne demande pas de décodage souple : choisir le rendement et entrelacer suffit à
faire passer `bin-c2` de 1,9 à 269,8 Kio/s en RS dur ; les effacements guidés par la fiabilité
ajoutent peu (328,0) ; le LDPC souple fait le reste (568,1). Sur les canaux presque sans erreur
(`bin-c3`, `bin-c4` en 2560 × 1440), RS(255,223) gagne parce que la liste LDPC s'arrête au
rendement 5/6 (0,833 contre 0,875) : un LDPC de rendement plus élevé n'a pas été construit.

Conclusions, reprises après relecture. Les débits cités sont les estimations **sans biais de
sélection** du jeu de validation (§6.5 : code choisi sur le jeu de sélection, évalué sur un jeu
indépendant de 30 états), avec l'intervalle conservateur par états ; la première version les
appuyait sur des intervalles « par grappes » qui, avec 2 à 6 grappes toutes réussies, se
réduisaient à ceux des blocs indépendants (§2.7).

- **Le classement par `utile_final` avec RS(255,191) dur était dominé par le code.** En
  2560 × 1440 (validation) : `bin-c2` 1,9 → **567,8** [410,0 ; 568,1] Kio/s, `pam8-c4` 0 →
  418,4 [370,9 ; 418,4], `p0-c1` 0 → 451,5 [234,1 ; 772,0], `p1d2-c1-forts` 125,9 → 435,8
  [222,9 ; 755,3] (482,8 par étage), `p1d3-c1-fins` 115,2 → 339,1 [175,9 ; 579,5] (396,0 par
  étage). Rendement du codage (`util/I`, jeu de sélection) 0,50 à 0,91 en 2560 × 1440 et 0,39 à
  0,86 en 1280 × 720 (conditions décodées), au lieu de 0 à 0,76 avec RS(255,191) dur ; `util/B`
  ne diffère de `util/I` que de 0,01 au plus.
- **100 Kio/s** : en 2560 × 1440, 15 des 18 conditions non codées l'atteignent en estimation
  ponctuelle (pas `bin-c1`, `pam4-c1`, ni `bin-c8`, plafonné à 37 par son débit brut) ; la borne
  basse conservatrice de validation dépasse 100 pour 11 d'entre elles (`bin-c2`, `bin-c3`,
  `bin-c4`, `pam4-c2`, `pam4-c4`, `pam8-c4`, `p0-c1`, `p0-c2`, `p1d2-c1-forts`, `p1d2-c2`,
  `p1d3-c1-fins`). En 1280 × 720, **aucune** : la meilleure en validation est `bin-c4`, 91,1
  [73,0 ; 99,9] avec le code choisi (LDPC(2016,1344) `etat`) ; `bin-c4-rs` (données RS, jeu de
  sélection) donnait 100,5 [75,9 ; 109,6].
- **500 Kio/s** : seul `bin-c2` en 2560 × 1440 l'atteint en estimation ponctuelle (validation
  567,8 Kio/s, LDPC(2016,1680) `etats3`), mais **la borne basse conservatrice (410,0, m = 10) ne
  l'établit pas**. Sur le jeu de validation, d'autres codes de `bin-c2` ont une borne basse
  au-dessus de 500 (LDPC(16128,13440) `aucun` ou `etat` : 566,0 [501,8 ; 566,0], m = 30), mais ce
  choix est fait APRÈS avoir vu ces données : il faudrait un troisième jeu pour le confirmer (NOT
  RUN). `p1d2-c1-forts` par étage (482,8) et `p0-c1` (451,5) restent en dessous.
- **1 024 Kio/s** : aucune condition, à aucune résolution. L'information elle-même ne dépasse
  1 024 Kio/s qu'en 3840 × 2160 dans MODULATIONS.md §8.2 (`bin-c1` 1 541, `pam4-c2` 1 107…),
  résolution non rejouée ici (jeu de 6 Gio, au-delà du budget disque de cette tâche : NOT RUN).
  Le 3840 × 2160 de CETTE campagne (écran 1920 × 1080) reste NOT RUN ; celui de la campagne de
  séance (écran A, étape A-d1 simulée) est au §10.
- **Comparaison des familles (directive)** : en 2560 × 1440 (validation), le meilleur binaire
  (`bin-c2`, 567,8 [410,0 ; 568,1]) devance en estimation ponctuelle le meilleur Haar
  (`p1d2-c1-forts` par étage 482,8, sans intervalle ; `p0-c1` 451,5 [234,1 ; 772,0]) et le
  meilleur PAM (`pam8-c4` 418,4 [370,9 ; 418,4] ; `pam4-c2` en `hist` 454,5 sur le seul jeu de
  sélection), mais les intervalles conservateurs se recouvrent : **aucun classement n'est établi**.
  En 1280 × 720 (validation), le binaire (`bin-c4` 91,1 [73,0 ; 99,9], `bin-c3` 76,1) devance Haar
  par étage (`p0-c2` 71,2 ; 60,0 [23,8 ; 134,0] avec un seul code) et le PAM (`pam4-c4` 61,1
  [35,1 ; 76,8]). **Correction** : la première version annonçait l'inverse en 1280 × 720 (`p0-c2`
  par étage 84,9 devant `bin-c4` 71,8) ; c'étaient des maxima du jeu de sélection, et le jeu de
  validation inverse l'ordre. Une **même** émission ne sert pas encore les deux récepteurs :
  `bin-c2` (567,8) tombe à 0 en 720 ; `p0-c2` livre 399,1 / 71,2 (par étage), `bin-c4` 148,1 /
  91,1 (avec des codes différents aux deux résolutions, ce qu'une seule émission ne permet pas).
  Aucun avantage propre des ondelettes n'est démontré ici (simulation, une campagne et son jeu de
  validation).

### 6.5 Validation sur un jeu indépendant (sélection → validation)

Pour chaque condition, le code et l'entrelacement retenus sur le jeu de sélection (6 états) sont
évalués tels quels sur le jeu de validation (30 états, autres données, autre bruit de canal),
`heldout.csv`. Intervalles conservateurs par états ; `m` = grappes (30 en `aucun` / `etat`, 10 en
`suite3` / `etats3` ; 28 quand des états de la visite n'ont pas été observés). « Étages » : codes
choisis par étage sur le jeu de sélection, sommés sur celui de validation. Dernière colonne : le
meilleur code choisi sur le jeu de validation lui-même (biaisé vers le haut), pour mesurer le
biais de sélection.

| Condition | capteur | choix (jeu de sélection) | estimation sur le jeu de sélection [IC cons.] m | validation [IC cons.] m | étages (sélection → validation) | meilleur du jeu de validation |
|---|---|---|---|---|---|---|
| `bin-c1` | 2560 × 1440 | aucun code | 0 | 0 | - | 0,0 |
| `bin-c2` | 2560 × 1440 | LDPC(2016,1680) etats3 | 568,1 [194,5 ; 568,1] m=2 | 567,8 [410,0 ; 568,1] m=10 | - | 567,8 |
| `bin-c3` | 2560 × 1440 | RS(255,223) dur suite3 | 263,5 [90,2 ; 263,5] m=2 | 246,0 [167,4 ; 261,2] m=10 | - | 246,0 |
| `bin-c4` | 2560 × 1440 | RS(255,223) dur suite3 | 148,1 [50,7 ; 148,1] m=2 | 148,1 [107,0 ; 148,1] m=10 | - | 148,1 |
| `bin-c8` | 2560 × 1440 | RS(255,223) dur suite3 | 37,0 [12,7 ; 37,0] m=2 | 36,9 [26,6 ; 36,9] m=10 | - | 36,9 |
| `pam4-c1` | 2560 × 1440 | aucun code | 0 | 0 | - | 0,0 |
| `pam4-c2` | 2560 × 1440 | LDPC(2016,504) etats3 | 340,7 [116,6 ; 340,8] m=2 | 340,7 [246,0 ; 340,8] m=10 | - | 340,7 |
| `pam4-c4` | 2560 × 1440 | LDPC(2016,1680) suite3 | 284,0 [97,2 ; 284,0] m=2 | 284,0 [205,2 ; 284,0] m=10 | - | 284,0 |
| `pam8-c4` | 2560 × 1440 | LDPC(16128,13440) etat | 410,2 [245,3 ; 418,1] m=6 | 418,4 [370,9 ; 418,4] m=30 | - | 418,4 |
| `p0-c1` | 2560 × 1440 | LDPC(16128,10752) aucun | 452,8 [108,7 ; 1 150,5] m=6 | 451,5 [234,1 ; 772,0] m=30 | 452,8 → 451,5 | 452,8 |
| `p0-c2` | 2560 × 1440 | LDPC(2016,1008) etats3 | 340,5 [116,5 ; 340,8] m=2 | 340,8 [246,2 ; 340,8] m=10 | 399,1 → 399,1 | 399,1 |
| `p1d2-c1` | 2560 × 1440 | LDPC(16128,4032) aucun | 161,2 [37,3 ; 424,3] m=6 | 163,4 [83,6 ; 283,2] m=30 | 273,7 → 273,4 | 273,6 |
| `p1d2-c1-forts` | 2560 × 1440 | LDPC(16128,10752) aucun | 433,1 [100,8 ; 1 134,3] m=6 | 435,8 [222,9 ; 755,3] m=30 | 482,8 → 482,8 | 482,8 |
| `p1d2-c2` | 2560 × 1440 | LDPC(16128,4032) etat | 169,8 [103,5 ; 169,8] m=6 | 169,8 [150,5 ; 169,8] m=30 | 148,1 → 148,1 | 169,8 |
| `p1d3-c1` | 2560 × 1440 | RS(255,223) dur aucun | 147,0 [12,0 ; 1 098,0] m=6 | 145,8 [38,4 ; 490,8] m=30 | 148,1 → 146,9 | 146,9 |
| `p1d3-c1-excursion` | 2560 × 1440 | RS(255,223) dur aucun | 147,0 [12,0 ; 1 098,0] m=6 | 147,0 [38,9 ; 492,4] m=30 | 148,1 → 148,0 | 148,1 |
| `p1d3-c1-forts` | 2560 × 1440 | LDPC(16128,5376) aucun | 182,1 [37,6 ; 538,0] m=6 | 186,0 [89,4 ; 343,3] m=30 | 315,4 → 314,8 | 315,1 |
| `p1d3-c1-fins` | 2560 × 1440 | LDPC(16128,8064) aucun | 339,6 [81,5 ; 862,8] m=6 | 339,1 [175,9 ; 579,5] m=30 | 396,9 → 396,0 | 396,9 |
| `bin-c1` | 1280 × 720 | aucun code | 0 | 0 | - | 0,0 |
| `bin-c2` | 1280 × 720 | aucun code | 0 | 0 | - | 0,0 |
| `bin-c3` | 1280 × 720 | LDPC(16128,5376) etat | 65,6 [29,5 ; 88,9] m=6 | 76,1 [59,9 ; 85,0] m=28 | - | 77,7 |
| `bin-c4` | 1280 × 720 | LDPC(2016,1344) etat | 71,8 [31,3 ; 100,4] m=6 | 91,1 [73,0 ; 99,9] m=28 | - | 97,2 |
| `bin-c8` | 1280 × 720 | LDPC(2016,1680) etats3 | 34,9 [11,9 ; 34,9] m=2 | 20,2 [10,3 ; 28,5] m=10 | - | 25,5 |
| `pam4-c1` | 1280 × 720 | aucun code | 0 | 0 | - | 0,0 |
| `pam4-c2` | 1280 × 720 | aucun code | 0 | 0 | - | 0,0 |
| `pam4-c4` | 1280 × 720 | LDPC(2016,504) suite3 | 62,4 [16,2 ; 82,6] m=2 | 61,1 [35,1 ; 76,8] m=10 | - | 61,1 |
| `pam8-c4` | 1280 × 720 | aucun code | 0 | 0 | - | 0,0 |
| `p0-c1` | 1280 × 720 | aucun code | 0 | 0 | - | 0,0 |
| `p0-c2` | 1280 × 720 | LDPC(2016,1344) aucun | 72,2 [12,6 ; 252,2] m=6 | 60,0 [23,8 ; 134,0] m=30 | 84,9 → 71,2 | 71,2 |
| `p1d2-c1` | 1280 × 720 | LDPC(2016,1008) aucun | 52,9 [2,9 ; 594,0] m=6 | 52,5 [10,3 ; 237,6] m=30 | 56,6 → 65,4 | 65,4 |
| `p1d2-c1-forts` | 1280 × 720 | LDPC(2016,1008) suite3 | 34,8 [0,5 ; 920,3] m=2 | 42,3 [2,8 ; 448,4] m=10 | 37,7 → 48,5 | 48,5 |
| `p1d2-c2` | 1280 × 720 | RS(255,170) dur suite3 | 12,5 [0,2 ; 306,9] m=2 | 19,7 [1,8 ; 152,6] m=10 | 19,3 → 33,7 | 38,5 |
| `p1d3-c1` | 1280 × 720 | RS(255,191) eff suite3 | 22,8 [0,1 ; 1 358,7] m=2 | 18,0 [0,4 ; 592,5] m=10 | 34,0 → 25,5 | 26,8 |
| `p1d3-c1-excursion` | 1280 × 720 | RS(255,223) dur aucun | 25,6 [0,4 ; 961,6] m=6 | 19,2 [1,1 ; 303,6] m=30 | 31,8 → 13,2 | 20,1 |
| `p1d3-c1-forts` | 1280 × 720 | LDPC(2016,1008) aucun | 30,3 [1,0 ; 567,7] m=6 | 39,4 [6,3 ; 216,4] m=28 | 45,7 → 54,2 | 54,2 |
| `p1d3-c1-fins` | 1280 × 720 | LDPC(2016,1008) aucun | 35,4 [1,3 ; 479,6] m=4 | 41,9 [7,0 ; 221,9] m=30 | 41,5 → 50,2 | 50,6 |

Lecture : en 2560 × 1440, les estimations du jeu de sélection se confirment à ≈ 2 % près, sauf
`bin-c3` (263,5 → 246,0, − 7 %) ; le biais de sélection y est faible parce que la plupart des meilleurs
codes décodent tous leurs blocs. En 1280 × 720, près des seuils, l'écart est grand dans les deux
sens : `bin-c8` 34,9 → 20,2, `p0-c2` 72,2 → 60,0 (par étage 84,9 → 71,2), `p1d3-c1-excursion` par
étage 31,8 → 13,2, mais `bin-c4` 71,8 → 91,1 et `bin-c3` 65,6 → 76,1. Les conclusions du §6.4
s'appuient sur la validation.

## 7. Hypothèses et limites

- **Brouillage (EXIGENCE)** : l'équivalence « mot nul » n'est exacte que pour un émetteur qui
  brouille chaque mot par une séquence pseudo-aléatoire connue (§2.1) ; un canal dépendant des
  données (interférences entre cellules, non-linéarités, asymétrie des niveaux) voit alors des
  bits de statistiques PRBS, comme ici. Pour un émetteur SANS brouillage, l'estimation peut être
  fausse de presque 100 points de taux d'erreur de bloc (contre-exemple chiffré du §2.1 : 0,87
  prédit contre 0,008 ou 0,98 selon le message). Les chiffres de ce document ne valent donc que si
  le protocole de transport impose ce brouillage par mot.
- **Calibration** : les LLR sont estimés avec les bits connus des états de parité opposée. Un vrai
  récepteur devrait les estimer sur les pilotes ou par décision rétroactive : écart non mesuré.
  Un modèle commun à tout l'état ignore la variation spatiale (vignettage, bords) ; un modèle par
  zone ferait mieux.
- **Meilleure observation seulement** : pas d'union des observations d'un même état ni de
  combinaison souple (§5 : jusqu'à 16 % de blocs en moins qu'`analyze` à 1280 × 720).
- **Effets de bord** : bits de fin d'état (moins d'un mot) perdus ; `etatsK` reconstitue les visites
  depuis les occurrences observées.
- **Pas d'identité ni de CRC par bloc** dans les rendements (le mode codé en paie 4 octets) ; les
  LDPC courts ont des erreurs non détectées (§4.1) ; RS à effacements suppose un CRC parfait.
- **Coût** : décodeur scalaire, mesuré sur ce PC seulement ; coût sur téléphone NOT RUN.
- **Mémoire** (relecture) : `SoftStore` garde 5 octets (souple `f32` + symbole `u8`) par symbole
  et par occurrence pour TOUTES les conditions retenues à la fois ; l'évaluation d'une condition
  ajoute 5 octets par bit et par occurrence (LLR `f32` + erreur `u8`) et une copie de même taille
  pour chaque flux permuté ou concaténé. La mémoire croît donc avec la durée du jeu, sans borne.
  Mesuré sur le jeu de sélection 2560 × 1440 (18 conditions × 6 occurrences, SIMULATION) :
  magasin 432,5 Mio, évaluation de la plus grosse condition ≈ 142 Mio de plus (≈ 24 Mio par
  occurrence) ; jeu de validation (18 × 30 occurrences) : magasin 2 217,8 Mio et ≈ 852,6 Mio
  d'évaluation. Extrapolation (calcul, NOT RUN sur un jeu physique, il n'en existe pas) : à 60
  occurrences par condition, ≈ 4,3 Gio de magasin et ≈ 1,7 Gio d'évaluation.
  `vqlab codes` affiche les deux estimations (`mémoire : …`) avant d'évaluer ; `--batch N` relit
  le jeu par lots de N conditions (une analyse par lot, ≈ 50 s par lot ici) pour ne garder que
  le magasin du lot (résultats identiques, vérifié sur une simulation de 3 conditions : 96 lignes
  de `codes.csv` égales hors temps de décodage). Pour une séance de plusieurs tours, `--batch 1`
  ou `--conds` par groupes ; la mémoire d'UNE condition reste proportionnelle à ses occurrences.
- **Codes** : IRA à profils choisis sur 4 à 6 candidats ; pas de codes à rendement adaptatif, pas
  de fontaine, pas de RaptorQ (hors du labo par construction).
- **Statistique** : le « meilleur » d'une condition est un maximum de 104 estimations (biais vers
  le haut), d'où le jeu de validation (§6.5) ; intervalles conservateurs par états (§2.7) ; pas de
  correction pour comparaisons multiples entre conditions. Le jeu de sélection n'a que 6 états par
  condition non codée (2 grappes en `suite3` / `etats3`) : ses intervalles conservateurs sont
  larges, et c'est voulu.
- **Simulation** : canal `vq-sim` en luminance seule, deux campagnes (sélection, validation), un
  tour chacune, deux capteurs ; rien de physique.

## 8. Suites

1. Séance physique (MODULATIONS.md §9) puis `vqlab codes` sur les jeux réels : le rejeu du codage
   ne demande aucun nouvel affichage. Prévoir plusieurs tours (dizaines d'états par condition)
   pour des intervalles conservateurs utiles, et séparer les tours de sélection des tours de
   validation (`--select-from`) ; évaluer par lots (`--batch`) pour la mémoire.
2. Troisième jeu (simulé puis physique) pour confirmer, sans choix a posteriori, le candidat
   `bin-c2` LDPC(16128,13440) à 500 Kio/s (§6.4) ; rejouer `--llr hist` sur le jeu de validation.
3. Exiger le brouillage par mot et un CRC par bloc dans le protocole de transport (§2.1, §9).
4. Étalonnage aveugle des LLR (pilotes, décision rétroactive) pour mesurer l'écart avec §2.3.
5. Union / combinaison souple des observations d'un même état.
6. Profils LDPC optimisés (évolution de densité, PEG complet) pour les rendements 1/4 et 1/3 ;
   décodeur quantifié et vectorisé, mesuré sur le téléphone.
7. Rejeu en 3840 × 2160 (budget disque) et campagne directe / inverse. Fait en SIMULATION pour
   l'étape A-d1 de la campagne de séance (§10) ; toujours NOT RUN pour `comparaison_p1_sim.json`
   et pour l'ordre inverse.

## 9. Exigences pour le futur transport

Conditions sous lesquelles les débits « codes souples » du labo (§6, et le verdict multi-récepteurs
à codes souples de MODULATIONS.md §6.1, amendement 4) valent pour un vrai protocole. Elles sont
écrites ici parce que le transport (hors du labo) n'existe pas encore ; tant qu'il ne les remplit
pas, ces débits sont des estimations sans objet pour lui. Rien de ce qui suit n'a été mesuré sur
le matériel.

1. **Brouillage par mot** : chaque mot de code est émis brouillé (`c ⊕ s`) par une séquence
   pseudo-aléatoire `s` connue du récepteur, différente d'un mot à l'autre (dérivée par exemple
   de l'identité du bloc : condition, état, numéro). Sans lui, le taux d'erreur de bloc dépend du
   message sur un canal asymétrique ou à interférence entre voisins, et l'estimation « mot nul »
   du labo peut se tromper de presque 100 points (§2.1, §7 ; test
   `coset_estimate_requires_a_scrambling_transmitter`).
2. **CRC (ou contrôle d'intégrité) par bloc** pour les LDPC courts : les LDPC de 2 016 bits
   convergent parfois vers un AUTRE mot de code (1 à 3 blocs sur 3 968 au seuil pour 3 codes sur 6
   en AWGN, 5 sur 6 en BSC, §4.1) : sans contrôle, ces blocs seraient livrés faux. Le CRC n'est
   pas déduit des débits de `vqlab codes` (le mode codé d'`analyze` en paie 4 octets par bloc,
   §5) ; un CRC de 32 bits dans un mot de 2 016 bits en prend 1,6 % (3,2 % des bits
   d'information au rendement 1/2 ; CALCUL). RS à effacements guidés suppose
   lui aussi ce contrôle pour rejeter une mauvaise correction (§2.5).
3. **Identité de chaque bloc** dans le bloc ou son contrôle (condition / état / numéro, comme le
   CRC d'identité du mode codé, FORMAT.md §6) : un récepteur multirésolution qui ne décode que
   certaines classes doit savoir quels blocs il a.
4. **Un code par classe pour tous les récepteurs** : le verdict à codes souples choisit le
   meilleur code par résolution ; un émetteur unique devra choisir un code par classe (étage Haar,
   taille de cellule) valable pour tous ses récepteurs : le compromis reste à mesurer.
5. **Calibration aveugle des LLR** (pilotes ou décision rétroactive) : le labo les calibre avec
   les bits connus d'autres états (§2.3, §7) ; l'écart n'est pas mesuré.

## 10. Rejeu en 3840 × 2160 : étape A-d1 simulée ; le palier de 1 Mio/s est-il à portée ? (SIMULATION du 2026-12-03)

**Aucun chiffre de ce paragraphe n'est une mesure physique.** Tout vient du canal `typical` de
`vq-sim` (luminance seule) ; rien ne vient du téléphone. Question : en capture 3840 × 2160, taille
où la densité de cellules par état est la plus grande, une condition de la campagne de séance
atteint-elle 1 024 Kio/s utiles avec un code souple choisi hors du jeu qui le juge ? La même
émission est aussi rejouée en 2560 × 1440 et 1280 × 720 (A-d5, A-d6, §10.5).

### 10.1 Protocole

Celui du §6 (jeu de sélection, jeu de validation indépendant, `--select-from`, quatre
entrelacements, LLR `gauss` et `hist`, `--batch`, intervalles conservateurs par états), appliqué à
l'étape **A-d1** du plan au lieu de la campagne `comparaison_p1_sim.json` :

- **campagne** `research/lab/campaigns/seance1/modulations_ecranA.json` (`s1-modulations-ecranA`) : 28
  conditions de données (14 non codées, 14 codées RS(255,191)) et `aplats-9`, tenue 8 sur un écran
  A simulé de 3200 × 2000 à 120 Hz (15 états/s), 6 états par condition ; capteur 3840 × 2160,
  30 i/s, pose de séance 8 ms, canal `typical`, 386 images (un tour + 1 s, 2,98 Gio) ; début de
  rafale au rafraîchissement 1076 et graine de canal par défaut, tirés comme `lab-run.sh --step
  A-d1 --simulate`. Contrôle : RS(255,191) dur sur ce jeu × 187/191 (CRC d'identité) redonne
  exactement le `utile_final` A-d1 de MODULATIONS.md §8.7 (`bin-c3-rs` 654,7, `bin-c4-rs`
  369,8 Kio/s) ;
- **différence avec le §6** : l'écran est celui de la séance (3200 × 2000 au lieu de 1920 × 1080)
  et l'échelle mesurée est de **0,914 px capteur par px écran** (contre 1,129 et 0,564 pour les
  jeux 2560 × 1440 et 1280 × 720 du §6) : une cellule de 2 px écran couvre 1,83 px capteur, et un
  état porte 2,96 fois plus de cellules que dans le §6 (`bin-c2` : 1 102 500 contre 372 515) ;
- **jeu de sélection** : la campagne telle quelle (6 états par condition ; 2 grappes en `suite3` /
  `etats3`). `vqlab codes` en trois passages : 14 conditions non codées (`prbs`), 14 codées (`rs`),
  8 en `--llr hist` (`bin-c2`, `pam4-c2`, `pam4-c4`, `pam8-c4`, `p0-c2`, `p1d2-c2`, `p1d3-c1`,
  `p1d3-c1-fins`) ; `--batch 3` ;
- **jeux de validation** (hors dépôt, `gen_val.py`) : le budget d'une rafale 4K (386 images) ne
  permet pas d'allonger les 28 conditions ; elles sont réparties en deux campagnes, `val_a` (les 14
  non codées) et `val_b` (les 14 codées), chacune `aplats-9` + 14 conditions de 0,8 s (**12 états**,
  4 grappes en `suite3` / `etats3`), même tour de 11,8 s, mêmes paramètres de modulation, **autres
  données** (graines 2026120591 et 2026120592) et **autre canal** (graine et début de rafale tirés
  de « A-d1-r2 » et « A-d1-r3 », comme une 2e et une 3e répétition de `lab-run.sh` : graines
  2758563793 et 1987417613, débuts 385 et 725). La rafale dépasse le tour d'une seconde : quelques
  conditions sont vues deux fois (jusqu'à 24 états, `m` = 15 à 24). Les codes choisis sur la
  sélection y sont évalués tels quels (`--select-from`, `--batch 2`) ;
- **un seul `luma.raw` à la fois** la plupart du temps, deux au plus, chacun supprimé dès ses
  passages faits ; les jeux sont régénérables à l'identique (vérifié : le jeu de sélection et
  `val_a`, régénérés pour le complément du §10.3, redonnent `gmi.csv` et les 104 lignes de
  `codes.csv` communes sans aucun écart).

Binaire `D:/dev/VORQALUX/.target/lab/release/vqlab.exe` (non reconstruit). Scripts, journaux,
sorties (`codes.csv`, `codes_states.csv`, `gmi.csv`, `best.csv`, `best.json`, `heldout.csv`,
`summary_codes.txt`) et durées (`durations.tsv`) : `D:/dev/VORQALUX/work/lab/phase3e-codes4k/`
(`run.sh`, `extra.sh`, `gen_val.py`, `tables4k.py` → `tables4k.md`).

Durées réelles (horloge murale, PC partagé : jusqu'à trois passages `vqlab` simultanés et un autre
agent) : simulation 48 à 85 s par jeu ; `codes` sélection `prbs` 1 278 s, `rs` 1 702 s, `hist`
1 077 s ; validation `val_a` 2 461 s, `val_a` `hist` 1 167 s, `val_b` 2 019 s ; une analyse par lot
42 à 268 s. Mémoire affichée par `vqlab codes` : magasin de 609,8 Mio au plus (`val_b`, lot de 2
conditions de 12 à 24 états) et ≈ 715 Mio d'évaluation ; `--batch` a suffi (machine de 16 Gio,
≈ 4 Gio libres au départ).

### 10.2 Résultats par condition (3840 × 2160, Kio/s, SIMULATION)

`brut affiché`, `I` (information, METRIQUES §5) et `GMI gauss` : jeu de validation (débit binaire
au sens du §2.4 ; la borne d'information ne dépasse `I` que de 10 Kio/s au plus, sauf `bin-c1` :
37,4). `symboles/état (*)` : symboles par état de la classe `*`, c.-à-d. de toute la condition
(toutes classes confondues). `RS(255,191) dur` :
référence du mode codé (sans entrelacement) **sur le jeu de validation**. `choix (sélection)` :
meilleur code et entrelacement sur le jeu de sélection (12 LDPC + 14 RS × 4 entrelacements, LLR
`gauss`), avec son estimation biaisée ; `validation` : le même code sur le jeu de validation,
**sans biais de sélection**. Intervalles à 95 % conservateurs par états, `m` = `m_eff`.
`étages` : somme des meilleurs codes par classe (Haar, `binary_mix`) choisis sur la sélection,
sans intervalle. Dernière colonne : meilleur code choisi sur la validation elle-même (biaisé).
Débits = blocs corrects × k / 8 / T, CRC non déduit (§7).

| Condition | données | symboles/état (*) | brut affiché | I (val.) | GMI gauss (val.) | RS(255,191) dur, validation [IC cons.] m | choix (sélection) | sélection [IC cons.] m | validation [IC cons.] m | étages sél. → val. | meilleur du jeu de val. |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `bin-c1` | prbs | 4 410 000 | 8 075,0 | 1 117,1 | 1 154,1 | 0,0 [0,0 ; 1 466,2] m=12 | aucun code | 0 | 0 | - | 0,0 |
| `bin-c2` | prbs | 1 102 500 | 2 018,7 | 1 328,6 | 1 302,9 | 0,0 [0,0 ; 366,4] m=12 | LDPC(16128,8064) suite3 | 1 009,0 [345,5 ; 1 009,0] m=2 | 1 009,0 [514,7 ; 1 009,0] m=4 | - | 1 009,0 |
| `bin-c4` | prbs | 275 650 | 504,7 | 504,7 | 504,7 | 377,7 [286,1 ; 377,7] m=12 | RS(255,223) dur aucun | 425,7 [251,0 ; 440,2] m=6 | 441,0 [334,1 ; 441,0] m=12 | - | 441,0 |
| `pam4-c2` | prbs | 1 102 500 | 4 037,5 | 1 317,1 | 848,7 | 0,0 [0,0 ; 467,3] m=21 | aucun code | 0 | 0 | - | 0,0 |
| `pam4-c4` | prbs | 275 650 | 1 009,5 | 861,7 | 854,6 | 0,0 [0,0 ; 121,7] m=20 | LDPC(2016,1512) suite3 | 756,7 [259,1 ; 756,7] m=2 | 756,6 [485,9 ; 756,6] m=6,9 | - | 756,6 |
| `pam8-c4` | prbs | 275 650 | 1 514,2 | 1 139,8 | 1 055,5 | 0,0 [0,0 ; 274,8] m=12 | LDPC(2016,1008) aucun | 756,7 [461,4 ; 756,7] m=6 | 753,7 [568,7 ; 756,7] m=12 | - | 754,7 |
| `p0-c2` | prbs | 1 102 600 | 2 018,9 | 896,8 | 852,2 | 375,8 [133,4 ; 802,4] m=12 | LDPC(16128,5376) etats3 | 672,7 [230,3 ; 672,7] m=2 | 672,7 [343,1 ; 672,7] m=4 | 441,0 → 438,8 | 672,7 |
| `p1d2-c1` | prbs | 4 410 400 | 8 075,7 | 828,3 | 750,1 | 377,7 [54,5 ; 1 983,9] m=12 | RS(255,223) dur aucun | 441,0 [36,4 ; 3 256,7] m=6 | 441,0 [63,6 ; 2 316,3] m=12 | 441,0 → 441,0 | 441,0 |
| `p1d2-c1-forts` | prbs | 4 410 400 | 8 075,7 | 1 245,2 | 1 245,6 | 337,6 [44,7 ; 1 933,0] m=12 | LDPC(16128,5376) aucun | 669,4 [160,2 ; 1 704,9] m=6 | 669,4 [237,7 ; 1 428,1] m=12 | 922,4 → 922,4 | 922,4 |
| `p1d2-c2` | prbs | 1 102 400 | 2 018,6 | 621,7 | 557,1 | 376,3 [133,6 ; 802,9] m=12 | LDPC(2016,1680) aucun | 418,4 [100,1 ; 1 065,6] m=6 | 419,9 [149,4 ; 894,1] m=12 | 424,8 → 424,8 | 424,8 |
| `p1d3-c1` | prbs | 4 409 600 | 8 074,2 | 569,4 | 518,4 | 177,7 [13,9 ; 1 721,4] m=12 | LDPC(2016,1680) suite3 | 423,8 [13,1 ; 4 701,3] m=2 | 423,8 [24,7 ; 3 703,4] m=4 | 424,8 → 424,8 | 424,8 |
| `p1d3-c1-fins` | prbs | 4 409 600 | 8 074,2 | 1 073,7 | 1 069,9 | 372,6 [53,2 ; 1 977,4] m=12 | RS(255,223) eff aucun | 421,9 [33,5 ; 3 236,4] m=6 | 421,4 [58,7 ; 2 291,5] m=12 | 772,1 → 757,4 | 757,5 |
| `mix248-prop` | prbs | 440 978 | 807,5 | 492,7 | 481,1 | 151,1 [53,8 ; 321,7] m=12 | LDPC(16128,8064) etats3 | 403,6 [138,2 ; 403,6] m=2 | 403,6 [205,9 ; 403,6] m=4 | 376,7 → 376,3 | 403,6 |
| `mix1248-prop` | prbs | 1 356 584 | 2 484,0 | 550,2 | 528,6 | 114,7 [16,4 ; 607,9] m=12 | LDPC(16128,5376) suite3 | 203,4 [21,4 ; 661,7] m=2 | 206,7 [37,7 ; 578,3] m=4 | 284,6 → 290,1 | 290,1 |
| `bin-c2-rs` | rs | 1 102 500 | 2 018,7 | 1 329,8 | 1 303,7 | 0,0 [0,0 ; 366,4] m=12 | LDPC(16128,8064) suite3 | 1 009,0 [345,5 ; 1 009,0] m=2 | 1 009,0 [514,7 ; 1 009,0] m=4 | - | 1 009,0 |
| `bin-c3-rs` | rs | 489 450 | 896,2 | 884,9 | 880,7 | 660,3 [494,1 ; 668,4] m=12 | RS(255,223) dur etats3 | 782,9 [268,0 ; 782,9] m=2 | 587,2 [235,4 ; 747,2] m=4 | - | 771,7 |
| `bin-c4-rs` | rs | 275 650 | 504,7 | 504,7 | 504,7 | 377,7 [286,1 ; 377,7] m=12 | RS(255,223) dur aucun | 441,0 [268,9 ; 441,0] m=6 | 441,0 [334,1 ; 441,0] m=12 | - | 441,0 |
| `bin-c8-rs` | rs | 68 900 | 126,2 | 126,2 | 126,2 | 92,3 [69,9 ; 92,3] m=12 | RS(255,223) dur suite3 | 110,0 [37,7 ; 110,0] m=2 | 110,0 [56,1 ; 110,0] m=4 | - | 110,0 |
| `pam4-c4-rs` | rs | 275 650 | 1 009,5 | 861,6 | 854,4 | 0,0 [0,0 ; 183,2] m=12 | LDPC(2016,1512) suite3 | 756,7 [259,1 ; 756,7] m=2 | 756,5 [385,8 ; 756,7] m=4 | - | 756,7 |
| `p0-c2-rs` | rs | 1 102 600 | 2 018,9 | 900,5 | 855,1 | 377,7 [134,4 ; 804,2] m=12 | LDPC(16128,5376) etats3 | 672,7 [230,3 ; 672,7] m=2 | 672,7 [343,1 ; 672,7] m=4 | 441,0 → 441,0 | 672,7 |
| `p1d2-c1-rs` | rs | 4 410 400 | 8 075,7 | 825,0 | 745,5 | 375,7 [63,6 ; 1 767,3] m=15 | RS(255,223) dur aucun | 441,0 [41,5 ; 3 029,3] m=7 | 438,6 [74,2 ; 2 063,4] m=15 | 441,0 → 438,6 | 438,6 |
| `p1d2-c2-rs` | rs | 1 102 400 | 2 018,6 | 621,8 | 557,2 | 377,0 [180,8 ; 677,6] m=24 | LDPC(2016,1680) aucun | 419,9 [149,4 ; 894,1] m=12 | 419,9 [201,5 ; 754,1] m=24 | 424,8 → 424,8 | 424,8 |
| `p1d3-c1-rs` | rs | 4 409 600 | 8 074,2 | 570,3 | 518,8 | 186,3 [20,3 ; 1 398,1] m=17 | LDPC(2016,1680) aucun | 423,8 [61,5 ; 2 212,0] m=12 | 418,8 [77,5 ; 1 845,7] m=17 | 424,8 → 424,4 | 424,8 |
| `p1d3-c1-fins-rs` | rs | 4 409 600 | 8 074,2 | 1 074,4 | 1 070,7 | 373,3 [53,4 ; 1 978,3] m=12 | RS(255,223) eff suite3 | 411,0 [22,4 ; 3 855,7] m=4 | 420,3 [23,3 ; 3 864,2] m=4 | 719,5 → 753,0 | 772,5 |
| `mix248-prop-rs` | rs | 440 978 | 807,5 | 491,9 | 480,2 | 151,1 [53,8 ; 321,7] m=12 | LDPC(16128,8064) etat | 348,8 [210,9 ; 389,7] m=8 | 398,7 [302,0 ; 398,7] m=12 | 370,4 → 375,5 | 402,4 |
| `mix248-equi-rs` | rs | 157 418 | 288,2 | 236,5 | 234,3 | 142,7 [83,3 ; 185,1] m=12 | LDPC(16128,12096) etats3 | 214,1 [73,3 ; 214,1] m=2 | 214,1 [109,2 ; 214,1] m=4 | 199,3 → 197,9 | 214,1 |
| `mix1248-prop-rs` | rs | 1 356 584 | 2 484,0 | 549,4 | 527,6 | 114,7 [16,4 ; 607,9] m=12 | LDPC(2016,672) suite3 | 207,3 [22,2 ; 664,1] m=2 | 207,8 [38,0 ; 579,4] m=4 | 290,1 → 290,1 | 290,1 |
| `mix248-prop-b-rs` | rs | 440 978 | 807,5 | 485,3 | 481,8 | 151,1 [53,8 ; 321,7] m=12 | LDPC(16128,8064) etat | 265,8 [124,8 ; 320,2] m=5 | 398,7 [302,0 ; 398,7] m=12 | 299,6 → 375,8 | 403,6 |

GMI par classe (validation, bits par symbole ; détail dans `tables4k.md`) : `bin-c1` 0,143, si bas
qu'à 0,914 px capteur par cellule aucun code de la liste (rendement ≥ 1/4) ne décode ; `bin-c2`
0,645 (BER dur 0,107) ; `pam4-c2` 0,420 en `gauss`, 0,563 en `hist` sur 2 bits (0,28 par bit) ;
`pam8-c4` 2,091 en `gauss`, 2,212 en `hist` sur 3 bits ; `p1d2-c1-forts` B 0,957, E1 0,450, E2
0,013 ; `p1d3-c1-fins` B 0,973, E1 0,987, E2 0,332, E3 0,012. En débit, la GMI `hist` vaut sur le jeu de validation
1 116,5 Kio/s pour `pam8-c4` et 1 137,5 pour `pam4-c2` (1 116,6 et 1 135,8 sur le jeu de
sélection ; CALCUL sur la colonne `gmi_bit_s` de `codes_val_a_hist/gmi.csv` et
`codes_sel_hist/gmi.csv`).

Lecture (SIMULATION) :

- **Le code reste le levier principal** : RS(255,191) dur ne livre rien pour `bin-c2`, `pam4-c4`,
  `pam8-c4` (et 660,3 au plus ailleurs, `bin-c3-rs` ; 378 au plus hors `bin-c3-rs`) ; le meilleur code souple validé livre 1 009,0 (`bin-c2`),
  756,6 (`pam4-c4`), 753,7 (`pam8-c4`), 672,7 (`p0-c2`) Kio/s.
- **Biais de sélection** : faible là où le code choisi décode tout (écart sélection → validation
  de 2,3 % au plus pour 22 conditions sur les 26 décodées ; nul à 0,1 Kio/s près pour 12, inférieur à
0,05 % pour 14 avec `pam4-c4` et `pam4-c4-rs`), net pour `bin-c3-rs`
  (782,9 → 587,2, − 25 % ; le RS(255,191) dur de référence fait 660,3 sur le même jeu) et, dans
  l'autre sens, pour `bin-c4` (+ 3,6 %), `mix248-prop-rs` (+ 14 %) et `mix248-prop-b-rs`
  (265,8 → 398,7, + 50 %) : avec 6 états (2 grappes en `suite3` / `etats3`), le jeu de sélection
  ne départage pas des codes voisins.
- **Haar par étage** : `p1d2-c1-forts` 922,4 et `p1d3-c1-fins` 757,4 (`p1d3-c1-fins-rs` 753,0) par
  somme d'étages, contre 669,4 et 421,4 avec un code sur toute la condition ; sans intervalle.
  Le verdict multi-récepteurs (MODULATIONS.md §8.8, campagne dédiée, même écran) donnait à ÷1
  746,2 pour `p1d3-c1-fins-rs`, 413,1 pour `p1d2-c2-rs`, 441,0 pour `bin-c4-rs`, 374,6 pour
  `mix248-prop-rs` : mêmes valeurs à 1 % près ici (753,0 ; 424,8 ; 441,0 ; 375,5).

### 10.3 LLR `hist` et rendements LDPC intermédiaires (SIMULATION)

`--llr hist` (même protocole, codes choisis sur la sélection en `hist`, évalués sur `val_a`) :

| Condition | choix `hist` (sélection) | sélection [IC cons.] m | validation [IC cons.] m | `gauss`, validation |
|---|---|---|---|---|
| `bin-c2` | LDPC(16128,8064) suite3 | 1 009,0 [345,5 ; 1 009,0] m=2 | 1 009,0 [514,7 ; 1 009,0] m=4 | 1 009,0 |
| `pam4-c2` | LDPC(2016,504) suite3 | 13,9 [0,1 ; 673,1] m=2 | 17,7 [0,5 ; 379,9] m=7 | 0 |
| `pam4-c4` | LDPC(2016,1512) suite3 | 756,7 [259,1 ; 756,7] m=2 | 756,6 [485,9 ; 756,6] m=6,9 | 756,6 |
| `pam8-c4` | LDPC(16128,10752) etat | 1 004,1 [612,1 ; 1 004,1] m=6 | **1 004,1 [760,6 ; 1 004,1] m=12** | 753,7 |
| `p0-c2` | LDPC(16128,5376) etats3 | 672,7 [230,3 ; 672,7] m=2 | 672,7 [343,1 ; 672,7] m=4 | 672,7 |
| `p1d2-c2` | LDPC(2016,1680) aucun | 418,4 [100,1 ; 1 065,6] m=6 | 419,9 [149,4 ; 894,1] m=12 | 419,9 |
| `p1d3-c1` | LDPC(2016,1680) suite3 | 423,8 [13,1 ; 4 701,3] m=2 | 423,8 [24,7 ; 3 703,4] m=4 | 423,8 |
| `p1d3-c1-fins` | RS(255,223) eff aucun | 423,6 [33,8 ; 3 238,1] m=6 | 422,5 [59,0 ; 2 292,9] m=12 | 421,4 |

Le gain du modèle `hist` (§6.2, NOT RUN en validation jusqu'ici) est **confirmé sur un jeu
indépendant** pour `pam8-c4` en 3840 × 2160 : 753,7 → 1 004,1 Kio/s, 612 blocs corrects sur 612.

**Les deux meilleures conditions butent sur le rendement, pas sur le canal** : `bin-c2` à
LDPC(16128,8064) décode 820 blocs sur 820 et plafonne à brut × 1/2 = 1 009,0 ; `pam8-c4` en
`hist` décode 612 sur 612 à LDPC(16128,10752) et plafonne à brut × 2/3 = 1 009,5 (1 004,1 après les
bits de fin d'état). Il faut un rendement d'au moins 1 024 / 2 018,7 = 0,507 pour `bin-c2` et
1 024 / 1 514,2 = 0,676 pour `pam8-c4` (CALCUL), absents de la liste (1/2, puis 2/3 ; 2/3, puis
3/4). Complément **exploratoire** (`--rates` élargi, profils et α par défaut de `ldpc.rs`, mêmes
jeux régénérés ; `codes_sel_rates`, `codes_sel_pam8_rates` → `codes_val_a_rates`,
`codes_val_a_pam8_rates`). Le **code** est toujours choisi sur le jeu de sélection
(`--select-from`) ; la **décision d'explorer** ne l'est pas toujours : pour `bin-c2`, la liste
élargie a été lancée (07:38:48, `durations.tsv`) avant tout résultat de validation ; pour
`pam8-c4`, elle a été décidée **après** la lecture de la validation `hist` (passage terminé vers
08:43:52, liste élargie lancée à 09:00:47), le même plafond à 2/3 étant visible sur la sélection.
C'est pourquoi la ligne `pam8-c4` est confirmée sur le 3e jeu ci-dessous.

| Condition | LLR | rendements ajoutés | choix (sélection) | sélection [IC cons.] m | validation [IC cons.] m | corrects / décodés (val.) |
|---|---|---|---|---|---|---|
| `bin-c2` | gauss | 9/16, 4/7, 7/12, 5/8 | LDPC(16128,9408) etats3 (7/12) | 1 174,3 [401,1 ; 1 177,1] m=2 | **1 174,3 [597,6 ; 1 177,1] m=4** | 818/820 |
| `pam8-c4` | hist | 11/16, 5/7 | LDPC(16128,11088) etat (11/16) | 1 035,4 [631,3 ; 1 035,4] m=6 | **1 035,4 [784,4 ; 1 035,4] m=12** | 612/612 |

Sur la validation, `bin-c2` décode aussi LDPC(16128,9216) (4/7) `etat` à 815/816 (1 146,1
[867,1 ; 1 147,5], m = 12) et `pam8-c4` décroche au-delà de 11/16 (5/7 : 20 à 212 blocs corrects
sur 612 selon l'entrelacement) : lectures faites sur la validation, citées pour la forme de la
courbe seulement.
Le CRC de 32 bits par bloc qu'exige le transport (§9) retire 0,3 % (CALCUL : 1 170,3 et
1 032,4 Kio/s).

**Ces rendements sont au bord du seuil : l'entrelacement pèse lourd** (SIMULATION, colonne
`interleave` de `codes.csv`, classe `*`) :

| Code | jeu | `aucun` | `etat` | `suite3` | `etats3` |
|---|---|---|---|---|---|
| `bin-c2` LDPC(16128,9408) 7/12 | sélection | 335/408 (961,8) | 404/408 (1 159,9) | 340/410 (976,2) | 409/410 (1 174,3) |
| | validation `val_a` | 659/816 (946,0) | 809/816 (1 161,4 [872,4 ; 1 171,2] m=12) | 666/820 (956,1) | 818/820 (1 174,3 [597,6 ; 1 177,1] m=4) |
| `pam8-c4` `hist` LDPC(16128,11088) 11/16 | sélection | 254/306 (859,5) | 306/306 (1 035,4) | 255/306 (862,9) | 306/306 (1 035,4) |
| | validation `val_a` | 489/612 (827,3) | 612/612 (1 035,4 [784,4 ; 1 035,4] m=12) | 506/612 (856,1) | 610/612 (1 032,1) |

Blocs corrects / décodés (débit utile, Kio/s). Sans permutation entre états (`aucun`, `suite3`),
17 à 20 % des blocs échouent ; avec `etat` ou `etats3`, 0 à 1 %.

**3e jeu de validation, exécuté par la relecture adverse** (SIMULATION, `val_c` : autres graines
de données 2026120777 et de canal 31415926, début 211, 386 images, mêmes 14 conditions non codées
que `val_a` à 0,8 s ; codes choisis
par ce lot sur la sélection, évalués avec `--select-from` ; sorties dans
`D:/dev/VORQALUX/work/lab/phase3e-codes4k/revue/c_*/heldout.csv`, relues par
`verif_revue.py`) :

| Condition | code (choisi sur la sélection) | `val_c` [IC cons.] m | corrects / décodés |
|---|---|---|---|
| `bin-c2` | LDPC(16128,8064) suite3 | 1 008,7 [636,2 ; 1 008,7] m=6,56 | 1 298/1 298 |
| `pam8-c4` `gauss` | LDPC(2016,1008) aucun | 756,5 [572,9 ; 756,7] m=12 | 3 999/4 000 |
| `pam8-c4` `hist` | LDPC(16128,10752) etat | 1 004,1 [760,6 ; 1 004,1] m=12 | 612/612 |
| `bin-c2` (exploratoire) | LDPC(16128,9408) etats3, 7/12 | 1 165,1 [727,6 ; 1 176,7] m=6,56 | 1 285/1 298 |
| `pam8-c4` `hist` (exploratoire) | LDPC(16128,11088) etat, 11/16 | 1 030,4 [776,7 ; 1 035,4] m=12 | 609/612 |

Le 3e jeu confirme ce qui précède : avec la liste par défaut, rien n'atteint 1 024 Kio/s ; avec les
rendements intermédiaires, le palier est franchi en ponctuel seulement, jamais par la borne basse ;
`bin-c2` à 7/12 y perd 1,0 % de ses blocs et `pam8-c4` à 11/16 ne dépasse le palier que de
6,4 Kio/s (0,6 %), avec 3 blocs en échec sur 612.

### 10.4 Paliers (jeu de validation, SIMULATION)

28 conditions de données ; « ponctuel » = estimation de validation du code choisi sur la sélection ;
« borne basse » = borne basse de l'intervalle conservateur par états.

| Palier | ponctuel, liste par défaut (`gauss`) | borne basse, liste par défaut | avec `hist` (`pam8-c4`) | rendements intermédiaires (exploratoire) |
|---|---|---|---|---|
| 100 Kio/s | 26 conditions (toutes sauf `bin-c1`, `pam4-c2`) | 17 : `bin-c2`, `bin-c4`, `pam4-c4`, `pam8-c4`, `p0-c2`, `p1d2-c1-forts`, `p1d2-c2`, `mix248-prop`, et les codées `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `pam4-c4-rs`, `p0-c2-rs`, `p1d2-c2-rs`, `mix248-prop-rs`, `mix248-equi-rs`, `mix248-prop-b-rs` | - | - |
| 500 Kio/s | 9 : `bin-c2`, `bin-c2-rs` (1 009,0), `pam4-c4` (756,6), `pam4-c4-rs`, `pam8-c4` (753,7), `p0-c2`, `p0-c2-rs` (672,7), `p1d2-c1-forts` (669,4), `bin-c3-rs` (587,2) ; par étage, sans intervalle : `p1d2-c1-forts` 922,4, `p1d3-c1-fins` 757,4, `p1d3-c1-fins-rs` 753,0 | **3** : `pam8-c4` (568,7), `bin-c2` et `bin-c2-rs` (514,7) | `pam8-c4` 1 004,1, borne basse 760,6 | - |
| 1 024 Kio/s | **aucune** (la plus proche : `bin-c2` 1 009,0, puis `pam8-c4` en `hist` 1 004,1) | aucune | aucune (1 004,1) | `bin-c2` 1 174,3 et `pam8-c4` 1 035,4 en ponctuel ; **aucune** par la borne basse (597,6 et 784,4) |

Information au-dessus de 1 024 Kio/s sur le jeu de validation : `bin-c1` (1 117,1), `bin-c2`
(1 328,6), `pam4-c2` (1 317,1), `pam8-c4` (1 139,8), `p1d2-c1-forts` (1 245,2), `p1d3-c1-fins`
(1 073,7) et leurs jumelles codées.

Combien d'états pour établir le palier (CALCUL, modèle « tout ou rien » : borne basse de Wilson
à succès total = m / (m + 1,96²) × plafond ; avec des échecs, borne basse de Wilson à la proportion
observée) : `bin-c2` à 7/12 `etats3` (plafond 1 177,1) demande **au moins 26 grappes, soit 78
états, si aucun bloc n'échoue** (12 états ici, 4 grappes) ; **31 grappes (93 états) avec 1 %
d'échecs** comme sur le 3e jeu, 36 grappes (108 états) avec 2 %. En `etat` (m = nombre d'états, et
non de grappes ; plafond ≈ 1 171), il faudrait 27 états sans échec et 32 avec 1 % d'échecs, mais
`etat` n'est pas le choix fait sur la sélection (lecture citée pour la forme seulement).
`pam8-c4` à 11/16 (plafond 1 035,4) demande **346 états sans aucun échec** ; avec 1 % d'échecs, son
ponctuel (≈ 1 025) touche le palier et le nombre d'états requis devient sans objet : il ne pourra
pas être établi, et son ponctuel ne tient qu'à moins de 1 % près. À 500 Kio/s, c'est déjà fait par
la borne basse pour `bin-c2` (m = 4) et `pam8-c4` (m = 12).

### 10.5 Comparaison aux tailles 2560 × 1440 et 1280 × 720 : même émission (SIMULATION)

**Même émission vue à trois tailles** (révision après relecture adverse : la première version
comparait à des jeux du §6.5 tirés d'un autre écran, ce qui mêlait l'effet de l'écran et celui de
la capture). Les étapes **A-d5** (2560 × 1440, ÷ 1,5) et **A-d6** (1280 × 720, ÷ 3) sont simulées
avec le protocole du §10.1 et ne diffèrent du 3840 × 2160 que par la taille du capteur :

- même campagne (`modulations_ecranA.json` pour la sélection, `val_a.json` pour la validation),
  même écran A simulé (3200 × 2000 à 120 Hz), canal `typical`, 30 i/s, pose 8 ms, 386 images ;
- jeu de sélection : **même début de rafale (1076) et même graine de canal** que la sélection
  3840 × 2160 (`lab-run.sh --simulate` tirerait 1117 pour « A-d5 » et 518 pour « A-d6 » ; on garde
  1076 pour que seule la taille change) ; jeu de validation `val_a` : même début (385) et même
  graine (2758563793) qu'en 3840 × 2160 ;
- les 14 conditions non codées en LLR `gauss`, plus `pam4-c2` et `pam8-c4` en `--llr hist` ; codes
  choisis sur la sélection, évalués sur la validation (`--select-from`), `--batch 2` ; les 14
  conditions codées (`val_b`) à ces tailles : NOT RUN ;
- échelle médiane mesurée par l'analyse : **0,914 / 0,610 / 0,305 px capteur par px écran** ; une
  cellule de 2 px couvre 1,83 / 1,22 / 0,61 px capteur, une cellule de 4 px 3,66 / 2,44 / 1,22.

Durées réelles (PC partagé, deux passages simultanés et un autre agent) : simulation 56 et 187 s
(1280 × 720), 621 et 199 s (2560 × 1440) ; `codes` sélection 2 558 et 2 243 s, `hist` 162 et 208 s ;
validation 2 215 et 2 630 s, `hist` 142 et 230 s. Magasin de 504,6 Mio au plus. Script
`run_sizes.sh`, tableaux `tables_tailles.py` → `tables_tailles.md` (codes choisis à chaque taille,
sélection → validation, GMI) dans le même répertoire de travail ; aucun `luma.raw` conservé.

Validation, code choisi sur la sélection **à chaque taille**, Kio/s [IC cons. par états] m ;
« étages » : somme des meilleurs codes par classe, sans intervalle. Les deux dernières colonnes
rappellent, **pour mémoire seulement**, le §6.5 (autre écran : 1920 × 1080 à 60 Hz, campagne
`comparaison_p1_sim.json`, échelle 1,129 et 0,564) ; elles ne se comparent pas aux trois premières.

| Condition | 3840 × 2160 (A-d1) | 2560 × 1440 (A-d5) | 1280 × 720 (A-d6) | I (val.) 3840 / 2560 / 1280 | pour mémoire §6.5 (autre écran) 2560 / 1280 |
|---|---|---|---|---|---|
| `bin-c1` | 0 (aucun code) | 0 (aucun code) | 0 (aucun code) | 1 117,1 / 434,9 / 66,2 | 0 / 0 |
| `bin-c2` | 1 009,0 [514,7 ; 1 009,0] m=4 | **0,0** [0,0 ; 122,2] m=12 | 0 (aucun code) | 1 328,6 / 536,9 / 99,4 | 567,8 / 0 |
| `bin-c4` | 441,0 [334,1 ; 441,0] m=12 | 420,4 [214,5 ; 420,4] m=4 | 0 (aucun code) | 504,7 / 492,5 / 132,6 | 148,1 / 91,1 |
| `pam4-c2` | 0 (aucun code) | 0 (aucun code) | 0 (aucun code) | 1 317,1 / 520,6 / 83,3 | 340,7 / 0 |
| `pam4-c2` `hist` | 17,7 [0,5 ; 379,9] m=7 | 0 (aucun code) | 0 (aucun code) | - | - |
| `pam4-c4` | 756,6 [485,9 ; 756,6] m=6,9 | 336,2 [215,9 ; 336,3] m=6,9 | 0 (aucun code) | 861,7 / 569,6 / 128,0 | 284,0 / 61,1 |
| `pam8-c4` | 753,7 [568,7 ; 756,7] m=12 | **0,0** [0,0 ; 91,8] m=12 | 0 (aucun code) | 1 139,8 / 596,6 / 121,1 | 418,4 / 0 |
| `pam8-c4` `hist` | 1 004,1 [760,6 ; 1 004,1] m=12 | 367,3 [271,9 ; 375,9] m=12 | 0 (aucun code) | - | - |
| `p0-c2` | 672,7 [343,1 ; 672,7] m=4 (étages 438,8) | 372,8 [131,9 ; 798,1] m=12 (étages 372,8) | 0 (aucun code) | 896,8 / 486,0 / 107,4 | 340,8 / 60,0 |
| `p1d2-c1` | 441,0 [63,6 ; 2 316,3] m=12 (étages 441,0) | 345,1 [46,5 ; 1 942,7] m=12 (étages 376,5) | 0 (aucun code) | 828,3 / 463,1 / 115,6 | 163,4 / 52,5 |
| `p1d2-c1-forts` | 669,4 [237,7 ; 1 428,1] m=12 (étages 922,4) | 253,4 [14,7 ; 2 221,8] m=4 (étages 251,6) | 0 (aucun code) | 1 245,2 / 537,3 / 88,8 | 435,8 / 42,3 |
| `p1d2-c2` | 419,9 [149,4 ; 894,1] m=12 (étages 424,8) | 167,3 [59,5 ; 356,3] m=12 (étages 235,8) | 82,6 [11,8 ; 439,3] m=12 (étages 81,6) | 621,7 / 319,0 / 113,4 | 169,8 / 19,7 |
| `p1d3-c1` | 423,8 [24,7 ; 3 703,4] m=4 (étages 424,8) | 148,5 [19,5 ; 857,1] m=12 (étages 234,7) | 82,1 [3,6 ; 1 425,9] m=12 (étages 83,7) | 569,4 / 298,0 / 111,6 | 145,8 / 18,0 |
| `p1d3-c1-fins` | 421,4 [58,7 ; 2 291,5] m=12 (étages 757,4) | 334,7 [48,2 ; 1 762,2] m=12 (étages 349,2) | 24,9 [0,7 ; 689,6] m=12 (étages 28,7) | 1 073,7 / 525,1 / 98,4 | 339,1 / 41,9 |
| `mix248-prop` | 403,6 [205,9 ; 403,6] m=4 (étages 376,3) | 201,8 [102,9 ; 201,8] m=4 (étages 169,2) | 38,5 [5,2 ; 216,5] m=12 (étages 33,6) | 492,7 / 294,6 / 92,3 | absente |
| `mix1248-prop` | 206,7 [37,7 ; 578,3] m=4 (étages 290,1) | 130,4 [7,6 ; 1 139,1] m=4 (étages 130,1) | 32,1 [1,4 ; 573,3] m=12 (étages 31,8) | 550,2 / 276,4 / 82,5 | absente |

Paliers sur la même émission (validation, `gauss` ; `hist` entre parenthèses) :

| Taille | ≥ 100 Kio/s ponctuel / borne basse | ≥ 500 Kio/s ponctuel / borne basse | ≥ 1 024 Kio/s |
|---|---|---|---|
| 3840 × 2160 | 12 / 8 (`pam8-c4` `hist` : oui / oui) | 5 / 2 : `bin-c2`, `pam8-c4` (`hist` : oui / oui) | aucune |
| 2560 × 1440 | 10 / 4 : `bin-c4`, `pam4-c4`, `p0-c2`, `mix248-prop` (`pam8-c4` `hist` : oui / oui) | **aucune** (au plus `bin-c4` 420,4 ; `p0-c2` 372,8 ; `pam8-c4` `hist` 367,3) | aucune |
| 1280 × 720 | **aucune** (au plus `p1d2-c2` 82,6 et `p1d3-c1` 82,1) | aucune | aucune |

Conditions codées : `bin-c3` n'existe dans cette campagne que codé (`bin-c3-rs` 587,2 en
3840 × 2160, jeu `val_b`) ; ses codes souples en 2560 × 1440 et 1280 × 720 : NOT RUN. Sur la même
émission, seul le RS(255,191) dur est publié (MODULATIONS.md §8.7, A-d1 / A-d5 / A-d6, début de
rafale tiré par `lab-run.sh`, donc pas exactement les jeux de ce paragraphe) : `bin-c3-rs` 654,7 /
0 / 0, `bin-c4-rs` 369,8 / 185,4 / 0, `p1d2-c2-rs` 369,3 / 89,7 / 0, `bin-c8-rs` 90,4 / 89,9 /
31,0 ; à codes souples, même écran, campagne multi-récepteurs dédiée (MODULATIONS.md §8.8, ÷1 /
÷1,5 / ÷3) : `bin-c4-rs` 441,0 / 404,6 / 0 et `p1d3-c1-fins-rs` 746,2 / 347,4 / 35,2, du même
ordre que `bin-c4` (441,0 / 420,4 / 0) et `p1d3-c1-fins` par étage (757,4 / 349,2 / 28,7) ici.
(La première version de ce paragraphe citait pour `bin-c3` « 260,6 et 72,1 » comme venant du
§6.2 : ces valeurs venaient en fait de fichiers non publiés, `best.csv` des passages codés de
`D:/dev/VORQALUX/work/lab/phase3-codes/`, sur l'autre écran ; le §6.5 publie pour `bin-c3` non
codé, autre écran, 246,0 et 76,1 en validation.)

Lecture (SIMULATION ; à émission identique, les écarts ci-dessous ne viennent que de la taille de
capture, telle que le simulateur la modélise) :

- **Les cellules de 2 px s'effondrent dès 2560 × 1440** : à 1,22 px capteur par cellule, `bin-c2`
  passe de 1 009,0 à 0 (GMI 0,645 → 0,262 bit par cellule, sous ce qu'exige le rendement 1/4 de
  LDPC(2016,504) choisi sur la sélection, qui décode 0,6 Kio/s sur la sélection et rien en
  validation), `pam4-c2` reste à 0. Les deux voies du palier de 1 Mio/s du §10.3 (`bin-c2`,
  `pam8-c4`) n'existent qu'en 3840 × 2160 : `pam8-c4` tombe à 0 en `gauss` et à 367,3 en `hist`.
- **Les cellules de 4 px tiennent en 2560 × 1440** (2,44 px capteur) : `bin-c4` 441,0 → 420,4
  (GMI 1,000 → 0,963), `pam4-c4` 756,6 → 336,2 ; les P1 de 1 px perdent 22 à 73 % (`p1d2-c1`
  441,0 → 345,1, `p1d3-c1-fins` par étage 757,4 → 349,2, `p1d2-c1-forts` par étage 922,4 → 251,6).
  Aucune condition n'atteint 500 Kio/s en 2560 × 1440.
- **En 1280 × 720 (0,305 px capteur par px écran), rien n'atteint 100 Kio/s** : l'information
  elle-même ne dépasse pas 132,6 Kio/s (`bin-c4`), et seuls les P1 et les mélanges décodent quelque
  chose (82,6 au plus).
- **Ancienne comparaison retirée** : les rapports « 1,2 à 3 fois » de la première version
  rapprochaient le 3840 × 2160 de l'écran A (0,914 px capteur par px écran) du 2560 × 1440 de
  l'écran 1920 × 1080 (1,129) ; ils cumulaient le changement d'écran (2,96 fois plus de cellules
  par état sur l'écran A, chacune plus petite au capteur) et celui de la capture. Exemple : `bin-c2`
  livrait 567,8 Kio/s en 2560 × 1440 sur l'écran 1920 × 1080 (2,26 px capteur par cellule) et en
  livre 0 en 2560 × 1440 sur l'écran A (1,22 px). Dans les deux jeux, ce qui décide est le nombre
  de px capteur par cellule ; c'est une lecture de ces simulations, pas une loi établie.
- Servir plusieurs tailles d'une même émission reste le compromis de MODULATIONS.md §6.1, non
  tranché ici : sur cette émission, les conditions qui portent le 1 Mio/s en 3840 × 2160 ne
  livrent rien en 2560 × 1440.

### 10.6 Limites (à lire avant tout usage des chiffres du §10)

- **Simulateur** : `vq-sim` ne reproduit pas l'optique du téléphone ; netteté réelle (flou modélisé
  par 1 px capteur), mosaïque de Bayer et dématriçage, accentuation et débruitage du traitement
  d'image, moiré entre la grille des pixels de l'écran et celle du capteur, bruit réel, obturateur
  et compression. À 0,914 px capteur par px écran, une cellule de 2 px couvre 1,83 px capteur :
  c'est l'échelle où ces effets pèsent le plus, et les résultats de `bin-c2`, `p0-c2`, `pam4-c2`,
  `p1d2-c1-forts` en dépendent entièrement. Seules les captures A-d1 de la séance diront s'ils
  tiennent.
- **Code choisi par condition et par résolution** : c'est une borne haute pour une émission unique
  servant plusieurs tailles (§9, exigence 4 ; MODULATIONS.md §6.1, amendement 4) : au §10.5, le
  code choisi diffère d'une taille à l'autre pour presque chaque condition ; les rendements
  intermédiaires du §10.3 sont un complément exploratoire (profil IRA par défaut, non optimisé).
- **Nombre d'états** : 6 par condition en sélection (2 grappes en `suite3` / `etats3`), 12 en
  validation (4 grappes ; 15 à 24 états pour les conditions vues deux fois). Les intervalles
  conservateurs restent larges : ils établissent 100 Kio/s pour 17 conditions et 500 Kio/s pour
  `pam8-c4` et `bin-c2`, ils n'établissent aucun classement entre conditions ni le palier de
  1 024 Kio/s (§10.4 : 78 états au moins pour `bin-c2` à 7/12, 93 avec 1 % d'échecs ; hors
  d'atteinte pour `pam8-c4`). Une seule paire sélection / validation par condition, un canal ; le
  3e jeu de la relecture (§10.3) ne couvre que `bin-c2` et `pam8-c4`.
- **Calibration des LLR** avec les bits connus des états de parité opposée (§2.3, §7) ; avec 6
  états, chaque moitié n'en a que 3. Brouillage par mot et CRC exigés (§9).
- **Coût de décodage** (INDICATIF, PC partagé, jusqu'à trois `vqlab` simultanés) : débit mesuré
  par fil pendant le décodage de la validation ; `bin-c2` LDPC(16128,8064) `suite3` 1,49 à
  2,29 Mbit/s codés par fil (6 à 7 itérations), soit 8 à 12 fils pour les 16,54 Mbit/s codés de
  `bin-c2` (CALCUL, arrondi à l'entier supérieur : 16,54 / 2,29 = 7,2 ; 16,54 / 1,49 = 11,1) ;
  LDPC(16128,9408) `etats3` 0,57 Mbit/s par fil (20 itérations), 29 fils (28,95) ;
  `pam8-c4` LDPC(16128,10752) `etat` 1,20 et LDPC(16128,11088) `etat` 0,99 Mbit/s par fil, soit
  11 et 13 fils pour 12,40 Mbit/s codés (10,4 et 12,5). Près du seuil, le décodeur scalaire de ce PC ne suit pas le débit en temps
  réel sur un fil. **Sur le téléphone : NOT RUN.**
- **Mémoire et durée** : `--batch 3` (sélection) et `--batch 2` (validation) ; magasin de 610 Mio
  au plus ; ≈ 21 à 41 min par passage complet de 14 conditions sur ce PC partagé (§10.1).

### 10.7 Ce qui pourrait franchir 1 024 Kio/s : HYPOTHÈSES à tester, pas des résultats

Avec la liste de codes par défaut, aucune condition de la campagne n'atteint 1 024 Kio/s, même en
estimation ponctuelle ; les plus proches sont `bin-c2` (1 009,0) et `pam8-c4` en `hist`
(1 004,1), toutes deux limitées par le rendement du code et non par le canal (§10.3). Par la GMI
et la densité de cellules (CALCUL sur les chiffres du §10.2) :

1. **`bin-c2` avec un LDPC de rendement 0,55 à 0,6** (présent dans la campagne ; seul le code
   change) : GMI 0,645 bit par cellule, 1 102 500 cellules par état, brut 2 018,7 Kio/s ; un
   rendement 7/12 décode 818 blocs sur 820 en validation (1 174,3 Kio/s ponctuel) et 1 285 sur
   1 298 sur le 3e jeu (1 165,1), mais seulement avec permutation entre états (`etat`, `etats3` ;
   17 à 20 % d'échecs sans, §10.3). Pour l'établir, au moins 78 états de `bin-c2` en 3840 × 2160 si
   aucun bloc n'échoue, ≈ 93 avec 1 % d'échecs (§10.4) : soit ≈ 5,2 à 6,2 s d'affichage, possible
   dans une seule rafale de 386 images si la campagne y consacre l'essentiel du tour.
2. **PAM-8 4 px en LLR `hist` à 11/16** : 1 035,4 ponctuel (1 030,4 sur le 3e jeu, 609 blocs
   sur 612), mais plafond trop proche du palier pour être établi (346 états sans aucun échec ;
   hors d'atteinte avec 1 % d'échecs). Un PAM-8 de 3 px (`pam8-c3`, ABSENT) aurait un brut de
   2 688,6 Kio/s (489 450 cellules par état, comme `bin-c3-rs`) : il franchirait 1 024 Kio/s dès
   0,38 bit utile par bit émis si sa GMI par bit restait au-dessus de ≈ 0,45 ; à 2,74 px capteur
   par cellule, elle est inconnue (0,737 par bit à 4 px en `hist`). Même raisonnement pour
   `pam4-c3` (ABSENT, brut 1 792,4 Kio/s, 0,57 bit utile par bit requis ; GMI par bit 0,854 à 4 px
   et 0,28 à 2 px).
3. **P1 D2 1 px « forts » codé par étage avec des rendements intermédiaires** : GMI par étage
   B 483,2 + E1 680,7 + E2 81,7 = 1 245,6 Kio/s ; la somme d'étages actuelle (922,4) en prend
   74 %. Il faudrait ≈ 82 % : par exemple B à 7/8 (441,6) et E1 à ≥ 0,385 bit par bit (GMI 0,450),
   non essayé (rendements par étage 7/8 et 3/8 : NOT RUN), et sans intervalle par étage.
4. **Cellules plus petites** : non. `bin-c1` (0,914 px capteur par cellule) garde 0,143 bit par
   cellule, sous le plus bas rendement de la liste, et `cell_px` est entier (rien entre 1 et 2 px
   sans changer le code). **Cadence d'états** : 15 états/s ici ; une tenue 6 (20 états/s) donnerait
   ×1,33 à canal égal, si la question (c) de la séance montre des états entiers à cette cadence
   (PLAN_EXPERIENCES.md (c)).

Aucune de ces pistes ne figure dans la campagne de séance ; les ajouter est une décision de
l'orchestrateur, et toute condition ajoutée devrait d'abord être simulée avec ce même protocole.
