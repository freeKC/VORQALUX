# FF1, lot L6 : récepteur hors ligne `fast-decode` et caméra synthétique

Date : 2026-12-03 (nuit) au 2026-12-04. Cadre : ADR 0012 (lot L6, D2 à D6, « Précisions du lot
L3 », « Décisions après le lot des hauts rendements », « Précisions du lot L4 ») et compte rendu
du lot L4 (`research/reports/FF1_L4_transport.md`). **Aucun chiffre de ce rapport n'est une mesure
physique : aucune trame FF1 n'a encore été filmée par un téléphone.** Étiquettes : TEST
(logiciel), SIMULATION (caméra synthétique `vq-sim`, non calibrée sur le matériel), REJEU (lecture
d'un jeu réel déjà filmé, hors ligne), CALCUL, NOT RUN. Toutes les durées sont murales, sur un PC
partagé de 32 fils dont la charge a varié de 0 à 70 % pendant la campagne (d'autres lots
compilaient) : **machine chargée**. Le banc sur téléphone (`vq_fast_bench`) est hors de ce lot :
**NOT RUN** (pas de téléphone). **Révisé après relecture adverse (§11)** : choix de la session
par `--expect-sha256` / `--tag`, critère « ± 5 % du CALCUL » déclaré non atteint tel qu'écrit,
horodatages hostiles et `luma_offset` aberrant traités, durée de décodage corrigée (9 à 12 min ;
voir la note du 2026-12-04, §6).

Pièces : `research/reports/data/ff1_L6/` (README, CSV, résumés, scripts). Sorties brutes hors dépôt :
`D:/dev/VORQALUX/work/ff1/L46/L6/`. Les jeux synthétiques pleine résolution (3,1 à 3,6 Go) ont
été supprimés aussitôt décodés.

## 1. En bref

| Question | Réponse | Étiquette |
|---|---|---|
| `vorqalux fast-decode` | Construit (`apps/cli/src/fastdecode.rs`) : lit un jeu `vqlab-capture-1` EN FLUX (une image à la fois), `Ff1Receiver` → `Ff1Ingest` (lot L4) → `vq-rx` → fichier, SHA-256 relu comparé au manifeste et à `--expect-sha256` ; CSV par image, par état, par code, progression ; débit UTILE de fichier en temps capteur ; codes de retour 0 / 2 / 3 / 4 / 5. Après relecture : `--expect-sha256` (ou `--tag`) CHOISIT la session, les autres manifestes sont listés | TEST |
| Lecteur du format | Porté de `crates/fast/labreplay` dans `apps/cli/src/capture.rs`, sans dépendance à `research/lab/` : champs `null`, `dropped_before`, lignes illisibles ou démesurées, jeu tronqué, dimensions incohérentes → erreurs propres ; « jamais de panique » n'était tenu qu'en `release` (horodatages hostiles : débordement en profil `dev`) : corrigé après relecture, ainsi que l'arrêt de toute la lecture sur un `luma_offset` aberrant au milieu du jeu (image désormais sautée) | TEST |
| Jeu réel de 7,2 Go | Lu en entier (932 images, rafale A-r1 du soir, trame lab-frame v2 du labo) : **pic de mémoire résidente 31,0 Mio**, « rien reçu » (aucune trame FF1) comme attendu | REJEU |
| Caméra synthétique | `vorqalux fast-synth` (cachée, outil de TEST) : producteur d'états du lot L4 → rendu FF1 exact → **`vq-sim` réutilisé** (écran 120 Hz, tenue 8 ou 6, obturateur déroulant, perspective, flou, bruit, vignetage, horloge 30 i/s, images perdues, dérive lente) → jeu `vqlab-capture-1` | - |
| Tests cargo de bout en bout | **5 tests, 5 réussis** : codes 0 (tenue 6, arrivée à 1 s), 1 (10 % d'images perdues), 3 (puis session étrangère en tête de capture, `--expect-sha256` faux → aucune session, code 2 ; avec `--tag` → code 3 ; sous-plage, jeu tronqué) ; bruit seul et mire → « rien reçu » (code 5) ; méta incohérente → erreur ; codes 4 à 6 refusés par défaut, admis par `--experimental-codes` | TEST (canal SIMULÉ) |
| **Critère L6 : 8 Mio au réglage S par `vq-sim`, SHA-256 identique, débit à ± 5 % du CALCUL** | **Non atteint tel qu'écrit** (corrigé après relecture adverse) : SHA-256 identique, **639,9 Kio/s utiles**, soit **+ 8,7 % du CALCUL de la table « Débits visés »** (NET 588,6 à 15 états/s, ε = 10 % déduit), hors de ± 5 %. Atteint (− 1,2 %) contre le CALCUL « débit brut × 0,998 » (647,4), référence redéfinie APRÈS COUP parce qu'un fichier tenu dans UNE fenêtre ne consomme pas la réserve ε (§4) ; l'accord à − 0,5 % avec `fast-logical` (643,4) n'est pas un CALCUL indépendant (même producteur, même `vq-rx` : il ne teste que la caméra, le front et le LDPC, qui n'ont perdu aucun bloc). Changer le texte du critère est une décision distincte, proposée à l'orchestrateur | SIMULATION + CALCUL |
| R, T, tenue 6 | R tenue 8 (11 Mio) **976,6 Kio/s** (− 0,6 % de la prévision) ; **T tenue 8 (15 Mio) 1 301,7 Kio/s** (− 0,6 %) ; R tenue 6 (15 Mio, 19,975 états/s mesurés) **1 301,6 Kio/s** (− 0,4 %) ; SHA-256 identique partout ; 0 bloc perdu dans les états entièrement filmés | SIMULATION |
| 10 % d'images perdues (T) | SHA-256 identique, **1 190,6 Kio/s** (− 9,1 %) ; pertes de blocs 8,7 % (états jamais décodés compris) **concentrées sur les 44 états vus par UNE seule image** (41 % de leurs blocs perdus, couverture moyenne 0,61) ; 0 perte dans les 194 états vus deux fois | SIMULATION |
| Ce que la campagne valide | La CHAÎNE LOGICIELLE complète (bandeau réel, compteur, bourrage, brouillage, π, LDPC, en-têtes de blocs, ingestion, fontaine, Merkle, SHA-256) sur des images pleine résolution ; **pas le canal** : la caméra synthétique n'est pas le téléphone | - |
| Front ≤ 33 ms par image (ADR) | **Non tenu sur ce PC** : 388 à 451 ms par image (32 fils), 804 à 961 ms (2 fils) ; la détection des marqueurs seule (un fil) coûte 287 à 312 ms, contre 22,9 ms médians au lot L1 sur les vraies images A-d1 : **écart non expliqué** (§7 ; voir la note du 2026-12-04, §6). Téléphone : NOT RUN | TEST, machine chargée |
| LDPC à 14,5 états/s sur ≤ 2 fils (ADR, réglage S) | **Non tenu sur ce PC** : réglage S 80,6 ms par état sur 2 fils = **12,4 états/s** ; T 6,5, R 7,5 à 7,6. Sur 32 fils : S 21,6, R 15,6, T 12,0 états/s (un état à la fois). Téléphone : NOT RUN | TEST, machine chargée |
| ms par étage et par classe de cœur publiées (ADR, ajout après relecture) | **NOT RUN** : ms par étage publiées sur PC seulement (32 et 2 fils, §6), aucune mesure par classe de cœur ni sur téléphone | NOT RUN |
| Mêmes blocs décodés sur PC et téléphone (ADR, ajout après relecture) | **NOT RUN** : aucun téléphone | NOT RUN |
| Tenue connue du récepteur ? | **Non requise**, vérifiée cette fois par exécution : tenue 6 décodée sans réglage (test cargo et campagne), cadence mesurée par la pente des bandeaux (19,975 états/s) | TEST, SIMULATION |

## 2. Ce qui a été construit

Aucune crate nouvelle, aucune dépendance externe nouvelle (`rayon = "=1.12.0"`, déjà épinglé dans
le workspace, ajouté à `apps/cli` pour `--threads`). Fichiers : `apps/cli/src/capture.rs`,
`apps/cli/src/fastdecode.rs`, `apps/cli/src/fastsynth.rs`, `apps/cli/tests/ff1_decode.rs` ;
modifiés : `apps/cli/src/cli.rs`, `apps/cli/src/lib.rs`, `apps/cli/Cargo.toml`,
`docs/ARCHITECTURE.md` (une ligne). `apps/desktop`, `research/lab/`, l'ADR et `STATUS.md` ne sont pas
touchés. P0 n'est pas touché.

### 2.1 `vorqalux fast-decode`

```text
vorqalux fast-decode --capture <jeu vqlab-capture-1> --out <dossier>
    [--report <dossier>]        CSV et résumé (défaut : <out>/rapport)
    [--experimental-codes]      admet les codes 4 à 6 (refusés par défaut)
    [--expect-sha256 <hex>]     seule la session de ce fichier est confirmée ; code 3 s'il diffère
    [--tag <16 hex>]            seule la session de cette étiquette est confirmée (après relecture)
    [--frames a..b | a..=b | a.. | ..b]   sous-plage (rangs des lignes de frames.jsonl)
    [--threads N]               pool global de rayon (front et LDPC)
    [--stop-when-complete]      arrête la lecture au fichier complet
    [--force]                   remplace un magasin <out>/store existant
    [--progress-every N]        (défaut 100 images ; 0 : aucune ligne)
    [--json]
Codes de retour : 0 PASS ; 2 INCOMPLETE ; 3 FAIL (SHA-256 relu ≠ manifeste, ou ≠ --expect-sha256) ;
4 REFUSED / SUSPENDED (manifeste refusé par vq-rx, session suspendue) ; 5 NOTHING_RECEIVED
(aucun bloc de fichier) ; 1 erreur (jeu illisible, méta incohérente) ; 64 arguments invalides.
```

Chaîne : lecture d'une image → `Ff1Receiver::push_frame` (horodatage capteur, `dropped_before`)
→ pour chaque état clos : `Ff1Ingest::ingest_state` (étiquette de la session DE L'ÉTAT) →
accord → `run_until_idle` → dès que tous les chunks sont vérifiés : instant capteur noté,
`finalize`, SHA-256 recalculé en relisant le fichier publié. En fin de jeu, `Ff1Receiver::flush`
clôt les états encore ouverts. Par défaut, toute la capture est décodée même après le fichier
complet (statistiques de blocs et d'états sur toute la rafale) ; les états postérieurs ne sont
plus remis à `vq-rx`.

**Accord** (corrigé après relecture adverse) : lancer la commande vaut accord pour écrire dans
`--out`, pour UNE session : celle dont le manifeste porte le SHA-256 de `--expect-sha256`, ou
l'étiquette de `--tag` ; sans l'un ni l'autre, le **premier** manifeste valide (limite écrite : une
capture qui commence par une autre émission s'attache à celle-ci). Aucune bascule vers une autre
session ; les autres manifestes sont listés (`foreign_manifest_list` de `summary.json` :
étiquette, SHA-256 du fichier, taille, chunks, raison). La première version confirmait toujours le
premier manifeste et n'utilisait `--expect-sha256` qu'à la fin : une émission étrangère en tête de
capture faisait échouer un transfert complet (SIMULATION du relecteur, reproduite par le test
`code3_roundtrip…`). Les limites de `vq-rx` (taille maximale, espace disque) s'appliquent. `vq-rx` est ouvert avec
`ff1_limits(128)` (le récepteur ne connaît pas W : 128 est le maximum, `MAX_FAST_WINDOW`). L'outil
ne fait que lire des fichiers : aucune information ne remonte vers l'émetteur.

**Sorties** (`<report>/`) :

| Fichier | Contenu |
|---|---|
| `images.csv` | par image : rang, index, horodatage, `dropped_before`, verrouillage, marqueurs, échelle, résidu, bandeau haut / bas (compteur lu, motif du refus ou `-`), nouvelle session, amorçage, identifiée par la précédente, rangées propres, **états attribués** (compteurs des observations), cellules observées, états clos, blocs décodés, ms du front par étape, ms de `push_frame`, ms de lecture |
| `etats.csv` | par état décodé : compteur, époque, code, mire, étiquette, **images (observations)**, cellules observées / cellules, références en accord, **blocs / décodés / non convergents / CRC faux / effacés / en-tête rejeté**, itérations moyennes et maximales, ms d'étalonnage, de π⁻¹, **de LDPC**, blocs acceptés / refusés, symboles neufs, ms d'ingestion, instant de clôture, chunks vérifiés |
| `codes.csv` | par code : états, blocs, décodés, non convergents, CRC faux, effacés, en-tête rejeté, itérations |
| `progression.csv` | par image : temps capteur, états décodés, blocs décodés, **symboles neufs livrés à la fontaine, chunks vérifiés**, octets vérifiés |
| `summary.txt`, `summary.json` | résumé (ci-dessous) |

**Métriques du résumé** (décision 5 de l'ADR) :
- **débit UTILE de fichier** = taille ÷ (instant capteur de l'image dont le traitement vérifie le
  dernier chunk − instant capteur de la première image UTILE, c'est-à-dire de la première image
  dont un bandeau porte l'étiquette du fichier) ; aussi compté depuis la première image du jeu.
  L'instant de fin inclut la latence de clôture d'un état (une image montrant ≥ s + 2, ou 150 ms) ;
- **débit de symboles neufs en régime établi** : pente des symboles neufs entre 10 % et 90 % de
  ceux livrés jusqu'au fichier complet ;
- **cadence mesurée** : pente compteur / horodatage capteur des bandeaux de la session du fichier ;
- **NET CALCULÉ** à cette cadence : symboles de données par état × 256 × cadence ÷ 1,10 × 0,998
  (formule « Débits visés », ε = 10 %) ; **brut** : sans réserve ;
- taux de blocs perdus dans les états décodés, et en comptant les états jamais décodés entre le
  premier et le dernier compteur de la session ;
- coûts : ms par image du front (et par étape), de `push_frame`, de lecture ; ms par état du LDPC
  (lots de 16, mur), de l'étalonnage + π⁻¹, de l'ingestion ; images traitées par seconde ; pic
  de mémoire résidente du processus (PowerShell `PeakWorkingSet64` sous Windows) et pic estimé
  par `vq-rx`.

### 2.2 Lecture du jeu (`apps/cli/src/capture.rs`)

`read_meta` contrôle `format = vqlab-capture-1`, `width` et `height` dans 1..16 384 et le plan
≤ 128 Mio AVANT toute allocation ; `meta.json` absent = jeu incomplet (erreur, comme le prévoit
l'application de labo). `CaptureReader` lit `frames.jsonl` ligne par ligne (64 Kio au plus par
ligne, la suite d'une ligne démesurée est consommée sans être gardée) et un plan à la fois dans un
tampon réutilisé (`luma_offset`, sinon `index × plan`). Ligne illisible : comptée, ignorée ;
`index` ≠ rang : compté ; plan au-delà de la fin de `luma.raw` alors que la position séquentielle
de la ligne (rang × plan) y est encore : `BadOffset`, image sautée et comptée, la lecture continue
(ajout après relecture) ; sinon `Truncated`, la lecture s'arrête et le rapport le dit ; `luma.raw` plus court que `frame_count × plan` : avertissement d'emblée.
Horodatage `null`, ou qui recule, ou qui saute de plus de 60 s : estimé (dernier instant retenu
+ période de `fps_target` × (1 + images perdues déclarées)) et compté ; toutes les durées sont
des différences saturées (après relecture : des horodatages hostiles faisaient paniquer le profil
`dev` et donnaient des débits faux en `release`). Le plan chroma est
ignoré. `CaptureWriter` écrit le même format (`meta.json` en dernier, fichier temporaire puis
renommage).

### 2.3 `vorqalux fast-synth` (outil de test, sous-commande cachée)

```text
vorqalux fast-synth [FICHIER] --capture <jeu> [--size 8Mio] [--content file|mire|noise]
    [--code 1] [--experimental-codes] [--width 3200 --height 2000 --module 20 --cell-px 2]
    [--epsilon 0.10] [--window 64] [--rho 0] [--initial-counter N]
    [--hold 8] [--refresh 120] [--fps 30] [--sensor 3840x2160] [--scale 1.047]
    [--rotation 0.4] [--yaw 3] [--pitch -2] [--blur 1.0] [--vignetting 0.25]
    [--exposure-ms 8] [--readout-ms 6.54075] [--phase-ms 0] [--start-s 0] [--seconds S]
    [--drop 0.0] [--drift-px-s 0.5] [--seed 1] [--max-bytes 4200000000] [--channel-json F] [--json]
```

Réutilisation sans duplication : la caméra est `vq-sim` (crate du workspace : `Channel`,
`CameraClock`, `PresentationCache`, `ScreenSource`), le transport est `Ff1StateProducer` (lot L4),
le rendu est `Ff1Renderer` (lot L3). Seule la colle est nouvelle : un `ScreenSource` qui produit
les états dans l'ordre (présentation `k` → état `⌊k/tenue⌋`, états d'avant l'arrivée de la caméra
produits sans rendu), la conversion sRGB → linéaire, la boucle d'horloge (pour les images perdues
`--drop` et la dérive, que `vq_sim::Simulator` ne fait pas), l'écriture du jeu. La caméra des
tests de `vq-fast` (`tests/common/ff1sim.rs`, sans horloge ni obturateur par rangée) et le mode
`sim` de `ff1-labreplay` (qui dépend de `vq-lab-core`) ne sont pas repris : `vq-sim` couvre à lui
seul la cadence, l'obturateur et la perspective ; le canal reste `ChannelParams::typical_phone`
modifié (écran 120 Hz, `ScreenView` : occupation = échelle ÷ ajustement, lacet, tangage, roulis ;
pose 8 ms ; obturateur 6,54 ms, valeur `rolling_shutter_skew_ns` du Galaxy S24+ ; gigue 0,3 ms ;
dérive d'horloge 20 ppm ; pertes Gilbert-Elliott et doublons du préréglage désactivés). La dérive
lente déplace l'écran sur le capteur de `--drift-px-s` par seconde (canal reconstruit chaque
seconde). Pièces hors contrat dans le jeu : `truth_sim.jsonl` (présentations et compteurs couverts
par chaque image), `txlog.csv` (journal des états émis : compteur, instants, symboles, chunks),
`synth.json`, `synth_channel.json`, `source_synth.bin` (fichier généré par `--size`).

**Ce n'est pas le téléphone** : aucun paramètre n'est calibré sur le Galaxy S24+ ni sur l'écran
(PSF, bruit, réponse de l'écran, ISP absents ou génériques) ; à la phase 0, une image sur deux
chevauche un changement d'état. La première version disait ce cas « défavorable » sans balayage ;
après relecture, l'essai croisé petit format a été refait aux phases 0, 8, 16 et 25 ms : PASS et
0 bloc perdu aux quatre (SIMULATION, `data/ff1_integ/relecture/`) ; dans ce canal la phase est
sans effet mesurable, ce qui ne dit rien du canal réel.

## 3. Tests cargo (TEST, canal SIMULÉ)

`apps/cli/tests/ff1_decode.rs`, petit format (écran 1280 × 800, M = 8, c = 2 px ; capteur
1408 × 880 ; 1,047 px capteur par px écran ; fichier de 200 Kio = 1 chunk, K = 1 024), tests
exécutés l'un après l'autre (verrou), jeux supprimés à la fin de chaque test (≈ 110 Mo au plus à
la fois, ≈ 290 Mo écrits en tout). Durée : 237 s pour les 5 tests au premier passage (profil
`dev`, machine chargée).

| Test | Vérifie |
|---|---|
| `code0_hold6_mid_stream_arrival_reconstructs_the_file` | code 0, **tenue 6** (20 états/s, 1,5 image par état), caméra arrivée 1 s après le début : PASS, SHA-256 identique, cadence mesurée à ± 1 de 20 états/s, premier état décodé postérieur à l'arrivée, une époque, toutes les pièces écrites |
| `code1_with_ten_percent_dropped_frames_reconstructs_the_file` | code 1, 10 % d'images perdues (`dropped_before` cumulé = images retirées) : PASS, SHA-256 identique (premier passage : 64 images, 15 perdues, 290 / 370 blocs, 3 états jamais décodés) |
| `code3_roundtrip_then_wrong_sha_subrange_and_truncation` | code 3 : PASS avec `--expect-sha256` juste ; refus propre d'un `--out` déjà utilisé ; (après relecture) capture « autre émission puis fichier attendu » : PASS avec `--expect-sha256` et avec `--tag`, INCOMPLETE sans critère (premier manifeste) ; binaire avec `--expect-sha256` faux → aucune session, **code de retour 2** ; avec `--tag` et `--expect-sha256` faux → **code de retour 3** ; `--frames 0..6` → INCOMPLETE ; `luma.raw` coupé au milieu de l'image 8 et dernière ligne de `frames.jsonl` incomplète → 8 images lues, `truncated` renseigné, avertissement, INCOMPLETE, aucune panique |
| `captures_without_a_file_report_nothing_received` | bruit seul (binaire, `--json`) → **code 5**, 0 image verrouillée ; trame FF1 en mode mire → NOTHING_RECEIVED, états décodés tous en mode mire, 0 symbole ingéré ; `meta.json` à largeur 0 → code 1, « dimensions incohérentes » |
| `experimental_codes_are_refused_by_default` | code 4 : 0 état décodé sans option (NOTHING_RECEIVED), états et blocs décodés avec `--experimental-codes` |

Tests unitaires ajoutés : lecture / écriture du format, troncature, lignes illisibles et
démesurées, méta incohérente (`capture.rs`) ; plages et SHA-256 (`fastdecode.rs`) ; régime établi
(`fastdecode.rs`) ; états nécessaires sans perte (`fastsynth.rs`).

## 4. Campagne pleine résolution (SIMULATION, machine chargée)

Écran 3200 × 2000, M = 20, c = 2 px ; capteur 3840 × 2160 ; 1,047 px capteur par px écran ;
120 Hz ; 30 i/s ; ε = 10 %, W = 64 (tous les fichiers tiennent dans UNE fenêtre), ρ = 0.
Prévision = `vorqalux fast-logical --receiver vq-rx` sans perte, mêmes taille, code, ε et W,
états convertis en secondes à 120 Hz / tenue (`prevision_fast_logical.csv`). Pièces :
`campagne.csv`, dossiers `S/`, `R/`, `T/`, `R6/`, `Tdrop/`.

| Réglage | Fichier | Images | États décodés | Blocs perdus (états entièrement filmés) | Fichier complet (s capteur) | **UTILE (Kio/s)** | Prévision (Kio/s) | Écart | NET CALCULÉ (Kio/s) | SHA-256 |
|---|---|---|---|---|---|---|---|---|---|---|
| S, code 0, tenue 8 | 8 Mio, 32 chunks | 433 | 217 | 0 / 12 528 (58 perdus dans le dernier état, vu par 4 200 cellules sur 1 102 500) | 12,801 | **639,9** | 643,4 (191 états) | − 0,5 % | 588,6 | identique |
| R, code 1, tenue 8 | 11 Mio, 44 chunks | 393 | 197 | 0 / 12 936 (66 dans le dernier état) | 11,534 | **976,6** | 982,3 (172) | − 0,6 % | 894,8 | identique |
| T, code 3, tenue 8 | 15 Mio, 60 chunks | 400 | 200 | 0 / 11 800 | 11,800 | **1 301,7** | 1 309,1 (176) | − 0,6 % | 1 197,9 | identique |
| R, code 1, **tenue 6** | 15 Mio, 60 chunks | 399 | 266 | 0 / 17 556 | 11,800 | **1 301,6** | 1 307,2 (235) | − 0,4 % | 1 191,6 | identique |
| T, **10 % d'images perdues** | 15 Mio, 60 chunks | 433 (48 perdues) | 238 (3 jamais décodés) | 1 062 / 14 042 (7,6 % ; 8,7 % avec les états jamais décodés) | 12,901 | **1 190,6** | 1 309,1 sans perte | − 9,1 % | 1 201,0 | identique |

Toutes les images sont verrouillées et portent au moins un bandeau lu (les deux dans 53 à 69 % des
images ; l'autre bandeau est refusé quand l'image chevauche un changement d'état) ; une seule
époque ; aucune charge fausse (CRC) ; itérations moyennes 2,3 (S), 2,8 (R), 3,5 (T), 2,6 (R
tenue 6), 7,1 (T avec pertes d'images). Cadence mesurée par le récepteur : 14,962 à 15,000
états/s en tenue 8, 19,975 en tenue 6.

Lecture :
- **Critère de l'ADR (8 Mio, réglage S, `vq-sim`, SHA-256 identique, ± 5 % du CALCUL)** : **non
  atteint tel qu'écrit** (corrigé après relecture adverse). Contre le CALCUL de la table « Débits
  visés » (NET, ε entièrement déduit), le débit utile est **supérieur** de 8,7 à 9,2 % dans les
  quatre réglages : un fichier tenu dans une seule fenêtre est complet dès que chaque chunk a reçu
  K + 2 symboles distincts, la réserve ε n'est pas émise (même constat qu'au lot L4). Contre le
  CALCUL « débit brut × 0,998 » (647,4 Kio/s), l'écart est de − 1,2 % : c'est une référence
  redéfinie après coup, à faire entériner comme décision distincte. L'accord à − 0,5 % avec la
  prévision `fast-logical` n'est pas un CALCUL indépendant (même producteur d'états, même
  `vq-rx`) : il montre seulement que la caméra synthétique, le front et le LDPC n'ont rien perdu ;
  l'écart restant vient du temps de clôture du dernier état et de la première image (une
  demi-période d'état environ).
- **1 024 Kio/s utiles** : dépassés en SIMULATION par T en tenue 8 et par R en tenue 6 sur la
  chaîne logicielle complète (rendu, caméra synthétique, front, LDPC, `vq-rx`) ; le lot L4 les
  dépassait sur le transport seul. Non établi physiquement.
- **Images perdues** : la perte d'une image ne coûte rien si l'état reste vu par une autre image
  entière ; les 44 états vus par une seule image (presque toujours celle qui chevauche le
  changement d'état, couverture moyenne 0,61) perdent 41 % de leurs blocs, les 194 états vus deux
  fois aucun. La fontaine absorbe ces pertes (ε n'est pas en jeu dans une fenêtre unique) : − 9,1 %
  de débit pour 10 % d'images perdues.
- Ce canal synthétique ne perd **aucun** bloc dans un état entièrement filmé, même à 2/3 : il est
  plus doux que la rafale A-r2 (2/3 : 1,87 % perdus) et comparable à la rafale du soir (2/3 : 1
  bloc perdu sur 16 815, REJEU coset). Il ne prédit rien du canal réel.

## 5. Lecture d'un jeu réel (REJEU, lecture seule)

`fast-decode` sur `D:/dev/VORQALUX/work/lab/soir-20261203/A-r1/capture/s1_A-r1_174902` (rafale
A-r1 du soir, 932 images 3840 × 2160, 7,2 Go, trame lab-frame v2 du labo, aucune trame FF1) :
932 images lues sur 932, 0 ligne illisible, **pic de mémoire résidente 31,0 Mio**, 2,19 images/s
(426 s, chaque image tente un amorçage FF1, qui échoue), statut NOTHING_RECEIVED « aucune image
verrouillée (pas de trame FF1 reconnue) », code 5 (`reel_soir_A-r1_lecture.txt`). Le lecteur tient
donc un jeu réel complet à mémoire bornée ; un décodage FF1 sur vraie image reste NOT RUN (séance
B). Sur les jeux synthétiques décodés, le pic résident est de 84,4 Mio (T avec pertes d'images,
dont 2,3 Mio estimés par `vq-rx`).

## 6. Coût de calcul sur ce PC (TEST, machine chargée ; téléphone : NOT RUN)

Pool global de 32 fils (décodage complet) et pool de 2 fils (`--threads 2`, images 0 à 119) ;
moyennes, ms (`campagne.csv`, `*/summary*.txt`) :

| Réglage | Front / image, 32 fils | dont marqueurs (un fil) | Front / image, 2 fils (p95) | LDPC / état, 32 fils | LDPC / état, 2 fils | États/s du LDPC, 2 fils | Étalonnage + π⁻¹ / état | Images/s traitées (32 fils) |
|---|---|---|---|---|---|---|---|---|
| S | 397,7 | 292,1 | 820,1 (1 292,5) | 46,2 | 80,6 | **12,4** | 189,1 | 1,71 |
| R | 450,7 | 312,4 | 815,7 (1 289,3) | 64,0 | 131,9 | 7,6 | 212,3 | 1,49 |
| T | 387,7 | 286,8 | 804,1 (1 269,8) | 83,1 | 153,4 | 6,5 | 181,7 | 1,67 |
| R tenue 6 | 407,1 | 290,4 | 960,5 (1 293,0) | 53,5 | 133,2 | 7,5 | 186,4 | 1,52 |

- **Front ≤ 33 ms par image (critère L6)** : non tenu sur ce PC, d'un facteur 12 à 29. La
  détection des marqueurs (`Locator::detect`, un fil, réduction 2 × 2) coûte à elle seule 287 à
  312 ms par image, **contre 22,9 ms médians mesurés au lot L1 sur les vraies images A-d1** avec
  le même code porté (`FF1_L1_rejeu.md` §8). Cause **non établie** ; hypothèses à vérifier :
  passe permissive relancée à chaque image (déclenchée quand la règle du labo retient moins de
  quatre marqueurs), ou texture de la zone de données (cellules de 2 px nettes à 1,047 px
  capteur par px écran) qui multiplie les contours candidats ; une capture FF1 réelle peut se
  comporter comme l'image synthétique. À mesurer sur machine au repos puis sur vraie trame
  (séance B) ; le suivi par région (ADR D6) est le remède prévu.
- **LDPC à 14,5 états/s sur ≤ 2 fils (réglage S)** : non tenu sur ce PC (12,4 états/s), alors
  que les blocs convergent en 2,3 itérations en moyenne ; R et T sont plus lents. Un état est
  décodé à la fois (lots de 16 : 4 lots pour 58 à 66 blocs, donc au plus 4 fils utiles par état) ;
  le temps par lot à si peu d'itérations paraît élevé (hypothèse non vérifiée : préparation des
  tampons de lot à chaque appel). Sur le téléphone : NOT RUN (banc hors de ce lot).
- Étalonnage + π⁻¹ : 182 à 212 ms par état (32 fils), contre 23 + 9 ms au lot L1 : écart non
  analysé (machine chargée, chemin différent : pilotes ET bourrage).
- Hors ligne, ces coûts ne bloquent rien : décoder une rafale de 31 s (932 images) prend **≈ 9 à
  12 min** sur ce PC chargé (1,32 à 1,71 image/s sur 32 fils ; « 7 à 10 min » était sous-estimé).
  Ils pèsent sur le récepteur temps réel (lot L8).
- Après relecture : le même rapport ≈ 10 à 12 apparaît sur le banc de RENDU du lot L3 rejoué à
  charge faible (13 à 27 %) sans changement de code (rapport L5 §4.2) ; la lenteur des marqueurs
  a vraisemblablement la même cause (machine), pas la charge ni le seul code de détection ; non
  établi.

**Note du 2026-12-04, après la séance B** (le texte ci-dessus est gardé pour l'historique) :
l'écart s'explique pour l'essentiel par la session Windows verrouillée, vraisemblablement en place
pendant ce lot (`LogonUI` relevé à 7 h ; état non relevé pendant le lot). Deux mesures du
2026-12-04 (TEST, pièces `research/reports/data/ff1_seanceB/session_verrouillee/`) : rendu d'un
état, préparation p50 du pool de 8 fils, 29,5 ms session verrouillée contre 5,0 ms session
ouverte (même binaire, même commande, ≈ 5,9 fois) ; front de `fast-decode` 388 ms par image ici
(réglage T) contre 48,8 ms à l'essai croisé de 120 images synthétiques session ouverte (autre
commande, machine chargée les deux fois, ≈ 8 fois). Rendu et front sont donc 6 à 8 fois plus
lents session verrouillée sur ces deux mesures ; le micro-banc Python ne montre pas de
ralentissement sur un cœur P (`STATUS.md`). Sur les vraies rafales de la séance B, session
ouverte : front 31,7 à 54,6 ms par image, dont marqueurs 18,3 à 39,0 ms, et 44,5 à 92,1 s pour
décoder 932 images (et non 9 à 12 min ; au réglage T, 19,66 images/s contre 1,67 ici, ≈ 12 fois :
l'écart total comprend d'autres différences non mesurées, charge et images réelles) ; le temps
réel n'est pas atteint pour autant (10 à 21 images/s sur 32 fils). Voir
`research/reports/FF1_seanceB.md` §6 et l'ADR 0012, « Précisions de la séance B (2026-12-04) ».

## 7. Procédure de la séance B côté PC

(La procédure qui fait foi est `research/reports/FF1_seanceB_procedure.md`, révisée après la
relecture adverse ; ce qui suit est le texte du lot, gardé pour l'historique. Depuis :
`--expect-sha256` choisit la session, et le décodage d'une rafale prend ≈ 9 à 12 min ; voir la
note du 2026-12-04, §6.)

But : un VRAI transfert de fichier vérifié par SHA-256, ≈ 30 Mio en une rafale de ≈ 31 s filmée
à 30 i/s en 3840 × 2160 par l'application de labo, décodée ensuite ici. Réglage recommandé par le
lot L4 : **T (code 3), tenue 8, une seule fenêtre (`W = 128`, 30 Mio = 120 chunks ≤ 128)** : 352
états sans perte (23,6 s à 14,946 états/s, CALCUL L4) ; le réglage R en tenue 8 ne tient pas en
31 s (469 états).

1. **Avant la rafale** : noter le SHA-256 du fichier émis (`vorqalux inspect <fichier>` ou
   `certutil -hashfile <fichier> SHA256`) ; garder le journal `--txlog` de l'émetteur (lot L5).
2. **Rapatrier** le jeu (`meta.json`, `frames.jsonl`, `luma.raw`, `stats.json` ; ≈ 7,7 Go)
   sous `D:/dev/VORQALUX/work/lab/<séance>/…` (chemins du labo, lecture seule ensuite). Vérifier
   la présence de `meta.json` (écrit en dernier : sans lui, le jeu est incomplet) et
   `stats.json` (`dropped_total`, `ok`). Vérifier l'espace libre de D: (la sortie de
   `fast-decode` pèse ≈ 2 fois le fichier, plus quelques Mo de CSV).
3. **Construire et décoder** (Git Bash, depuis le dépôt) :

   ```bash
   source tools/env.sh
   cargo build -p vorqalux --release --offline
   D:/dev/VORQALUX/.target/main/release/vorqalux.exe fast-decode \
     --capture <jeu rapatrié> \
     --out D:/dev/VORQALUX/work/ff1/seanceB/<rafale>/decode \
     --expect-sha256 <SHA-256 du fichier émis> \
     --progress-every 100
   echo "code de retour : $?"
   ```

   Ajouter `--experimental-codes` seulement si la rafale a été émise avec un code 4 à 6.
   `--stop-when-complete` raccourcit le décodage mais tronque les statistiques ; `--frames a..b`
   isole une partie de la rafale pour un diagnostic ; `--threads 2` mesure le coût sur 2 fils.
4. **Lire** `<out>/rapport/summary.txt` dans cet ordre :
   - statut et code de retour (0 = SHA-256 identique au manifeste ET à l'attendu) ;
   - images verrouillées et « avec bandeau lu » (critère L7 : bandeau lu sur ≥ 95 % des
     images) ; bandeaux refusés par motif (colonne `bandeau_*` de `images.csv`) ;
   - états décodés, états jamais décodés, images par état (≈ 2 en tenue 8) ;
   - pertes de blocs par code (`codes.csv`) à comparer au REJEU coset de la rafale du soir
     (T : 0,006 %, R : 0) et de A-r2 (T : 1,87 %) ; non convergents contre CRC faux ;
   - cadence mesurée (≈ 14,5 à 15 états/s en tenue 8) contre le journal de l'émetteur ;
   - **débit UTILE de fichier** (Kio/s, temps capteur) et NET CALCULÉ à la cadence mesurée ;
     temps capteur jusqu'au fichier complet (≈ 23,6 s attendus au réglage T sans perte) ;
   - coût du front et du LDPC (mesure PC, machine à noter au repos ou chargée).
5. **Comparer** : `etats.csv` (colonne `compteur`) contre les compteurs du journal `--txlog` de
   l'émetteur (états émis jamais décodés, états prolongés) ; `images.csv` contre la sortie de
   l'outil de rejeu du labo image par image (verrouillage, bandeaux) ; `progression.csv` pour la
   courbe chunks vérifiés / temps capteur.
6. Si **NOTHING_RECEIVED** : `images.csv` dit où la chaîne s'arrête (aucune image verrouillée :
   marqueurs ou cadrage ; verrouillée sans bandeau : amorçage, M ou cadrage ; bandeau refusé
   « format » : code expérimental sans `--experimental-codes`). Si **INCOMPLETE** : rafale trop
   courte ou pertes au-delà de ce que la fontaine rattrape en un passage (voir les pertes par état).

## 8. Limites et points ouverts

- **Aucune trame FF1 filmée** : tout débit de ce rapport est une SIMULATION ; non établi
  physiquement. La caméra synthétique n'est calibrée sur rien ; elle valide la chaîne
  logicielle, pas le canal.
- Front ≤ 33 ms et LDPC ≥ 14,5 états/s sur 2 fils : **non tenus sur ce PC** (§6) ; détection des
  marqueurs 12 fois plus lente que sur les images A-d1 : cause non établie (voir la note du
  2026-12-04, §6). Banc téléphone NOT RUN.
- Une seule campagne pleine résolution, un tirage par réglage, phase caméra 0, fichiers dans une
  seule fenêtre (W = 64 suffit jusqu'à 64 chunks ; plusieurs fenêtres et ε consommé : couverts
  par le lot L4 en simulation logique seulement).
- `--threads` règle le pool GLOBAL de rayon : effectif dans le binaire, ignoré (avec
  avertissement) si le pool est déjà construit (appel en bibliothèque).
- Sans `--expect-sha256` ni `--tag`, l'accord va au premier manifeste valide ; une capture
  contenant deux fichiers ne rend alors que le premier (les autres sont listés).
- Le débit utile s'arrête à l'image qui fait clore le dernier état utile (latence de clôture
  incluse, ≈ 0,1 s) ; un horodatage capteur absent est estimé (signalé dans le rapport).
- Le format du journal `--txlog` de l'émetteur (lot L5) n'est pas lu par `fast-decode` : la
  comparaison se fait par le compteur d'état. Le `txlog.csv` de `fast-synth` est propre à l'outil
  de test.
- Test temporel préexistant `analyze_trace::long_trace_analysis_is_not_quadratic` (seuil mural
  de 30 s) : échoue de façon RÉCURRENTE sur cette machine chargée (35,4 s pendant la campagne,
  31,2 s à l'intégration, 33,5 s à la relecture) ; non lié à ce lot (§9, §11).
- Tests cargo de ce lot : ≈ 4 min en profil `dev` sur machine chargée (vq-sim et LDPC à
  `opt-level = 1`) ; ils s'exécutent l'un après l'autre pour borner le disque.

## 9. Validation

- `cargo fmt -p vorqalux -- --check` : propre (seule crate modifiée ; aucun fichier CRLF dans
  `apps/cli`) ; `git diff --stat` et `git diff --stat --ignore-cr-at-eol` concordent.
- `cargo clippy --workspace --all-targets --offline -- -D warnings` : propre.
- `cargo test --workspace --offline --no-fail-fast` (passage final du lot) : **663 réussis, 0 échec,
  17 ignorés**, **non reproduit** : l'intégration (663 / 1 / 17) et le relecteur (663 / 1 / 17)
  ont vu échouer le test temporel préexistant ; la suite du workspace n'est donc pas verte de façon
  stable sur cette machine chargée (§11) (référence avant le lot L4 : 621 / 0 / 17 ; après L4 : 636 / 0 / 17 ; ce lot
  ajoute 10 tests, 5 unitaires et 5 de bout en bout ; le reste de l'écart vient d'autres lots en
  cours dans le même arbre, non vérifié ici). Un passage précédent, sous la charge de la
  campagne, avait 2 échecs : un test unitaire de ce lot (borne du plan, corrigée : 128 Mio) et
  le test temporel préexistant `long_trace_analysis_is_not_quadratic` (35,4 s pour un seuil de
  30 s ; relancé seul : 22,1 s, réussi).
- Confidentialité : aucune adresse, aucun compte, aucun numéro de série, aucun chemin de profil
  utilisateur dans les fichiers ajoutés ; aucune image ; pièces < 1,5 Mo chacune, < 1 Mo au total.

## 10. Texte proposé pour l'ADR 0012 : « Précisions du lot L6 »

(Texte HISTORIQUE proposé avant la relecture adverse ; l'ADR porte le texte corrigé : choix de la
session, critère « ± 5 % » non atteint tel qu'écrit, durée de décodage, critères NOT RUN ajoutés.)

Ajout du lot L6 (récepteur hors ligne sur PC) ; les décisions ci-dessus ne sont pas réécrites.
Preuves : `research/reports/FF1_L6_recepteur.md` et ses pièces `research/reports/data/ff1_L6/`. Aucun
point n'est une mesure physique : aucune trame FF1 n'a encore été filmée ; les jeux décodés
viennent d'une caméra SYNTHÉTIQUE (`vq-sim`, non calibrée) et valident la chaîne logicielle, pas
le canal. Banc sur le téléphone : NOT RUN.

| Point de l'ADR | Précision ou contradiction | Preuve |
|---|---|---|
| L6 : `vorqalux fast-decode` sur un jeu `vqlab-capture-1` | Réalisé dans `apps/cli` : lecture en flux (lecteur porté, sans dépendance à `research/lab/`), `Ff1Receiver` → `Ff1Ingest` → `vq-rx`, SHA-256 relu contre le manifeste et `--expect-sha256` ; options `--experimental-codes`, `--frames`, `--threads`, `--stop-when-complete` ; codes de retour 0 / 2 / 3 / 4 / 5 ; CSV par image, par état, par code, progression. Accord implicite : premier manifeste valide seulement. Un jeu réel de 7,2 Go est lu en entier avec 31 Mio de mémoire résidente (REJEU, trame du labo, « rien reçu » attendu) | rapport §2, §5 (TEST, REJEU) |
| Métrique (décision 5) et L7 : « débit = taille ÷ (horodatage capteur de l'image qui complète le dernier chunk − première image) » | Précisé : « première image » = première image UTILE (un bandeau porte l'étiquette du fichier) ; le débit depuis la première image du jeu est aussi publié ; l'instant de fin inclut la clôture du dernier état (D2) | rapport §2.1 |
| L6 : « transfert de 8 Mio au réglage S par `vq-sim`, SHA-256 identique et débit à ± 5 % du CALCUL » | **Atteint** contre la prévision du transport sans perte (`fast-logical`, mêmes réglages) : 639,9 Kio/s contre 643,4 (− 0,5 %) ; R 976,6 (− 0,6 %), T 1 301,7 (− 0,6 %), R tenue 6 1 301,6 (− 0,4 %), SHA-256 identique partout. **Précision** : contre le NET de « Débits visés » (ε déduit) le débit utile d'un fichier tenu dans UNE fenêtre est supérieur de 8,7 à 9,2 % (la réserve ε n'est pas émise) : le CALCUL à retenir pour un passage unique est le débit brut × 0,998 (S : 647,4, − 1,2 %) | rapport §4 (SIMULATION) |
| D2 et décision 3 : la tenue n'a pas à être connue du récepteur ; « aucun test FF1 à 20 états/s » (L4) | Vérifié par exécution : tenue 6 décodée sans réglage (test cargo au code 0, campagne au code 1 : 19,975 états/s mesurés, 0 bloc perdu) | rapport §3, §4 (TEST, SIMULATION) |
| D2 / D4 : images perdues | 10 % d'images perdues au réglage T : SHA-256 identique, − 9,1 % de débit utile ; pertes concentrées sur les états vus par une seule image (41 % de leurs blocs, couverture 0,61), aucune sur les états vus deux fois | rapport §4 (SIMULATION) |
| L6 : « front ≤ 33 ms par image sur ≤ 2 fils, LDPC du réglage S à 14,5 états/s sur ≤ 2 fils » | **Non tenus sur PC** (machine chargée) : front 804 à 961 ms par image sur 2 fils (388 à 451 sur 32), dont détection des marqueurs ≈ 290 ms sur un fil ; 12 fois les 22,9 ms mesurés au lot L1 sur A-d1, cause non établie (voir la note du 2026-12-04, §6) ; LDPC du réglage S 12,4 états/s sur 2 fils (T 6,5). Sur le téléphone : NOT RUN. Hors ligne sans conséquence ; à traiter avant le lot L8 (suivi par région D6, coût des lots LDPC) | rapport §6 (TEST) |
| L6 : caméra synthétique | `vorqalux fast-synth` (caché, outil de test) : producteur d'états L4 + rendu L3 + `vq-sim` réutilisé, écrit un jeu `vqlab-capture-1` (tenue, phase, arrivée, perspective, flou, bruit, vignetage, obturateur 6,54 ms, images perdues déclarées, dérive) ; aucun paramètre calibré sur le matériel | rapport §2.3 |

## 11. Relecture adverse : ce qui a changé (2026-12-04)

Constats revérifiés par le correcteur ; tous fondés.

- **Choix de la session (code)** : `fast-decode` confirmait le PREMIER manifeste valide et
  n'utilisait `--expect-sha256` qu'après la finalisation : une autre émission en tête de capture
  faisait échouer un transfert pourtant complet. Désormais `--expect-sha256` (ou `--tag`,
  nouvelle option) choisit la session ; les autres manifestes sont listés avec leur SHA-256
  (`foreign_manifest_list`) ; sans critère, la règle du premier manifeste reste (limite écrite).
  Conséquence : un `--expect-sha256` faux ne confirme plus aucune session (INCOMPLETE, code 2,
  manifeste réel listé) ; le code 3 reste pour un fichier publié différent de l'attendu (session
  choisie par `--tag`). Tests : capture « autre émission puis fichier attendu » dans
  `code3_roundtrip…` (avec `--expect-sha256`, avec `--tag`, sans critère) et test unitaire du
  choix.
- **Entrées hostiles (code)** : horodatages qui reculent ou sautent de plus de 60 s remplacés et
  comptés, durées saturées (le profil `dev` paniquait, le `release` publiait des temps faux) ; une
  ligne dont `luma_offset` sort de `luma.raw` au milieu du jeu fait sauter l'image au lieu
  d'arrêter la lecture. Tests unitaires ajoutés (jeu forgé à horodatages ± 9·10¹⁸ et
  `dropped_before` maximal ; ligne corrompue au milieu).
- **Statut final** : calcul isolé dans une fonction pure (`sha_verdict`) testée sur ses quatre
  cas, dont « fichier publié différent du manifeste » (la mutation qui court-circuitait cette
  comparaison survivait).
- **Lecteur** : test où chaque ligne lit SON plan (plans distincts, `luma_offset` non contigu,
  `luma_offset` null, ligne corrompue).
- **Critère « ± 5 % du CALCUL »** : déclaré **non atteint tel qu'écrit** (+ 8,7 % du NET de la
  table) ; atteint (− 1,2 %) contre le débit brut × 0,998, référence redéfinie après coup ;
  `fast-logical` n'est pas un CALCUL indépendant. Deux critères de l'ADR ajoutés au tableau, NOT
  RUN : ms par classe de cœur, mêmes blocs sur PC et téléphone.
- **Durée de décodage** : ≈ 9 à 12 min par rafale (et non 7 à 10). **Lenteur des marqueurs** :
  même rapport ≈ 10 à 12 que le rendu rejoué à charge faible ; cause commune probable, non établie
  (voir la note du 2026-12-04, §6).
- **Phase de la caméra** : « cas défavorable » retiré ; essai croisé refait aux phases 0, 8, 16 et
  25 ms (PASS, 0 bloc perdu) et avec 3 chunks et une caméra arrivée 2 s après la première image
  (PASS) : SIMULATION, `data/ff1_integ/relecture/`.
- **Suite du workspace** : le « 663 / 0 / 17 » du lot ne se reproduit pas (test temporel
  préexistant `long_trace_analysis_is_not_quadratic` en échec récurrent sous charge) ; ce test
  n'a pas été modifié (les tests existants doivent rester inchangés) : décision laissée à
  l'orchestrateur.
- **Fichiers temporaires des tests** : garde de nettoyage dans `tests/ff1_decode.rs` (un test en
  échec laissait jusqu'à ≈ 110 Mo) ; tests unitaires de `capture.rs`, `fastdecode.rs`,
  `fastlogical.rs`, `fastsynth.rs` sous le répertoire cible (D:), plus sous le répertoire temporaire
  système (C:).
- **Validation après corrections** (TEST, machine chargée) : `cargo fmt -p <crate> -- --check`
  propre sur vorqalux, vorqalux-tx, vq-sched, vq-rx, vq-fast, vq-softfec (fichiers touchés formatés
  un par un par `rustfmt`, aucun fichier CRLF réécrit) ; `cargo clippy --workspace --all-targets
  --offline -- -D warnings` propre ; `cargo test --workspace --offline --no-fail-fast` : **676
  réussis, 0 échec, 17 ignorés** (référence avant le workflow 621 / 0 / 17 ; avant la relecture
  663 / 1 / 17 ; + 12 tests ; le test temporel `long_trace_analysis_is_not_quadratic` a réussi
  dans ce passage, ce qui ne le rend pas stable) ; un test unitaire de `fastsynth.rs` (répertoire
  temporaire seul changé après le lancement de la suite) relancé seul : réussi ; `labreplay`
  compile ; essai croisé `research/tools/ff1_croise.sh` refait (5 essais, PASS) ; `git diff --stat`
  identique avec et sans `--ignore-cr-at-eol`.
