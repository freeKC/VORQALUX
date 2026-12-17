# VORQALUX Optical Lab : émetteur `lab-tx`

`lab-tx` (`research/lab/apps/lab-tx`) affiche une campagne `vqlab-campaign-1` en plein écran sur l'écran
choisi : résolution physique exacte, pixel pour pixel, à la cadence imposée par la campagne
(tenue de chaque état en rafraîchissements). Chaque présentation est journalisée avec un
horodatage QPC et les statistiques de présentation DXGI.

Le labo reste **strictement unidirectionnel**. L'émetteur ne reçoit rien et ne dépend d'aucune
réception. Son journal est un **banc de mesure** : il sert à attribuer les rafraîchissements
manqués, mais n'est jamais une entrée de l'analyse. L'identité de chaque image (condition, état)
est écrite dans l'image elle-même (FORMAT.md §4).

> État au 2026-12-02 : la chaîne d'affichage est vérifiée **hors écran** (0 écart sur tous les
> adaptateurs du poste) et **en fenêtre d'essai à travers la vraie chaîne d'échange, DWM et une
> capture GDI** (0 écart, §6.3). Le plein écran (`play`, `selftest`) n'a **pas encore été
> exécuté** : il est NOT RUN et sera lancé avec l'utilisateur. Aucune mesure optique n'a été
> faite.
>
> 2026-12-03 : première émission plein écran en séance 1 (écran A, HDR actif, PC chargé) ; 25 %
> d'états prolongés, diagnostiqués sur le journal (§7 bis) et corrigés dans le code
> (chargements de textures cadencés, §4) ; la vérification plein écran de la correction est
> NOT RUN (§9). Le journal signale désormais la première image présentée (§7) et l'état coupé
> par l'arrêt (`truncated`).

## 1. Construire et tester

```sh
source tools/env.sh && export CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/lab
cd research/lab
cargo build --offline --release -p lab-tx      # → D:/dev/VORQALUX/.target/lab/release/lab-tx.exe
cargo test --offline -p lab-tx                 # 20 unitaires + 3 CLI (aucune fenêtre plein écran)
cargo clippy --offline -p lab-tx --all-targets -- -D warnings
cargo fmt -p lab-tx -- --check
```

Le paquet rejoint le workspace du labo par le motif `apps/*` de `research/lab/Cargo.toml`, sans
modification de ce fichier. Il dépend de `vq-lab-core` et **jamais** de fountain, rx ou sched :
le `research/lab/Cargo.lock` ne contient ni raptorq, ni vq-fountain, ni vq-rx, ni vq-sched.

Dépendances ajoutées, épinglées, toutes déjà présentes dans le cache local (build hors ligne) :
wgpu 30.0.2 (backend DX12 seul), winit 0.30.13, pollster 0.4.0, windows-sys 0.61.2,
windows 0.62.2, log 0.4.35, plus serde, serde_json, png, rayon et clap aux versions du labo.
Licences MIT, Apache-2.0 ou les deux. Aucune n'ouvre de socket.

Le code `unsafe` est confiné à deux modules documentés :
- `win32.rs` : veille, QPC, priorité de thread, QueryDisplayConfig, VRR, capture GDI, coins
  carrés de la fenêtre d'essai (`DwmSetWindowAttribute`) ;
- `dxgi.rs` : lecture de `GetFrameStatistics` sur la chaîne d'échange.

Le reste du paquet est soumis au `unsafe_code = "deny"` du workspace.

## 2. Sous-commandes

| Commande | Fenêtre | Rôle |
|---|---|---|
| `lab-tx displays [--json]` | aucune | Inventaire des écrans : index, résolution physique, fréquences (winit, cible et signal QueryDisplayConfig), HDR, bits par canal, GPU de sortie (PCI), géométrie lab-frame (module M, zone de données), cadence d'ordonnancement, avertissements |
| `lab-tx play CAMPAGNE --display N [--from C] [--to C] [--tours N] [--seconds T] [--log tx_log.jsonl] [--report bilan.json] [--lead-in 0.5] [--jobs 4] [--slots 10] [--refresh HZ] [--windowed LxH]` | plein écran (ou fenêtre d'essai) | Émission. Échap arrête. |
| `lab-tx selftest CAMPAGNE --display N [--conditions a,b] [--save DIR] [--report r.json] [--log …] [--windowed LxH]` | plein écran (ou fenêtre d'essai) | Auto-test du rendu réel (§5) |
| `lab-tx verify CAMPAGNE [--screen LxH]… [--conditions …] [--states 2] [--adapter all\|N] [--report …]` | aucune | Vérification hors écran octet pour octet (§5) |
| `lab-tx bench CAMPAGNE [--screen 3200x2000] [--conditions …] [--states 120] [--jobs 1,2,3] [--slots 6] [--adapter N] [--report …]` | aucune | Temps de rendu par état et cadence d'états soutenue (§6) |

L'option globale `--threads N` fixe le nombre de fils de rendu CPU (défaut : cœurs logiques − 2).
Les conditions se désignent par leur étiquette exacte ou par leur indice. `--from` et `--to`
délimitent une plage incluse, parcourue en boucle jusqu'à Échap, jusqu'à `--tours N` ou jusqu'à
`--seconds T`.

Codes de sortie : 0 en cas de succès, 1 en cas d'erreur (écran introuvable, campagne invalide,
erreur graphique, auto-test en échec, écart à `verify`), 2 en cas d'arguments invalides.

## 3. Chaîne d'affichage

Reprise de `apps/desktop` (copie, aucune dépendance) et de research/reports/M3_desktop.md §8.

1. **Rendu CPU par le cœur.** Le thread de préparation appelle
   `FrameRenderer::render_with(cond, état, …)` à la résolution EXACTE de la cible. Deux
   formats :
   - **gris** (`Gray8`) pour toute condition `luma`, étalonnages compris : 1 octet par pixel.
     Le test `luma_conditions_are_exactly_gray` vérifie que R = V = B = Y dans ce cas ;
   - **couleur** (`Rgba8`) pour `rgb`, `r`, `g` et `b`.
2. **Anneau de textures.** L'image est écrite telle quelle (`Queue::write_texture`) dans une
   tranche libre de l'anneau : texture `R8Uint` (gris) ou `Rgba8Uint` (couleur), sans
   conversion. Le thread de présentation rend la tranche dès qu'il passe à l'état suivant.
3. **Shader de copie exacte.** Un triangle couvre toute la cible. Le texel est lu par
   `textureLoad` à la coordonnée entière du pixel : aucun échantillonneur, aucun filtrage,
   aucune mise à l'échelle. Le shader écrit `v / 255` dans une cible **non sRGB**
   (`Bgra8Unorm`, sinon `Rgba8Unorm` ; les formats `*Srgb` sont refusés). Pas de mélange, pas
   de MSAA, pas de dithering.
4. **Surface et fenêtre.**
   - Présentation Fifo (VSync), `desired_maximum_frame_latency = 1`, espace `Srgb`.
   - Fenêtre plein écran sans bordure, qui doit mesurer exactement la résolution physique de
     l'écran (sinon erreur : protection contre la virtualisation DPI).
   - Le GPU de rendu est celui qui pilote la sortie : identifiants PCI de QueryDisplayConfig
     comparés à ceux de l'adaptateur. À défaut, un GPU de repli est pris et un avertissement
     est consigné.
   - Le niveau « toujours au premier plan » est appliqué **après** la configuration de la
     chaîne d'échange (sinon DXGI_ERROR_INVALID_CALL) ; `VQ_NO_TOPMOST=1` le désactive.
   - Curseur masqué, mise en veille empêchée (`SetThreadExecutionState`). Le thread de
     présentation est en priorité « la plus haute » (`thread_priority_raised` dans le bilan).
5. **Robustesse.**
   - Une panique du thread de présentation est rattrapée et convertie en bilan d'erreur ; la
     fenêtre est toujours fermée et le code de sortie vaut 1.
   - Les erreurs wgpu non capturées terminent l'émission en erreur.
   - Échap ou la fermeture de la fenêtre arrêtent l'émission.
6. **Avertissements**, repris de `vorqalux-tx`, affichés et consignés dans le journal :
   - HDR actif (QueryDisplayConfig et DXGI) : les niveaux émis ne sont plus les octets sRGB ;
   - gestion automatique des couleurs ;
   - VRR activée ou non définie ;
   - fréquence de la cible différente du signal ;
   - écart de cadence mesuré supérieur à 2 % ;
   - GPU de repli ;
   - écran ou cadence différents du champ `display` de la campagne.

## 4. Ordonnancement, cadence, prolongations

- **Cadence d'ordonnancement.** C'est la fréquence exacte de l'écran (QueryDisplayConfig)
  arrondie au centième de Hz, soit exactement la valeur écrite dans les en-têtes : 120,00 Hz
  pour 119,99988 Hz, 74,97 Hz pour 74,973 Hz. Le nombre d'états de chaque condition
  (`⌈durée × f / tenue⌉`) est donc celui que l'analyse reconstruit à partir des images.
  `--refresh` l'impose à des fins de diagnostic.
- **Mise en garde pour l'analyse.** `vqlab analyze` donne la priorité au champ `display` de la
  campagne sur les en-têtes (research/lab/README.md). Si l'écran ou la cadence diffèrent de ce champ,
  il faut passer `--screen LxH --refresh F` à l'analyse. `lab-tx` affiche la commande exacte
  (« analyse : vqlab analyze … ») et l'avertissement correspondant.
- **Liste de lecture.** Les conditions `from..=to` et tous leurs états forment une suite
  numérotée `seq` = 0, 1, 2…, sans trou, parcourue en boucle. Les positions (règles,
  en-têtes) restent les positions de campagne : jouer une partie de la campagne ne change rien
  pour l'analyse.
- **Préparation d'avance.** Un thread dédié rend `jobs` états à la fois (rayon) et les dépose
  dans l'anneau de `slots` tranches, dans l'ordre. L'avance est d'au plus `slots − 1` états.
  Défauts : `jobs` = 4 et `slots` = 10 (§6).
- **Chargement des textures** (corrigé le 2026-12-03 d'après le journal de la séance 1, §7 bis).
  `write_texture` ne fait qu'une copie dans une zone de transfert : la copie GPU part avec la
  soumission suivante de la file. Chaque chargement est désormais **soumis aussitôt** par le fil
  de préparation (soumission vide), et en émission il est **cadencé** : au plus un chargement
  après chaque présentation (deux pour une tenue de 1), juste après elle, pour que la copie dispose
  de toute la période (`producer::UploadPacer`, compteur `PresentClock` incrémenté après chaque
  `present`). Avant la première présentation (amorçage de l'anneau), aucune limite ; si aucune
  présentation n'arrive en 50 ms (fenêtre masquée), le chargement part quand même. Les bancs hors
  écran (`verify`, `bench`) chargent au plus vite.
- **Présentation.** Une image par rafraîchissement :
  1. acquisition du tampon d'échange (bloquante, VSync) ;
  2. si l'état courant a reçu ses `tenue` présentations, retrait **non bloquant** de l'état
     suivant. S'il n'est pas prêt, l'état courant est re-présenté : c'est une présentation
     « faute d'état prêt », et l'état est prolongé ;
  3. dessin, soumission, `present` ;
  4. lecture DXGI et ligne de journal.
- **Aucun état sauté.** Les états arrivent dans l'ordre et chacun reçoit au moins sa tenue. La
  continuité de `seq` est vérifiée à chaque changement (`skipped_states`, toujours 0, et une
  ligne `skip` dans le journal si jamais elle était rompue). Une durée ne peut que s'allonger,
  jamais se raccourcir, et chaque allongement est journalisé.
- **Retards.** Un intervalle d'acquisition supérieur à 1,5 période est une présentation
  « en retard », avec `round(intervalle / période) − 1` rafraîchissements manqués estimés,
  attribués à l'état affiché. **Cette estimation est une borne haute.** Une fenêtre
  d'essai a montré une acquisition à 15,33 ms sans aucune image répétée : la file de
  présentation avait absorbé le retard, et `present_refresh_count − present_count` est resté
  constant (§7). Quand les statistiques DXGI sont disponibles, ce sont
  `missed_refreshes_dxgi` et `glitches` qui font foi.
- **Amorce** (`--lead-in`, 0,5 s par défaut). Le premier état est présenté
  `round(lead_in × f)` fois avant le début de la séquence, le temps que la composition se
  stabilise et que la caméra fasse sa mise au point. Ces présentations sont journalisées
  (`lead_in: true`) mais exclues des statistiques de régime : cadence, retards, prolongations,
  DXGI.

## 5. Vérification de l'exactitude

- **`verify`** (sans fenêtre). C'est la chaîne d'émission complète (thread de préparation,
  anneau, shader) qui rend dans une cible hors écran `Bgra8Unorm` puis `Rgba8Unorm`, sur
  chaque adaptateur DX12. Chaque image est relue et comparée **octet pour octet** (alpha
  compris, tolérance 0) au rendu logiciel du cœur `FrameRenderer::render` (BGRA ou RGBA). Le
  test `offscreen_chain_matches_core_exactly` fait de même en 3200 × 2000 et en 1920 × 1080 sur
  une campagne de 7 conditions : binaire et PAM-16 à 1 px, PAM-4 RVB à 1 px, canal V seul,
  mode codé, aplats, mire.
- **`selftest`** (plein écran, même principe que `vorqalux-tx selftest`). L'émission parcourt
  les 3 premiers états de chaque condition visée. Pour chacune :
  1. l'état est figé (au moins 4 présentations identiques) ;
  2. l'écran réel est capturé par GDI (`BitBlt`) ;
  3. **tout l'écran** est comparé pixel par pixel (B, V, R ; tolérance 0) au rendu du cœur du
     même (condition, état).

  La commande échoue (code 1) au moindre écart ; `--save` enregistre les captures en PNG.
  Chaque capture est comparée aussitôt, puis libérée.

  Avec `--windowed LxH`, c'est la zone cliente de la fenêtre d'essai qui est capturée. Elle
  doit rester visible et non recouverte. Les coins de cette fenêtre sont rendus carrés
  (`DwmSetWindowAttribute`), car Windows 11 arrondit les coins des fenêtres décorées : un
  premier essai sans cette précaution a donné exactement 112 pixels différents sur 400 000,
  tous dans les deux coins inférieurs de la zone cliente (lignes 486 à 499 de 500).
  Portée de la preuve : GDI lit le tampon composé par Windows, avant la LUT matérielle et la
  dalle. La commande prouve que les octets arrivent intacts dans le tampon de l'écran, **pas**
  ce que la dalle émet : avec le HDR actif, la luminance émise diffère des octets sRGB, et ce
  sont les rampes et les aplats de la campagne qui la mesurent.

## 6. Performance

### 6.1 Banc hors écran

Le banc mesure le temps de rendu CPU par état, le temps de `write_texture`, et les états par
seconde soutenus de bout en bout (préparation + dessin GPU, sans VSync).

Conditions de mesure : i9-13980HX, 32 fils, adaptateur Intel UHD (celui qui pilote l'écran
interne), 30 fils de rendu. **La machine était chargée par d'autres processus** : charge CPU
globale de 90 à 97 % avant et après chaque banc. Sur 3 s, un processus `vqlab` occupait
15,8 cœurs et un processus `vorqalux` 7,8 cœurs (mesure `Get-Process`). Ces chiffres sont donc
des **minorants**, à refaire sur machine au repos.

`lab-tx bench campaigns/bench_rendu.json --screen 3200x2000 --states 120 --jobs 1,2,3 --adapter 0`
(6 tranches, `D:/dev/VORQALUX/work/lab/labtx/bench_3200_intel_run1.json`) :

| Condition | Type | jobs = 1 : rendu p50 / p95 (ms), états/s | jobs = 2 : états/s | jobs = 3 : états/s |
|---|---|---|---|---|
| binaire 1 px | gris | 15,9 / 33,4 ; 51,1 | 64,4 | 83,9 |
| PAM-16 1 px | gris | 10,8 / 23,0 ; 68,6 | 91,5 | 92,2 |
| PAM-4 RVB 1 px | couleur | 16,5 / 27,7 ; 42,4 | 49,1 | 52,1 |
| PAM-4 4 px | gris | 6,6 / 15,6 ; 111,0 | 142,3 | 168,7 |
| binaire 1 px RS(255,223) | gris | 14,3 / 25,1 ; 54,8 | 78,5 | 83,2 |
| PAM-16 2 px RS(255,191) | gris | 11,6 / 22,5 ; 64,2 | 85,0 | 110,6 |
| mire 1 px | gris | 8,1 / 18,0 ; 89,2 | 85,4 | 66,6 |
| aplats | gris | 10,5 / 46,9 ; 55,5 | 73,0 | 85,5 |

`write_texture` médian : de 0,9 à 1,7 ms en gris (6,4 Mo), de 4,5 à 5,0 ms en couleur (25,6 Mo).

`lab-tx bench campaigns/caracterisation_v1.json --screen 3200x2000 --conditions echelon-t1,binaire-c4-t1,binaire-c4-t2,binaire-c1,pam16-c4,pam4-rvb-c4,binaire-c3-rs223 --states 240 --jobs 1,2,4 --slots 10 --adapter 0`
(`bench_carac_3200_intel.json`) :

| Condition | Demande à 120 Hz (états/s) | jobs = 1 | jobs = 2 | jobs = 4 |
|---|---|---|---|---|
| echelon-t1 (16 px, tenue 1) | 120 | 75,3 | 96,6 | **124,7** |
| binaire-c4-t1 (4 px, tenue 1) | 120 | 67,9 | 96,3 | **126,4** |
| binaire-c4-t2 (4 px, tenue 2) | 60 | 72,6 | 94,4 | 128,0 |
| binaire-c1 (1 px, tenue 4) | 30 | 48,2 | 67,3 | 81,7 |
| pam16-c4 (tenue 4) | 30 | 67,7 | 96,4 | 126,8 |
| pam4-rvb-c4 (couleur, tenue 4) | 30 | 49,5 | 66,2 | 65,4 |
| binaire-c3-rs223 (codé, tenue 4) | 30 | 70,7 | 95,3 | 130,1 |

Lecture des deux tableaux :
- Sur machine chargée, toutes les conditions de `caracterisation_v1` sont soutenables à leur
  cadence. Les plus exigeantes (tenue 1 à 120 Hz) ne le sont qu'avec `jobs` = 4, avec une
  marge d'environ 4 % : d'où les défauts `jobs` = 4 et `slots` = 10.
- Le gris à 1 px plafonne vers 80 à 90 états/s, la couleur à 1 px vers 50 états/s.
- Même un état trivial (échelon de 16 px) coûte environ 8 ms, car c'est la composition
  plein cadre du cœur qui domine.
- Une émission en tenue 1 à 120 Hz avec des cellules de 1 px n'est **pas** soutenable avec
  cette chaîne. Les prolongations seraient journalisées, jamais silencieuses (§8).

**Profil rapide, séance A (2026-12-03, après la correction des chargements ; PC peu chargé,
15 % de charge processeur relevée avant le banc).** TEST hors écran, aucune fenêtre :
`lab-tx bench research/lab/campaigns/seance1/profil_rapide_ecranA.json --screen 3200x2000 --refresh 120 --states 120 --jobs 1,2,4 --slots 10 --adapter 0`
(`D:/dev/VORQALUX/work/lab/phase4-campagne/bench/labtx_bench_profil_rapide.json`). Nouvelle
colonne : temps GPU des copies de chargement (soumission → fin, `write_texture` exclu, médiane
de 12 mesures), pour UN état et pour un lot de `jobs` états soumis ensemble (comportement d'avant
la correction).

| Condition | jobs | rendu CPU p50 / p95 (ms) | états/s soutenus | copie GPU 1 état / lot (ms) |
|---|---|---|---|---|
| `aplats-9` | 4 | 7,9 / 13,1 | 236,4 | 1,68 / **6,33** |
| `bin-c2-h8` | 4 | 11,6 / 19,6 | 179,4 | 1,88 / **6,98** |
| `bin-c2-h6` (demande : 20 états/s) | 1 / 2 / 4 | 5,8 / 11,0 ; 7,3 / 10,3 ; 10,1 / 13,8 | 135,3 / 171,1 / 210,0 | 1,88 / **6,83** (jobs 4) |
| `bin-c3-h8` | 4 | 8,1 / 11,4 | 171,8 | 1,83 / **6,93** |

`vqlab bench-render … --format gray --states 60` (rendu CPU seul, 32 fils) : 6,2 à 8,1 ms
médians, 13,8 ms au p95 pour `bin-c2-h8` (123 à 161 états/s). Lecture :
- **La tenue 6 est tenue par le rendu** : 20 états/s demandés, ≥ 135 soutenus hors écran même
  avec `jobs` = 1 (marge × 6,8), 210 avec `jobs` = 4. Ces chiffres sont mesurés SANS cadencement
  des chargements (voir ci-dessous).

**Chemin cadencé (relecture du 2026-12-03).** En émission, le fil de préparation rend un lot de
`jobs` états, PUIS les charge un par présentation : le lot suivant n'est rendu qu'après
`jobs − 1` périodes d'attente (≈ 25 ms à 120 Hz pour `jobs` = 4). Ce chemin n'était exercé par
aucun banc ; `lab-tx bench … --pace-hz 120` le mesure désormais avec le vrai producteur, une
horloge simulée à 120 Hz tenant lieu des présentations (TEST hors écran, aucune fenêtre ; PC peu
chargé ; `D:/dev/VORQALUX/work/lab/phase4-campagne/corr/bench/`), et le test
`paced_producer_delivers_every_state_at_the_paced_rate` le vérifie à 240 Hz :

| Condition (`jobs` = 4, 10 tranches) | rendu p50 / p95 (ms) | états/s au plus vite | états/s cadencés à 120 Hz | demande à 120 Hz |
|---|---|---|---|---|
| `aplats-9` | 3,6 / 5,7 | 282,9 | 119,7 | 15 |
| `bin-c2-h8` | 5,9 / 8,6 | 238,8 | 119,7 | 15 |
| `bin-c2-h6` | 5,9 / 8,7 | 227,4 | 119,7 | 20 |
| `bin-c3-h8` | 5,1 / 7,5 | 289,7 | 119,9 | 15 |
| `mix248-prop-rs` (modulations_ecranA) | 12,8 / 17,5 | 167,8 | 119,9 | 15 |
| `pam8-c4` (modulations_ecranA) | 5,2 / 6,7 | 249,5 | 119,1 | 15 |

Lecture : tant que le rendu d'un lot tient dans une période, le débit cadencé est celui du
cadencement lui-même (1 chargement par présentation, ≈ 120 états/s), 6 à 8 fois la demande de la
séance A. CALCUL pour un rendu lent de durée R par lot : débit ≈ `jobs / (R + (jobs − 1) × T)` ;
avec le rendu maximal de `mix248-prop-rs` relevé en A-d1 sous forte charge (R ≈ 390 ms), 9,6
états/s cadencés contre 10,3 sans cadencement, pour 15 demandés : dans ce cas extrême, c'est la
charge du PC, non le cadencement (−6 %), qui épuise l'avance des 10 tranches. Recouvrir le rendu
du lot suivant et les chargements cadencés n'a donc pas été fait (gain nul pour la séance A).
- **Un lot de 4 copies occupe le GPU 6,3 à 7,0 ms**, soit 76 à 84 % d'une période de 8,33 ms,
  avant le dessin plein cadre et la composition de DWM (HDR) : de quoi manquer la VSync, comme le
  journal de la séance 1 l'a montré (§7 bis). Une copie seule prend 1,7 à 2,1 ms.

### 6.2 Essais en fenêtre

Fenêtre normale, non prioritaire, sans prise de focus, sur l'écran interne (HDR actif, Intel),
arrêt automatique, journal complet sous `D:/dev/VORQALUX/work/lab/labtx/` :

| Commande (`play … --display 0 --windowed …`) | Présentations | Cadence mesurée | En retard (intervalles) | Manqués selon DXGI | Faute d'état prêt | États sautés |
|---|---|---|---|---|---|---|
| `exemple_minimal.json --windowed 800x500 --from binaire-c4 --to pam4-c4 --tours 1`, sans amorce (`win_tours1`) | 240 | 117,888 Hz | 4 (≈ 5) | - (référence DXGI faussée par des lectures nulles au démarrage, corrigé depuis) | 0 | 0 |
| même commande, amorce 0,5 s (`win_tours1b`) | 300 dont 60 d'amorce | 120,003 Hz | 0 | 0 (239 présentations, 239 rafraîchissements) | 0 | 0 |
| `bench_rendu.json --windowed 800x500 --from binaire-c1 --to pam4-rvb-c1 --seconds 3.5`, tenue 1 (`win_hold1`) | 419 | 120,009 Hz | 0 | 0 (358 / 358) | 2 (rendu sous charge) | 0 |
| `caracterisation_v1.json --windowed 1280x800 --from binaire-c4-t1 --to pam4-rvb-c6 --seconds 4` (`win_carac`) | 480 | 119,718 Hz | 1 (intervalle de 15,33 ms) | 0 (421 / 421) | 0 | 0 |
| `caracterisation_v1.json --windowed 1280x800 --from binaire-c4-t1 --to binaire-c4-t1 --seconds 3` (`win_t1`) | 420 | 118,809 Hz | 3 (≈ 3) | 2, en 3 épisodes (300 présentations, 302 rafraîchissements) | 0 | 0 |

Toutes les tours et toutes les durées se sont arrêtées d'elles-mêmes, avec le code 0. Pour un
écran absent (`--display 9`), le programme sort avec le code 1 et le message
« écran 9 introuvable ». Une fenêtre composée par DWM n'est **pas** représentative du plein
écran.

### 6.3 Auto-test en fenêtre (vraie chaîne d'échange + DWM + capture GDI)

Mêmes conditions que §6.2. Les captures sont comparées pixel par pixel au rendu du cœur,
tolérance 0 ; aucun PNG n'est enregistré. Rapports sous `D:/dev/VORQALUX/work/lab/labtx/`.

| Commande (`selftest … --display 0 --windowed …`) | Captures | Pixels par capture | Écarts | Résultat |
|---|---|---|---|---|
| `exemple_minimal.json --windowed 800x500`, avant les coins carrés (`selftest_win`) | 6 | 400 000 | 112 par capture, tous dans les coins inférieurs | ÉCHEC (arrondi DWM) |
| `exemple_minimal.json --windowed 800x500` : aplats, damier, binaire, PAM-4, codé, échelon (`selftest_win2`) | 6 | 400 000 | 0 | RÉUSSI |
| `bench_rendu.json --windowed 960x600 --conditions pam4-rgb-c1,binaire-c1,pam16-c2-rs,mire-c1` (`selftest_win3`) | 4 | 576 000 | 0 | RÉUSSI |
| `caracterisation_v1.json --windowed 960x600 --conditions pam4-rvb-c4,pam4-rvb-c6,aplats-17-lin,binaire-c3-rs223` (`selftest_win4`) | 4 | 576 000 | 0 | RÉUSSI |

Le HDR était actif sur l'écran : les octets arrivent intacts dans le tampon composé par DWM,
couleur et cellules de 1 px comprises. Ce que la dalle émet reste à mesurer par la caméra.

## 7. Journal `vqlab-txlog-1` (`--log`)

Le journal contient une ligne JSON par enregistrement. Il est écrit par un thread dédié : la
présentation n'attend jamais le disque. Les QPC sont en ticks ; `qpc_frequency` est donné dans
l'enregistrement `start` (10 000 000 sur ce poste). Les lignes passent par un tampon de 1 Mio,
SAUF `start`, `first_present` et `sequence_start`, **vidées sur disque dès leur écriture**
(`flush` puis `sync_data` sur le fil d'écriture ; TEST
`flushed_lines_are_visible_before_the_log_is_closed`) : un autre processus peut les lire
pendant l'émission.

**Première image présentée** (ajouté le 2026-12-03 : en séance 1, `lab-run.sh` lançait la
capture après un `sleep 3` et l'émetteur n'a affiché que 1,2 s plus tard). Deux lignes, écrites
dans cet ordre, une seule fois chacune :

```json
{"type":"first_present","present":0,"qpc_acquired":…,"qpc_presented":…,"unix_ms":1764750000123,
 "seq":0,"cond":0,"state":0,"label":"aplats-9","lead_in":true,"lead_in_presents":60}
{"type":"sequence_start","present":60,"qpc_acquired":…,"qpc_presented":…,"unix_ms":1764750000623,
 "seq":0,"cond":0,"state":0,"label":"aplats-9","lead_in":false,"lead_in_presents":60}
```

- `first_present` : la première image de la campagne (premier état de la liste de lecture) vient
  d'être remise à `present` ; elle est EN PRINCIPE à l'écran au rafraîchissement suivant. **Non
  vérifié pour l'entrée en plein écran** : dans les quatre journaux plein écran de la séance 1
  (A-d1, A-reglage, `tx_cadrage`, `tx_cadrage2`), la présentation 0 a échoué aux statistiques
  DXGI (`dxgi_error` `0x887A000B`) et la présentation 1 est venue 22 à 40 ms plus tard (`late`,
  2 à 4 rafraîchissements manqués estimés ; 33,2 ms en A-d1) ; la première image a donc pu
  n'apparaître que quelques dizaines de ms après cette ligne. Pendant l'amorce (`lead_in: true`,
  `--lead-in` 0,5 s par défaut), ce même état reste affiché `lead_in_presents` présentations.
- `sequence_start` : première présentation comptée de la séquence (fin de l'amorce) ; identique
  à `first_present` si `--lead-in 0`.
- `unix_ms` : horloge murale du PC (ms depuis 1970) au retour de `present`, pour comparer avec
  l'heure d'un autre outil du PC ; `qpc_*` pour le reste du journal. Aucune horloge commune avec
  le téléphone (aucun canal de retour) : l'heure du capteur n'est jamais comparée à celle-ci.
- La même information est écrite sur la sortie d'erreur (`lab-tx : première image présentée
  (présentation 0, condition 0 état 0, unix_ms …)`), non tamponnée.

Usage prévu par `lab-run.sh` : lancer `lab-tx play … --log tx_log.jsonl`, attendre qu'une ligne
contienne `"type":"first_present"` PLUS une marge (≥ 0,1 s, à cause de l'entrée en plein écran
ci-dessus), ou attendre `sequence_start` (0,5 s plus tard, après l'amorce), puis seulement lancer
la capture. `lab-run.sh` (lot O, 2026-12-03) attend `first_present` puis 0,5 s
(`VQ_TX_SIGN_MARGIN`), ce qui couvre ce cas.

**`start`** :
- `format`, `qpc_frequency`, `qpc_start` ;
- `campaign` : nom, fichier, graine, étiquette, et pour chaque condition l'étiquette, la
  modulation, `cell_px`, les niveaux, les canaux, la tenue et le nombre d'états ;
- `screen`, `windowed`, `refresh_hz_used`, `header_refresh_centi_hz` ;
- `display` (inventaire complet), `warnings` ;
- `gpu` : adaptateur, format, espace couleur, HDR, `swap_chain_stats` ;
- `play_list`, `tours`, `seconds`, `lead_in_presents`, `render_threads`, `jobs`, `slots`,
  `thread_priority_raised`.

**`present`**, une ligne par présentation :

| Champ | Sens |
|---|---|
| `present` | indice de présentation (0, 1, 2…) |
| `qpc_acquired` | QPC au retour de l'acquisition du tampon (libération par la VSync) |
| `qpc_presented` | QPC au retour de `present` |
| `seq`, `cond`, `state` | état affiché (identité aussi écrite dans l'image) |
| `repeat` | rang dans l'affichage de l'état (≥ tenue : prolongé) ; jamais de débordement si un gel tombe pendant l'amorce (`play::repeat_index`, 0) |
| `interval_ms`, `late`, `missed_est` | intervalle depuis l'acquisition précédente, plus de 1,5 période, rafraîchissements manqués estimés |
| `underflow` | état suivant non prêt : re-présentation |
| `frozen`, `lead_in` | gel d'auto-test, amorce |
| `ready` | états prêts d'avance dans l'anneau |
| `present_id` | `IDXGISwapChain::GetLastPresentCount` juste après `present` : identifiant DXGI de cette présentation, à rapprocher des `dxgi.present_count` / `present_refresh_count` des lignes suivantes pour imputer sans ambiguïté une image répétée (RZ-3) |
| `dxgi` | `{present_count, present_refresh_count, sync_refresh_count, sync_qpc}` lus juste après `present` |
| `dxgi_error` | HRESULT en cas d'échec ; `0x887A000B` (DISJOINT) à la première présentation |

`dxgi` décrit la dernière présentation **arrivée à l'écran**, avec un retard possible de
quelques présentations. Une image répétée se lit comme une augmentation de
`present_refresh_count − present_count`.

**`state`**, à la fin de l'affichage de chaque état :
- identité : `seq`, `tour`, `cond`, `state`, `hold` ;
- compteurs : `presents`, `underflow_presents`, `frozen_presents`, `missed_est`,
  `refreshes_est`, `prolonged`, `missed_at_boundary` (manqués détectés quand l'état n'avait été
  présenté qu'une fois : avec une file de profondeur 1, l'image restée à l'écran pouvait encore
  être celle de l'état précédent), `prolonged_uncertain` (`prolonged` ne repose que sur de tels
  manqués : imputation incertaine à ±1 état, à trancher par `present_id` et DXGI), `truncated`
  (état coupé par l'arrêt de l'émission avant sa tenue : ni prolongé ni raccourci ; ajouté le
  2026-12-03, absent des journaux antérieurs) ;
- bornes : `first_present`, `last_present`, `qpc_first`, `qpc_last`, et `qpc_ready` (avance =
  `qpc_first − qpc_ready`) ;
- coûts : `render_ms`, `upload_ms`.

**`skip`** (ne devrait jamais apparaître), **`error`**, et **`end`** : le bilan complet,
identique à `--report`.

`vqlab txlog <journal> [--campaign C]` affiche, par condition, ce que `vqlab analyze --txlog`
retient du journal (états, prolongés, Σ tenues, Σ rafraîchissements, rapport) et le nombre
d'états exclus parce que coupés par l'arrêt (METRIQUES.md §1). Rejeu sur une COPIE du journal
de A-d1 (séance 1, `D:/dev/VORQALUX/work/lab/phase4-campagne/txlog/avant_apres.tsv`) : 397 états
retenus, 1 exclu (le dernier, `pam8-c4`, 3 présentations sur 8) ; rapport de `pam8-c4` 0,9853 →
**1,0234** ; les 28 autres conditions inchangées à 10⁻⁴ près (TEST logiciel sur données
mesurées, pas une nouvelle mesure).

## 7 bis. Diagnostic des états prolongés de la séance 1 (2026-12-03)

Constat (MESURÉ, `A-d1/tx_bilan.json`) : 100 états prolongés sur 398 (84 d'un rafraîchissement,
16 de deux), 111 présentations en retard, 116 rafraîchissements manqués (DXGI : 116 en 111
épisodes, même compte), cadence 115,8 Hz au lieu de 120, plein écran, Intel UHD, HDR actif, PC
chargé par d'autres calculs. Mêmes symptômes au réglage (A-reglage : 93 retards, 44 états
prolongés sur 163) et à la mire de cadrage de 120 s (`tx_cadrage.jsonl` : 528 retards, 579
manqués, 332 états prolongés sur 1 147, rendu de 5 ms seulement), et à la seconde mire de
cadrage (`tx_cadrage2.jsonl`, 12 h 46 : 117 retards, 95 états prolongés sur 384).

Analyse des quatre journaux (CALCUL sur journaux mesurés, script
`D:/dev/VORQALUX/work/lab/phase4-campagne/diag_tx.py`, sorties `diag_*.json` et, après la
relecture, `corr/diag/diag_*.json` qui ajoutent `tx_cadrage2` et le découpage en fenêtres) :

| Hypothèse | Ce que dit le journal | Verdict |
|---|---|---|
| File d'états prêts vide | 0 présentation « faute d'état prêt » dans les trois journaux ; au moment des retards, 3 à 9 états prêts (médiane 9) | **exclue** |
| Fil de présentation en retard (rendu, priorité) | l'acquisition revient 0,11 ms (médiane ; 0,13 ms pour les retards, max 0,58 ms) après la VSync DXGI ; travail acquisition → `present` 0,46 ms médian (0,60 ms avant un retard) : le fil présente à l'heure, avec ≈ 7,5 ms d'avance | **exclue** comme cause principale |
| Coût de rendu des conditions | corrélation rendu médian / taux de prolongation : +0,28 (A-d1), −0,30 (cadrage), +0,56 (réglage, 9 conditions) : incohérente ; pendant les rendus de plus de 30 ms, 0,7 % de retards contre 3,5 % en moyenne ; la mire de cadrage (rendu 5 ms) a autant de retards | **exclue** |
| Changement d'état ou de condition | 1ʳᵉ présentation d'un état : 2,3 % de retards (moyenne 3,5 %) ; changement de condition : 2 sur 65 | **exclue** |
| Rythme régulier | écart médian entre retards **266,7 ms = 32 rafraîchissements = 4 états de tenue 8** (A-d1 : 54 écarts sur 110 entre 250 et 300 ms) ; tenue 12 (cadrage) : pic à 400 ms = 4 états de tenue 12 ; 4 = `jobs` | **rythme du lot de préparation** |
| Chargements de textures | **93 % des retards de A-d1** (90 % au second cadrage, 60 % au premier, 50 % au réglage) surviennent ≤ 3 rafraîchissements après la fin d'un lot (`qpc_ready`), alors que 5 à 7 % seulement des présentations tombent dans cette fenêtre ; voir le découpage ci-dessous ; au cadrage, ≈ 29 retards par 10 s en régime (≈ 1 par lot de 4 états) | **cause principale (hypothèse la mieux étayée)** |
| Charge extérieure | cadrage : épisodes de 60 à 90 s et de 100 à 110 s avec des retards consécutifs (jusqu'à 102 par 10 s) sans lien avec les lots ; réglage : 49 % des retards hors fenêtre des lots | **cause secondaire**, épisodique mais non négligeable |

Découpage en fenêtres (relecture ; CALCUL sur journaux mesurés) : présentations acquises ≤ 3
périodes après la fin d'un lot (« fenêtre lot ») ou plus tard (« hors lot »), et états que les
retards hors lot prolongeraient ENCORE si la correction supprimait tous les retards liés aux lots
(le retard signalé à la présentation p traduit le blocage de p − 1) :

| Journal (tenue) | Fenêtre lot : présentations / retards / taux | Hors lot : présentations / retards / taux | Retards hors lot (part) | États prolongés résiduels |
|---|---|---|---|---|
| A-d1 (8) | 223 / 103 / 46,2 % | 2 956 / 8 / 0,27 % | 7 % | 8 / 398 = **2,0 %** |
| A-reglage (12) | 95 / 47 / 49,5 % | 1 851 / 46 / 2,49 % | 49 % | 11 / 163 = **6,7 %** |
| `tx_cadrage` (12) | 651 / 317 / 48,7 % | 13 107 / 211 / 1,61 % | 40 % | 70 / 1 147 = **6,1 %** |
| `tx_cadrage2` (12) | 240 / 105 / 43,8 % | 4 359 / 12 / 0,28 % | 10 % | 12 / 384 = **3,1 %** |

Lecture : dans la fenêtre d'un lot, près d'une présentation sur deux est en retard, contre 0,3 à
2,5 % hors de cette fenêtre (la formule « 2,2 % sinon » de la première version mêlait au
« sinon » les retards survenant 2 à 3 périodes après un lot). Le mécanisme des lots reste
l'hypothèse la mieux étayée, mais elle ne peut être confirmée que par la vérification plein
écran (NOT RUN, §9).

Mécanisme (déduit du code et du journal, non observé directement) : le fil de préparation
attend 4 tranches libres, rend 4 états en parallèle, puis les charge d'affilée par
`write_texture` ; ces copies (4 × 6,4 Mo en gris) restaient en attente et partaient avec la
**soumission suivante du fil de présentation**, qui finissait alors après la VSync : l'image
restait affichée un rafraîchissement de plus. Un lot tous les 4 états, un état prolongé par lot :
100 prolongés sur 398 (25 %).

Correction (§4, « Chargement des textures ») : soumission propre de chaque chargement et au plus
un chargement juste après chaque présentation. Coût GPU des copies mesuré hors écran (§6.1).
**Attendu (HYPOTHÈSE)** : même si la correction supprimait TOUS les retards liés aux lots, les
retards hors lot laisseraient **2 à 7 % d'états prolongés** dans les conditions de la séance 1
(PC chargé par d'autres calculs, HDR actif) : 2,0 % (A-d1) et 3,1 % (`tx_cadrage2`), mais 6,1 %
(`tx_cadrage`) et 6,7 % (A-reglage), au-dessus du critère L5 (≤ 2 %). Le critère L5 n'est donc
atteignable qu'à deux CONDITIONS explicites : **PC au repos** (aucun autre calcul : ni `vqlab`, ni
`vorqalux`, ni compilation) et **HDR coupé** sur l'écran A ; le résultat d'une vérification qui ne
les remplit pas ne tranche pas. **La vérification plein écran est NOT RUN** (§9).

Autres leviers non retenus : file de présentation plus profonde (`desired_maximum_frame_latency`
2) : absorberait un retard isolé mais brouillerait l'imputation des manqués ; la priorité des
fils de rendu (les retards n'augmentent pas pendant les rendus lourds) ; le mode de présentation
(Fifo reste exigé ; avec le HDR actif, DWM compose de toute façon).

## 8. Bilan (`--report`, sortie standard)

- **Cadence** : `measured_hz_mean` et `intervals` (min, moyenne, p50, p95, p99, p99,9, max),
  calculés hors amorce.
- **Compteurs** : `presents`, `states_shown`, `tours_completed`, `skipped_states` (toujours 0),
  `states_prolonged`, `underflow_presents`, `frozen_presents`, `lead_in_presents`,
  `lead_in_late_presents`, `late_presents`, `missed_refreshes_est`, `acquire_failures`.
- **DXGI** (`dxgi`) : premières et dernières lectures, `presents_elapsed`,
  `refreshes_elapsed`, `missed_refreshes_dxgi`, `glitches`.
- **Préparation** : `render_ms`, `upload_ms`, `min_ready_at_switch`.
- **Par condition** : états affichés, prolongés, faute d'état prêt, manqués estimés, quantiles
  de rendu.
- **Contexte** : `gpu`, `warnings`, `cpu_s`, `stopped_by`, `error`.

## 9. Ce qui n'a pas été exécuté (NOT RUN)

- `lab-tx play` en plein écran, et donc la cadence, les retards et les statistiques DXGI en
  plein écran (« independent flip » éventuel) : à faire avec l'utilisateur.
- `lab-tx selftest` en plein écran : écrit, jamais lancé (seule la variante en fenêtre a été
  exécutée, §6.3). Commande prévue :
  `lab-tx selftest campaigns/caracterisation_v1.json --display 0 --save D:/dev/VORQALUX/work/lab/labtx/selftest --report D:/dev/VORQALUX/work/lab/labtx/selftest.json`.
- Arrêt par Échap : non testé (même code que `vorqalux-tx`). Arrêt sur panique : non provoqué.
- Écran B (1920 × 1080 à 74,973 Hz) : non branché au moment des essais (`displays` n'a listé
  que l'écran interne, index 0). La cadence de 74,97 Hz n'est testée que par
  `header_refresh_is_the_written_value`.
- Banc sur machine au repos et banc sur le GPU NVIDIA : non faits (§6).
- **Correction des états prolongés (§7 bis) en plein écran : NOT RUN.** Commande (PC au repos,
  HDR coupé, aucun autre calcul ; prévenir l'utilisateur, plein écran sur l'écran A) :
  `lab-tx play research/lab/campaigns/seance1/profil_rapide_ecranA.json --display N --seconds 61 --log D:/dev/VORQALUX/work/lab/<séance>/tx_l5/tx_log.jsonl --report D:/dev/VORQALUX/work/lab/<séance>/tx_l5/tx_bilan.json`,
  puis `vqlab txlog …/tx_log.jsonl --campaign research/lab/campaigns/seance1/profil_rapide_ecranA.json`
  et `python -I -B -X utf8 D:/dev/VORQALUX/work/lab/phase4-campagne/diag_tx.py …/tx_log.jsonl`.
  Critère (ADR 0012, lot L5) : **au plus 2 % d'états prolongés sur 60 s** (≤ 18 sur ≈ 900
  états, hors état coupé), **valable seulement PC au repos et HDR coupé** (§7 bis : sous charge,
  2 à 7 % resteraient même si la correction agit) ; pour juger la correction elle-même, le taux
  de retard dans la fenêtre des lots (`late_by_window_3_periods.le3` de `diag_tx.py`) doit
  tomber au niveau du taux hors lot (0,3 à 2,5 % en séance 1, contre 44 à 50 % avant). La rafale
  A-r1 de la séance A (31 s, avec `--play`, HDR coupé) en donne une première lecture, sur 31 s
  seulement.
- Ligne `first_present` en plein écran (vraie chaîne d'échange) : NOT RUN ; le vidage sur disque
  est TESTÉ sans fenêtre (`txlog.rs`).

## 10. Procédure de première séance (avec l'utilisateur)

1. `lab-tx displays` : noter l'index et la fréquence ; si possible, **désactiver le HDR**
   (Paramètres > Affichage) et relancer jusqu'à ce que « HDR actif non » s'affiche.
2. `lab-tx selftest campaigns/caracterisation_v1.json --display N --report selftest.json` :
   exiger « RÉSULTAT : RÉUSSI ».
3. Téléphone en **paysage** (FORMAT.md §4.2), application de capture démarrée, puis
   `lab-tx play campaigns/caracterisation_v1.json --display N --tours 1 --log tx_log.jsonl --report tx_bilan.json`.
4. Analyse avec la commande affichée par `lab-tx` (`--screen` et `--refresh` explicites).
   Rapprocher les sauts d'état vus par la caméra des lignes `late`/`underflow`/`dxgi` du
   journal (RESONANCE.md, campagne RZ-3).

## 11. Limites connues

- **Coût de la composition.** Le rendu est entièrement CPU (composition plein cadre du cœur),
  puis copié tel quel. Pour la tenue 1 à 120 Hz avec des cellules de 1 px, il faudrait une
  expansion des cellules par le GPU (plan de cellules seul + cadre fixe), qui reste à écrire
  et devrait être vérifiée par `verify`.
- **Retards par intervalles.** `late` et `missed_est` comptent aussi les retards
  d'acquisition absorbés par la file : c'est une borne haute. La statistique `prolonged` des
  états en hérite, et un manqué détecté à la première présentation d'un état est imputé à cet
  état alors qu'il peut appartenir au précédent (`prolonged_uncertain`). L'attribution exacte
  d'une image répétée passe par `present_id` et les compteurs DXGI du journal, ce qui reste à
  outiller (outil d'analyse du journal, RZ-3). `vqlab analyze --txlog` n'en utilise que le bilan
  par condition (`refreshes_est / hold`) pour corriger la base de temps des débits.
- **Greffons.** Le registre de modulations de l'émetteur est `ModulationRegistry::default()`
  (`app::registry`). Les greffons Haar P0 et P1 devront y être enregistrés pour être émis.
- **Rendu couleur.** Il transfère 25,6 Mo par état en 3200 × 2000 (`write_texture` ≈ 5 ms) et
  plafonne vers 50 à 65 états/s sur machine chargée.
- **Énumération DXGI.** L'adaptateur Intel apparaît deux fois (`verify` le vérifie deux fois),
  et le pilote « Microsoft Basic Render Driver » (WARP, logiciel) est aussi listé.
