# FF1 : diagnostic RÉFÉRENCÉ d'une rafale du produit (`ff1-labreplay ff1-run`)

Date : 2026-12-04. Base : `HEAD` 260218d plus les modifications non commitées du workflow de
préparation de la séance B. Cadre : ADR 0012 (décisions du 2026-12-03, précisions L4 à L6),
procédure `research/reports/FF1_seanceB_procedure.md` (§6 « si une rafale échoue »). Pièces :
`research/reports/data/ff1_diag/` (README). Étiquettes : TEST (logiciel), SIMULATION (caméra
synthétique `vorqalux fast-synth`, non calibrée), REJEU (lecture hors ligne d'un jeu filmé),
CALCUL, NOT RUN, « non établi ».

**Statut en une phrase.** L'outil existe et tourne : à partir du jeu filmé, du fichier émis et du
journal de l'émetteur, il régénère les bits affichés de chaque état, mesure le canal cellule par
cellule et REJOUE EN COSET les douze codes du labo sur la rafale ; validé uniquement en
SIMULATION (caméra identité et caméra synthétique, petit format et une fois en pleine résolution) :
**aucune trame FF1 n'a encore été filmée par un téléphone**, rien de ce rapport ne mesure le canal
réel.

## 1. Pourquoi

La procédure de la séance B disait (§6) qu'en cas d'échec « le rejeu en coset du labo est
impossible sur une trame produit » et qu'« un outil qui comparerait cellule par cellule ces images
à la capture n'existe pas encore ». Or l'émission est déterministe (TEST du lot L5) : fichier
(contenu ET nom, qui entre dans le manifeste), réglages et compteur initial (ligne `start` du
journal `vorqalux-ff1-txlog-1`) suffisent à reproduire chaque image affichée, donc les bits de
chaque cellule de données. Avec ces bits, une rafale de TRANSFERT devient une mesure de labo :
erreur dure et information mutuelle par cellule, carte spatiale, et réponse à « qu'aurait donné
chaque rendement sur CETTE rafale ? ».

## 2. Ce que fait l'outil

Commande `ff1-run` de `ff1-labreplay` (outil de labo HORS workspace, `crates/fast/labreplay`,
fichiers `src/ff1ref.rs` et `src/ff1run.rs` ; le mode `run` existant n'est pas modifié).

1. **Référence** (`ff1ref.rs`) : réglages lus dans la ligne `start` du journal (format, code,
   jeu de codes, ε, ρ, W, tour unique ou carrousel, compteur initial, tenue, fréquence) ; options
   en ligne de commande prioritaires, toute contradiction avec le journal écrite en
   AVERTISSEMENT. Régénération par les MÊMES fonctions que `vorqalux-tx send --profile fast`
   (`TxSession::open` avec la politique P0 et les réglages par défaut, `Ff1StateProducer`,
   `Ff1Renderer` drapeaux 0 et étiquette du manifeste). Les bits affichés sont relus dans l'image
   régénérée (pixel du coin de chaque cellule de données, ordre ligne-major = ordre de
   `StateObservation::soft`), puis recontrôlés pour les trois premiers états contre le flux
   recalculé indépendamment (charges → `BlockCodec::encode` → bourrage → π). Contrôles
   d'identité : SHA-256, taille et nom du fichier, manifeste, étiquette, chunks, blocs et
   symboles par état contre le journal ; SHA-256 de chaque image régénérée contre la ligne
   `state` du journal (chemin hors écran) ou contre `--tx-states` (index `states.jsonl` d'une
   ré-émission hors écran, voir §3) ; composition de chaque état (blocs de manifeste, de données,
   de rattrapage, de bourrage, symboles), tour et fenêtre contre le journal (chemin écran comme
   hors écran) ; bits de bourrage relus = générateur public (`padding_bits`).
2. **Front et récepteur du produit** : `vq_fast::ff1::Ff1Receiver` aux réglages de `vorqalux
   fast-decode` (front par défaut, moyenne des observations, a-hist64x2-w8, lots de 16, jeu de
   codes du journal), mêmes entrées par image (horodatage capteur brut, `dropped_before`). Seul
   ajout à la crate produit : `Ff1Receiver::keep_observations(true)` /
   `take_observations()` (API additive, §8) rend, pour chaque état décodé, le groupe
   d'observations remis à son décodeur. **L'association image → état est celle du produit** :
   compteur du bandeau, ou identité prédite par le front quand aucun bandeau n'est lu (colonne
   `identifiee_par_precedente` de `frames.csv`) ; l'outil ne devine rien. Un « oracle
   d'identité » de diagnostic (étiqueté) compare chaque observation aux bits des états voisins
   `c − 1` et `c + 1` et signale celles qui ressemblent nettement plus à un voisin (≥ 10 points
   d'erreur dure de moins) ; il ne change aucun décodage. Il ne regarde que `c ± 1` : depuis la
   relecture, une observation à plus de 30 % d'erreur dure contre l'état attribué SANS voisin plus
   proche est comptée à part, « identité douteuse » (état plus éloigné, image à cheval, ou canal
   très mauvais ; colonne `identite_douteuse` de `observations.csv`, `verdict.json` →
   `obs_doubtful_identity`). **Déclenchement de l'oracle sur une identité réellement fausse : non
   établi** (jamais exercé en SIMULATION : le front du produit résout l'identité rangée par rangée
   par les règles, et aucune capture construite ne l'a trompé) ; le chemin « images sans bandeau
   lu » est, lui, exercé par un test (§7).
3. **Mesure du canal** (bits affichés connus) : erreur dure par observation et par état
   (décision `y ≥ 0,5`, comme `states.csv` du mode `run`), pilotes, carte par zones (8 × 5 par
   défaut), information mutuelle **avec la définition du labo** : estimateur plug-in corrigé de
   Miller-Madow de `vq_lab_core::metrics::MiHistogram` (METRIQUES.md §5), 2 symboles × 64 cases
   sur `[−0,5 ; 1,5]` (`clamp(16·2ᵇ, 64, 256)` cases sur `soft_range` d'une modulation binaire,
   comme `analyze.rs`), sur la moyenne des observations et sur les observations isolées ; GMI des
   LLR signés par les bits affichés, `GMI = 1 − E[log2(1 + e^{−λ̃})]` (CODES.md §2.4, `eval::Gmi`
   recopié de `llr.rs::GmiAccum` du labo).
4. **Rejeu en coset** de chaque code : FF1 0 à 6 et LDPC(16128, ·) aux rendements 1/3, 1/2, 2/3,
   3/4, 5/6 (la liste `CODES` du mode `run`) ; méthode figée (a-hist64x2-w8, moyenne des
   observations, décodeur entier par lots de 16 = `entier_lot16`) ; autres étalonnages aveugles
   (`a-*`, `b-*`) par `--calibs` ; les étalonnages oracle (qui exigent tous les états d'avance)
   sont refusés.
5. **Comparaison au produit** pour le code réellement affiché : décodage du produit, rejeu RÉEL
   (chaîne `BlockCodec` avec les vraies graines, charges comparées à celles de l'émetteur) et
   rejeu coset doivent concorder bloc à bloc ; `--fast-decode <rapport/>` compare en plus état par
   état au `etats.csv` d'un vrai passage de `vorqalux fast-decode`.
6. **Verdict** (`summary.txt`, `verdict.json`, code de retour) : 0 `RÉFÉRENCE COHÉRENTE` ;
   3 `RÉFÉRENCE INCOHÉRENTE (identité de l'émission | données | empreintes | relecture |
   compteurs filmés hors de l'émission journalisée | étiquette)` : AUCUN tableau de rejeu n'est
   alors écrit ; 4 écarts rejeu / produit (à expliquer, `produit_rejeu.csv`) ; 5 aucun état
   décodé par le produit ; **6 `RÉFÉRENCE PARTIELLEMENT INCOHÉRENTE`** ; 1 erreur. Un état est
   « incohérent » quand son erreur dure dépasse 30 % ET dépasse de 20 points celle de ses pilotes
   (les pilotes ne dépendent que de l'étiquette et du compteur lus dans le bandeau : pilotes bien
   lus et données à ≈ 50 % = mauvaise référence, pas mauvais canal) ; au moins la moitié des
   états incohérents → 3 (« données ») ; arrêt anticipé si 90 % des 12 premiers états le sont. Une
   majorité d'états de l'étiquette aux compteurs HORS de l'émission journalisée (journal d'une
   autre émission du même fichier : même manifeste, même étiquette, autre compteur initial ;
   F-r2, F-r3 et F-r4 émettent tous `f30m.bin`) → 3 (« compteurs filmés hors de l'émission
   journalisée »), plages des compteurs filmés et journalisés dans `summary.txt` ; aucun état à
   l'étiquette du journal → 3 (« étiquette »).
   **Correction après relecture.** Avant, moins de la moitié d'états incohérents laissait le
   verdict à 0 (« cohérente ») et ces états sortaient SANS BRUIT des tableaux et de la
   comparaison au produit (un tiers d'états faux passait : TEST du relecteur) ; un journal d'une
   autre émission du même fichier sans recouvrement des compteurs donnait 5. Désormais au moins
   un état incohérent ou hors de l'émission (sans atteindre les seuils du code 3) → **6** (ou 4
   s'il y a aussi des écarts au produit), compteurs listés (`verdict.json` →
   `incoherent_counters`, `outside_counters_range`), états marqués
   `non_evalue_reference_incoherente` dans `produit_rejeu.csv` (colonne `statut`), mention
   « EXCLUS … pertes calculées SANS eux » en tête du tableau des codes ; leurs cellules ne
   nourrissent plus l'étalonnage des codes NON affichés (dont la queue « connue » serait faite de
   cellules de données aux bits régénérés faux ; pour le code affiché, cette queue n'est que le
   bourrage du générateur public, exact quel que soit l'état, comme dans le produit).

Sorties (`--out DIR`) :

| Fichier | Contenu |
|---|---|
| `summary.txt`, `verdict.json` | identité, contrôles, canal, carte, produit contre rejeu, tableau des codes, coûts, verdict |
| `frames.csv` | par image : verrouillage, marqueurs, échelle, bandeaux (compteur ou `refus:motif`), étiquette, époque, identité prédite, observations attribuées, erreur dure de chaque observation |
| `observations.csv` | par observation : état attribué, erreurs contre `c`, `c − 1`, `c + 1`, décalage de l'oracle d'identité, pilotes, rangées propres, identité douteuse |
| `states.csv` | par état : rang d'émission, tour, fenêtre, session, cohérence, couverture, erreur dure, pilotes, écarts de bourrage, information mutuelle, GMI, SHA-256 régénéré et contrôle, composition, journal (rafraîchissements, prolongé), décompte du produit, rejeu réel et coset du code affiché |
| `zones.csv`, `zones_etats.csv` | erreur dure par zone, globale et par état |
| `produit_rejeu.csv` | code affiché, par état : produit (décodés, non convergents, CRC faux, effacés, en-tête rejeté, charges fausses), rejeu réel, rejeu coset, blocs en désaccord, cellules de référence de l'étalonnage, `statut` (`compare` ou `non_evalue_reference_incoherente`) |
| `reference.csv` | chaque état régénéré : composition, SHA-256, contrôles contre le journal et `--tx-states`, contrôle flux ↔ image |
| `blocks.csv`, `state_codes.csv`, `state_obs.csv`, `ff1_blocks.csv` | **mêmes colonnes que le mode `run`** (`cond` = code affiché, `label` = `ff1-c<code>-t<tenue>`, `perm` = `ff1`, `visit` = 0) |
| `gmi.csv` | GMI par (étalonnage, code) (format propre : l'ensemble des cellules connues dépend du code) |
| `analyse/conditions.csv` | `label,states_displayed,duration_s,states_seen` pour `net_rates.py --lab DIR` : états affichés = étendue des rangs évalués (compteurs consécutifs à l'émission), durée = Σ `refreshes_est` / fréquence du journal (nominale si une ligne manque) |

`net_rates.py` (`research/reports/data/ff1_hauts_rendements/`) s'applique tel quel : `table`,
`chain`, `states`, `obs` avec `--lab DIR --replay DIR` (TEST : `pleine_c3_net_rates_table.csv`).

## 3. Commande à lancer après une rafale de la séance B

Entrées : le jeu rapatrié (dossier contenant `meta.json`, `frames.jsonl`, `luma.raw`), le fichier
émis SOUS SON NOM D'ORIGINE (le nom entre dans le manifeste et l'étiquette : une copie renommée est
refusée), le journal de l'émetteur. Disposition de l'outillage du labo (`lab-run.sh --step F-rN
--ff1 <fichier>`, procédure §2) : jeu `$VQLAB_SESSION/F-rN/capture/<jeu>` (`run.json` → `set`),
journal `$VQLAB_SESSION/F-rN/tx_log.jsonl`, rapport de `fast-decode` (`--finish … --ff1-decode`)
`$VQLAB_SESSION/F-rN/decode/rapport`, fichier `$B/f24m.bin` (F-r1) ou `$B/f30m.bin` (F-r2 à
F-r4 ; chemin exact : `run.json` → `ff1.tx_args[1]`). Le brut doit être LOCAL : après `--finish
… --offload` (qui supprime le brut local), `research/lab/tools/remote/vqremote.sh fetch-raw F-rN` d'abord
(7,2 Gio de plus sur D:, procédure §4). Avec les variables du §0 de la procédure :

```bash
cd D:/dev/VORQALUX/VORQALUX_V3 && source tools/env.sh
# Une fois (procédure §0) : outil de labo hors workspace, répertoire cible dédié, Cargo.lock non
# suivi supprimé aussitôt.
(cd crates/fast/labreplay && CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/ff1-labreplay \
  cargo build --release --offline) && rm crates/fast/labreplay/Cargo.lock
LR=D:/dev/VORQALUX/.target/ff1-labreplay/release/ff1-labreplay.exe
S=F-r2; F=$B/f30m.bin
J=$VQLAB_SESSION/$S/capture/$(PYTHONIOENCODING=utf-8 python -I -X utf8 -c "import json; print(json.load(open('$VQLAB_SESSION/$S/run.json', encoding='utf-8'))['set'])")
$LR ff1-run --capture $J --file $F --txlog $VQLAB_SESSION/$S/tx_log.jsonl \
    --fast-decode $VQLAB_SESSION/$S/decode/rapport --out $VQLAB_SESSION/$S/diag
echo "code de retour : $?"     # 0 cohérente, 3 INCOHÉRENTE, 4 écarts rejeu/produit, 5 rien décodé, 6 PARTIELLE
# Débits NET des rendements rejoués (CALCUL sur REJEU) :
PYTHONIOENCODING=utf-8 python -I -X utf8 research/reports/data/ff1_hauts_rendements/net_rates.py \
    table --repo . --name $S --lab $VQLAB_SESSION/$S/diag --replay $VQLAB_SESSION/$S/diag \
    --out $VQLAB_SESSION/$S/diag/net.csv
```

Le journal d'un émetteur À L'ÉCRAN ne porte pas d'empreinte par état (seulement la composition,
contrôlée) ; pour comparer aussi les SHA-256 des images, ré-émettre hors écran (aucune fenêtre)
avec le compteur initial du journal puis passer l'index : `$TX send $F --profile fast --code N
--initial-counter <compteur de la ligne start> --offscreen $VQLAB_SESSION/$S/ref --states
<dernier rang du journal + 1>` puis `--tx-states $VQLAB_SESSION/$S/ref/states.jsonl` (l'option
`--store raw` n'est PAS nécessaire, 6,4 Mo par état sinon). Ces empreintes ne contrôlent que la
RÉGÉNÉRATION contre l'émission journalisée, pas ce que la caméra a filmé : une capture mêlant deux
émissions du même fichier garde des empreintes toutes conformes, seule la cohérence données /
pilotes la démasque (TEST `partial_or_foreign_reference_is_never_coherent`, §7). Pour la rafale
4 (code expérimental), le journal porte `experimental_code` : rien à ajouter.

Options utiles : `--frames a..b` (sous-plage), `--codes tous|ff1|affiche|0,3,16128:2/3`,
`--calibs a-hist64x2-w8,a-gauss-w8,…`, `--chain-coset` (chaîne `BlockCodec` en coset aussi pour
les codes FF1 non affichés : CRC et mots faux, décodage doublé), `--zones 8x5`,
`--force-reference` (mesure quand même contre une référence refusée, pour voir les ≈ 50 %).

**Durée sur ce PC** (TEST, mesure unique) : rafale pleine résolution de 120 images / 60 états,
douze codes, 32 fils : **30,0 s** au total (front du produit 83 ms par image, régénération
18 ms par état, évaluation 0,30 s par état) : machine alors peu chargée. CALCUL pour une rafale de
la séance B (932 images, ≈ 465 états en 31 s) : ≈ 932 × 0,083 + 465 × 0,32 ≈ **3,8 min** dans le
même état de la machine ; si la lenteur relevée aux lots L5 et L6 revient (front 388 à 451 ms
par image, ≈ 5 fois plus), **≈ 15 à 20 min** (non mesuré sur un jeu de 932 images). Mémoire :
bits compactés et charges de chaque état régénéré gardés (CALCUL ≈ 0,23 Mo par état, ≈ 105 Mo
pour 465 états au code 3) plus le récepteur. Le jeu est relu une fois, en flux. Mesure de la
relecture (TEST, SIMULATION, fichier de 30 Mio, code 3, 400 images 3840 × 2160, 200 états) :
83,5 s, pic mémoire 420 Mo ; extrapolation (CALCUL) ≈ 3,3 min pour 932 images.

## 4. Ce que valent ses chiffres

Statut : **REJEU en coset référencé**, le même que les rejeux du labo (`run` sur A-d1, A-r2,
rafale du soir) : une mesure du canal et de ce qu'auraient donné des codes sur LES MÊMES IMAGES,
pas un transfert. Seul `fast-decode` (SHA-256 relu) établit un transfert.

**Rigueur du coset.**
- Code affiché : les bits affichés sont un vrai mot de code brouillé. Le rejeu RÉEL rejoue la
  chaîne du produit (mêmes LLR, mêmes graines, CRC32C, en-têtes) ; le rejeu COSET signe les LLR
  par les bits affichés et vise le mot nul : `λ·(1 − 2t)` avec `t = c ⊕ s` (`c` mot de code, `s`
  suite de brouillage) est exactement ce que `BlockCodec` décode après débrouillage, signé par
  `c`. Le min-sum entier est symétrique (saturation à ± 127 des deux côtés, `quantize_llr`) :
  rejeu coset = produit bloc à bloc, un « mot faux » du coset (convergence vers un autre mot)
  étant un « CRC faux » du produit. Vérifié dans TOUS les passages du §6 : 0 bloc en désaccord,
  dont l'état où le coset trouve 1 mot faux et le produit 1 CRC faux (§6.2).
- Autres codes : les bits affichés ne sont pas un mot du code X ; la méthode du coset (déjà celle
  du mode `run`) évalue « un mot de X dont les bits auraient été ceux-ci ». Elle est sans biais si
  (a) le décodeur est symétrique (oui, ci-dessus) et (b) les erreurs du canal ne dépendent pas de
  la structure du code : les bits affichés sont pseudo-aléatoires et équilibrés (brouillage par
  bloc et bourrage du générateur public ; fraction de 1 mesurée dans `summary.txt` : 0,50024 sur
  10 584 000 cellules de la rafale petit format au flou 1,3), donc les voisinages (flou, interférence entre cellules) ont la même loi qu'avec un
  vrai mot de X. La validation (iv) du §6.4 le confirme sur la caméra synthétique.
- Pilotes : traités comme dans le produit (niveaux du générateur, appris par l'étalonnage, jamais
  décodés). Bourrage : pour le code X, les `D − B_X·n_X` cellules de queue de π sont des cellules
  connues de l'étalonnage avec leurs bits affichés, comme le bourrage d'une vraie trame de code X
  (bits pseudo-aléatoires dans les deux cas) ; l'étalonnage de chaque code a sa propre fenêtre de
  8 états, ses propres exclusions (accord des références < 75 %) et repart à chaque époque du
  récepteur, comme `Ff1StateDecoder`.

**Convention de découpage** (celle du produit, transposée à chaque code) : `B_X = ⌊D / n_X⌋`
blocs aux positions `flux[j·n_X ..]` de la permutation FF1 de l'écran (π ne dépend que de `D`),
queue en bourrage connu ; pour les LDPC(16128, ·) du labo, même convention (permutation FF1, et non
`etat-labo` du mode `run` : les chiffres de ces cinq codes ne se comparent donc pas ligne à ligne
avec les rejeux lab-frame).

**Ce que le rejeu ne dit pas.**
- Un autre code change le nombre de blocs et de symboles par état, le bourrage, les quotas du
  carrousel et le nombre d'états nécessaires : le rejeu donne un TAUX DE BLOCS PERDUS par code sur
  ces images ; le débit (NET de `net_rates.py`, règle D5) en est un CALCUL, pas un transfert.
- Les états que le produit n'a pas décodés (aucune observation retenue, images perdues, états
  abandonnés à un changement d'époque) n'existent pas pour le rejeu : `net_rates.py` les compte
  comme perdus entre le premier et le dernier rang évalués ; les observations refusées par le
  récepteur (tardives, au-delà de 8 par état) ne sont pas rejouées.
- Une image sans bandeau lu dont l'identité prédite est fausse dégrade l'état comme dans le
  produit ; l'oracle d'identité DOIT la signaler (voisin `c ± 1`, ou « identité douteuse » pour
  un état plus éloigné), déclenchement **non établi**, jamais exercé en SIMULATION (§2, point 2),
  et ne la corrige pas (pas de mode « oracle d'état »
  qui ré-attribuerait les images : NON RÉALISÉ, il exigerait de démoduler hors du front du
  produit).
- Étalonnages oracle (`o-*`) : non pris en charge (ils exigent tous les états d'avance).
- Rien sur le canal réel tant qu'aucune rafale n'a été filmée.

## 5. Ce qui a été vérifié de la référence

TEST sur toutes les rafales du §6 : identité conforme au journal ; SHA-256 de 120 images
(60 états × journal et `--tx-states`) identiques ; compositions identiques ; contrôle flux ↔
image 3 / 3 ; 0 pixel de cellule ni noir ni blanc ; bourrage relu = générateur (0 écart sur
390 960 bits en pleine résolution) ; compteur rebouclé (compteur initial 4 294 967 270 en petit
format : passage par 2³² sans effet).

## 6. Validation sans téléphone (SIMULATION)

Rafales fabriquées par le VRAI émetteur hors écran (`vorqalux-tx send --profile fast --offscreen
… --store raw`, aucune fenêtre), filmées par la caméra identité (les images de l'émetteur, deux
par état) ou par la caméra synthétique du produit (`vorqalux fast-synth --emitted`, graine 1,
flou `--blur` réglable), décodées par `vorqalux fast-decode`, puis `ff1-run`. Petit format :
écran 1280 × 800, M = 8, capteur 1408 × 880, 60 états (scripts `cas.sh`, `matrice.sh`, pièces).

### 6.1 (i) Caméra identité ou quasi parfaite

- TEST cargo `identity_camera_then_wrong_references` (24 états, code 1, `--chain-coset`) : verdict
  cohérent, **0 erreur dure**, les douze codes décodent tous leurs blocs, 0 mot faux, chaîne
  `BlockCodec` 0 perte pour les sept codes FF1, empreintes contrôlées, produit = rejeu.
- La caméra synthétique « par défaut » n'est PAS quasi parfaite : 5,3 % d'erreur dure (flou
  1,0 px, ≈ 1,047 px capteur par px écran : erreurs surtout déterministes, la moyenne de deux
  observations n'y change presque rien), information mutuelle 0,839 bit par cellule.

### 6.2 (ii) Caméra dégradée : rejeu = produit bloc à bloc

| Rafale (SIMULATION) | Erreur dure | Code affiché, blocs perdus | Concordance produit / rejeu réel / coset | `fast-decode` (etats.csv) |
|---|---|---|---|---|
| petit, code 1, flou 1,0 | 5,28 % | 0 / 600 | 60 états, 0 bloc en désaccord | 60 / 60 états identiques |
| petit, code 1, flou 1,3 | 13,94 % | **29 / 600 (4,83 %)**, dont 1 CRC faux | 60 états, 0 bloc en désaccord ; l'unique mot faux du coset = l'unique CRC faux du produit (compteur 4 294 967 295) | 60 / 60 |
| petit, code 5, flou 1,0 | 5,31 % | 2 / 540 | 0 désaccord | 60 / 60 |
| petit, code 6, flou 1,0 (`fast-decode` : rien reçu) | 5,31 % | 480 / 480 | 0 désaccord | 60 / 60 |
| **pleine résolution**, code 3, flou 1,0 (3200 × 2000 → 3840 × 2160, 120 images, 950 Mo, supprimé aussitôt) | 5,33 % | 0 / 3 540 | 60 états, 0 désaccord, étalonnages identiques (références 17 500 + 6 516 cellules) | 60 / 60 |

TEST cargo `degraded_camera_matches_the_product_block_by_block` (flou 1,3, code 1, 40 états) :
pertes partielles au code affiché, 0 désaccord, `fast-decode` identique état par état.

La rafale au code 6 illustre l'usage visé : `fast-decode` rend « rien reçu », le diagnostic dit
pourquoi (5,3 % d'erreur dure, pilotes lus, codes 0 à 4 sans perte, code 5 à 0,74 %, code 6 à
100 % : rendement trop haut pour ce canal).

### 6.3 (iii) Contrôles négatifs

| Référence fausse | Verdict | Mesure |
|---|---|---|
| Fichier différent (petit format) | `RÉFÉRENCE INCOHÉRENTE (identité de l'émission)`, code 3, avant toute lecture du jeu : SHA-256, nom, manifeste, étiquette ≠ journal | - |
| Même, `--force-reference` | `RÉFÉRENCE INCOHÉRENTE (données, empreintes)`, code 3, aucun tableau | erreur dure **49,99 %** sur 60 états, pilotes 5,2 % |
| Compteur initial + 5 (option contraire au journal, avertie) | `RÉFÉRENCE INCOHÉRENTE (données, empreintes)`, code 3, arrêt anticipé après 12 états | **46,7 %** (la case du manifeste du bloc 0, brouillée par le même compteur, coïncide), pilotes 5,2 % |
| Pleine résolution, compteur initial + 1 | idem, arrêt anticipé | 49,4 à 49,6 % par état, pilotes ≤ 5,4 % |
| Capture mêlant deux émissions du MÊME fichier (40 états de A puis 20 de C aux compteurs suivants), journal de A à l'écran (sans empreinte) ou hors écran (empreintes) | `RÉFÉRENCE PARTIELLEMENT INCOHÉRENTE`, **code 6** (avant correction : `RÉFÉRENCE COHÉRENTE`, code 0) ; 20 compteurs listés, `blocks.csv` sur les 40 états de A seulement ; empreintes : 60 comparées, 0 écart | 20 états incohérents à 46,3 % d'erreur dure, pilotes 0 % ; 40 états cohérents à 0 % |
| Journal d'une autre émission du même fichier, compteurs sans recouvrement | `RÉFÉRENCE INCOHÉRENTE (compteurs filmés hors de l'émission journalisée)`, **code 3** (avant : code 5, « aucun état évalué ») ; aucun tableau | 60 états hors de l'émission, plages filmée et journalisée affichées |

TEST cargo : les trois premiers cas (caméra identité), aucun `blocks.csv` écrit ; les deux
derniers (caméra identité, petit format), test `partial_or_foreign_reference_is_never_coherent`
ajouté après la relecture.

### 6.4 (iv) « Qu'aurait donné chaque rendement ? » contre de vraies rafales

Même caméra synthétique (même flou, même graine), une rafale réelle par code ; le rejeu coset de
chaque rafale prédit les pertes de tous les codes ; comparaison aux pertes MESURÉES par
`fast-decode` sur la rafale émise à ce code (`matrice_petit_format.csv`, 12 rafales, 60 états
chacune) :

| Canal (flou) | Code évalué | Prédit (rafale émise au code…) | Mesuré (`fast-decode`, rafale à ce code) | Écart |
|---|---|---|---|---|
| 1,0 | 5 (4/5) | 1 / 540 (code 1), 0 (code 3), 1 (code 4), 4 (code 6) | 2 / 540 | − 0,37 à + 0,37 point |
| 1,0 | 3, 4 | 0 (tous) | 0 | 0 |
| 1,0 | 6 (5/6) | 100 % (tous) | 100 % | 0 |
| 1,15 | **3 (2/3)** | **85,2 %** (code 1), 89,3 % (code 2), 89,6 % (code 4) | **87,4 %** (472 / 540) | − 2,2 à + 2,2 points |
| 1,15 | 2 (4/7) | 0 (codes 1, 3, 4) | 0 | 0 |
| 1,15 | 4 (3/4) | 100 % | 100 % | 0 |
| 1,3 | 0 (1/3) | 9 / 540 (code 1), 9 (code 2) | 9 / 540 | 0 |
| 1,3 | 1 (1/2) | 4,67 % (code 0), 4,50 % (code 2) | 4,83 % | − 0,33 à − 0,17 point |
| 1,3 | 2 (4/7) | 100 % | 100 % | 0 |

Plus de deux rendements au-dessus du code affiché (codes 3, 4, 5, 6 depuis la rafale du code 1,
code 3 depuis celle du code 2) et au-dessous (codes 0, 1 depuis celle du code 2) : la prédiction
tient à ≤ 2,3 points près, falaises comprises. TEST cargo
`higher_rate_replay_agrees_with_a_real_burst` (flou 1,15 : code 3 prédit par la rafale du code 1
contre code 3 mesuré, tolérance 10 points ; passé). Limite : caméra synthétique, rafales courtes
(60 états), un seul tirage par cas ; rien n'est établi pour le canal réel.

## 7. Non-régression et validation

- Mode `run` : code inchangé (seuls ajouts dans `main.rs` : deux `mod`, une branche de commande,
  l'aide). Rejeu complet de A-d1 (`run --capture …/A-d1/capture/s1_A-d1_091552 --campaign
  …/tools-1f871d2/lab/campaigns/seance1/modulations_ecranA.json --lab …/A-d1`, 494 s, 32 fils)
  comparé à la référence du lot L1 par `research/reports/data/ff1_L3/compare_l1.py` : **2 142 lignes
  communes, toutes identiques** (blocs corrects, mots faux, itérations moyennes ; écart maximal
  0 bloc), 0 ligne seulement ancienne, 1 656 lignes seulement nouvelles (codes ajoutés par le lot
  « hauts rendements », attendues) ; passe B : 28 642 645 cellules identiques bit à bit au front
  du labo (TEST, REJEU ; `compare_ad1_run.txt`).
- `cargo test` de `ff1-labreplay` (release, hors workspace) : 2 tests unitaires + 3 tests
  d'intégration, **5 réussis, 0 échec** (≈ 1 min ; ils exigent les binaires `vorqalux-tx` et
  `vorqalux` construits en release dans `.target/main`, sinon ils échouent avec un message).
  Après la relecture, deux tests d'intégration de plus : `partial_or_foreign_reference_is_never_coherent`
  (§6.3) et `masked_banners_go_through_the_front_prediction` (bandeaux recouverts de gris sur une
  partie des images de la caméra identité : chemin « images sans bandeau avec observation »
  exercé, ≥ 5 images, référence cohérente, 0 erreur dure, 0 observation signalée par l'oracle ni
  douteuse ; il N'établit PAS que l'oracle se déclenche sur une identité fausse).
- `cargo clippy --release --all-targets -- -D warnings` sur `ff1-labreplay` : propre pour les
  fichiers de ce lot ; deux avertissements PRÉEXISTANTS dans `src/ff1.rs` (non modifié :
  `type_complexity` l. 199, `needless_range_loop` l. 337), constatés en lançant clippy avec ces
  deux lints écartés : rien d'autre.
- Workspace (crate `vq-fast` touchée) : `cargo test --workspace --offline --no-fail-fast` **677
  réussis, 0 échec, 17 ignorés** (référence 676 / 0 / 17 ; + 1 : le test de l'API additive) ;
  `cargo clippy --workspace --all-targets --offline -- -D warnings` propre.
- `cargo fmt -p vq-fast -- --check` propre ; nouveaux fichiers de l'outil formatés par `rustfmt`
  un à un (`src/ff1.rs`, déjà non conforme à `HEAD`, n'est pas reformaté) ; `git diff --stat`
  identique avec et sans `--ignore-cr-at-eol` ; fichiers nouveaux en LF.

## 8. Modifications du code

| Fichier | Nature |
|---|---|
| `crates/fast/src/ff1/receiver.rs` | ADDITIF : champ privé `kept` (défaut `None`), `Ff1Receiver::keep_observations(bool)` et `take_observations()`. Sans activation, rien ne change (aucun vecteur, aucun comportement) ; activée, seul le groupe d'observations déjà combiné et décodé est gardé après le décodage |
| `crates/fast/tests/ff1_loop.rs` | test `kept_observations_follow_the_decoded_states` (états identiques avec et sans l'option, un groupe par état, redécodage identique) |
| `crates/fast/labreplay/Cargo.toml` | dépendances internes `vq-sched` et `vq-content` (crates du workspace, aucune crate externe nouvelle) |
| `crates/fast/labreplay/src/main.rs` | `mod ff1ref; mod ff1run;`, commande `ff1-run`, aide |
| `crates/fast/labreplay/src/ff1ref.rs`, `src/ff1run.rs`, `tests/ff1_run.rs` | nouveaux |

Aucun fichier de `research/lab/`, de `apps/`, de `crates/sched` ni la procédure de la séance B n'est
modifié par ce lot.

## 9. Limites, points ouverts

- **Aucune trame FF1 filmée** : tout est SIMULATION ; le comportement sur un vrai jeu de 7,2 Gio
  (durée, mémoire, images sans bandeau) est **non établi**.
- Le journal à l'écran n'a pas d'empreinte par état : sans `--tx-states`, l'identité des images
  repose sur l'identité de l'émission, la composition des états et la cohérence données /
  pilotes (une référence fausse donne ≈ 50 % d'erreur, §6.3).
- Fichier renommé après l'émission : refusé (le nom entre dans le manifeste) ; le copier sous son
  nom d'origine.
- Durées : une seule mesure pleine résolution (60 états) ; l'estimation pour 932 images est un
  CALCUL.
- Oracle d'identité : diagnostic seulement ; pas de ré-attribution des images ; son
  déclenchement sur une identité fausse est **non établi** (jamais exercé en SIMULATION).
- Le verdict 6 compte comme incohérent tout état à plus de 30 % d'erreur dure et 20 points
  au-dessus de ses pilotes : sur un vrai canal, un tel état isolé (image à cheval sur deux états
  par exemple) donnerait aussi 6 ; c'est voulu (rien de silencieux), à expliquer au cas par cas.
- Incident de procédure : un `sed -i` a été lancé une fois, par erreur, sur un fichier NOUVEAU de
  ce lot (`crates/fast/labreplay/tests/ff1_run.rs`, LF) pour ajouter `--chain-coset` à un appel ;
  la modification était celle voulue, le fichier est resté en LF, la copie `.bak` créée a été
  supprimée ; aucun fichier existant du dépôt n'a été touché par `sed`.

## 10. Intégration à la procédure de la séance B

Fait le 2026-12-04 après la relecture : l'usage de l'outil (commande exacte avec la disposition
des étapes `F-rN` de `lab-run.sh`, durée, lecture des codes 0, 3, 4, 5 et 6, ce qu'il apporte et
ce qu'il ne prouve pas) est dans `research/reports/FF1_seanceB_procedure.md`, §3 (après le
décodage) et §6 (« si une rafale échoue », premier paragraphe et tableau des symptômes), ainsi
que dans `research/lab/docs/PROCEDURE.md` (« Séance B »). Le texte proposé ici auparavant (ancienne
disposition `r*_tx.jsonl`, `r2_dec/rapport`) est retiré pour ne pas laisser deux versions.
