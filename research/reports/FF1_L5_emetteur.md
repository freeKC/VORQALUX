# Lot L5 (ADR 0012) : émetteur du profil rapide FF1 (`vorqalux-tx send --profile fast`)

Date : 2026-12-03. Base : `HEAD` 8f513ab plus les modifications non commitées du lot L4
(transport). Pièces : `research/reports/data/ff1_L5/` (README).

**Statut en une phrase.** L'émetteur FF1 est écrit et compilé ; son chemin HORS ÉCRAN (même
producteur d'états, même rendu, même fil de pré-calcul, mêmes comptes et même journal que la
fenêtre, sans fenêtre ni GPU) est exécuté et testé ; l'affichage réel en plein écran, la cadence
réelle et le taux d'états prolongés à l'écran sont **NOT RUN** : aucune fenêtre n'a été ouverte
par ce lot, aucune trame FF1 n'a encore été affichée sur un écran ni filmée par un téléphone.

Étiquettes : TEST (exécuté, vérifié par le code ou par un test cargo), SIMULATION (horloge de
présentation simulée, pas d'écran), CALCUL, NOT RUN, « non établi ». Toutes les durées ont été
mesurées sur le PC partagé (32 fils) **chargé** par d'autres travaux (charge relevée de 15 à
80 % selon le moment) : elles sont étiquetées « machine chargée ». **Après relecture adverse
(§10)** : le carrousel continu est devenu le défaut (`--single-pass` pour un seul tour) ; le
rendu est ≈ 10 fois plus lent qu'au lot L3 même à charge faible (cause non établie, PAS la
charge) ; le critère « 0 octet » est un contrôle de plomberie.

## 1. Critères de l'ADR (lot L5)

| Critère | Résultat | Nature |
|---|---|---|
| Auto-test hors écran : 0 octet d'écart sur 100 états | **Atteint** : codes 1 et 3, 3200 × 2000, 100 états chacun, 640 000 000 octets comparés un à un avec un rendu de référence direct de la bibliothèque, **0 octet d'écart**, 0 empreinte différente sur 100, et les 2 premiers états identiques au rendu unique `vq_fast::ff1::render_state` ; vrai avec le rendu sur 1 fil comme sur un pool de 8 fils (même empreinte de flux). **Contrôle de PLOMBERIE** (fil de pré-calcul, recyclage des tampons, pool) : la référence est le MÊME producteur et le MÊME rendu, elle ne peut détecter aucune erreur de ceux-ci (relecture adverse). Preuve indépendante : l'essai croisé (images de l'émetteur relues par le récepteur), désormais aussi test cargo `apps/desktop/tests/ff1_croise.rs` | TEST |
| Préparation d'un état < 66 ms au 99ᵉ centile (3200 × 2000, codes 1 et 3) | **Atteint avec le pool de 8 fils (défaut retenu)** : p99 55,8 ms (code 1) et 60,4 ms (code 3) sur un tour complet de 30 Mio non cadencé ; 47,5 et 60,3 ms cadencé en temps réel. **Non atteint** sur 1 fil (p99 156,5 à 174,3 ms) ni sur 4 fils (74,1 à 77,1 ms). Ces durées viennent d'un état dégradé du PC (rendu ≈ 10 fois plus lent qu'au lot L3 même à charge faible, cause non établie, §4.2) : critère et choix du nombre de fils à remesurer une fois la cause trouvée. Les 1 à 3 premiers états (construction des encodeurs RaptorQ de tous les chunks de la fenêtre) coûtent 450 à 730 ms : absorbés par l'amorçage (§3) | TEST, machine chargée |
| Plein écran, PC au repos, 60 s : ≤ 2 % d'états prolongés | **NOT RUN** (aucune fenêtre ouverte). Hors écran cadencé en temps réel (sans écran, sans VSync) : 0 état prolongé sur 387 (code 3), 517 (code 1) et 387 (code 3, tenue 6) avec 8 fils ; 6 sur 800 (0,75 %) sur 100 Mio à plusieurs fenêtres (changements de fenêtre, §4.3) | SIMULATION d'horloge ; NOT RUN à l'écran |

## 2. Ce qui est fait

### 2.1 Ligne de commande

`vorqalux-tx send FICHIER --profile fast [options]`. **P0 reste le défaut**, inchangé au bit
près : sans `--profile fast`, toute option du profil rapide est REFUSÉE (code 2, avant toute
préparation et toute fenêtre) ; une ligne de commande P0 valide avant ce lot se comporte comme
avant (tests existants inchangés et passants, §5). Options :

| Option | Défaut | Rôle |
|---|---|---|
| `--code 0..3` | 1 (R, 1/2) | 0 = S (1/3, repli), 2 (4/7, réservé), 3 = T (2/3, « 1 Mio/s ») |
| `--experimental-codes` | non | admet les codes 4 à 6 (refusés sinon, code 2) ; avertissement |
| `--hold 8\|6` | 8 | 6 = EXPÉRIMENTAL (aide et avertissement) ; toute autre valeur refusée |
| `--epsilon E` | 0,10 | réserve ε, `[0, 1]` |
| `--rho R` | 0 | rattrapage ρ, `[0, 0,5]` |
| `--window W` | auto | une fenêtre si C ≤ 128 chunks (précision du lot L4), sinon 64 |
| `--module M`, `--cell c` | 20, 2 | contrôlés par `Ff1Format::capacity_in` ; écran trop petit refusé |
| `--states N`, `--duration T` (= `--seconds T`) | - | arrêt après N états ou T secondes depuis la première présentation |
| `--loop` | oui (défaut) | carrousel continu (réparations neuves à chaque tour), arrêt par Échap, `--states` ou `--duration` ; option gardée pour les scripts |
| `--single-pass` | non | **un seul tour** (chaque chunk reçoit son quota `Q`), puis arrêt ; avertissement : un récepteur arrivé après la réserve ε d'un tour ne peut pas finir (ajout après relecture ; c'était le défaut) |
| `--initial-counter N` | hasard | compteur du bandeau tiré au hasard à chaque démarrage (ADR D1) ; fixé : émission reproductible |
| `--render-threads N` | 8 | pool `rayon` borné dédié (1 = rendu sur le fil de pré-calcul) |
| `--display N`, `--txlog F.jsonl`, `--txlog-max-mb N`, `--report F.json` | - | comme P0 ; journal au format FF1 (§2.4) |
| `--offscreen DOSSIER` | - | chemin hors écran (§2.5), avec `--screen LxH` (3200x2000), `--hz F` (120), `--store hashes\|raw`, `--max-raw-mb N` (1024), `--paced`, `--verify` |

Refus vérifiés par test (code 2, avant préparation, sans fenêtre) : code expérimental sans
l'option, code ≥ 7, tenue ≠ 6 et 8, ε ou ρ hors bornes, options de P0 sans effet en profil
rapide (`--scale`, `--slow`, `--lanes`, `--schedule`), options hors écran sans `--offscreen`,
`--display` avec `--offscreen`, `--duration` avec `--seconds`, `--store raw` sans `--states`
ou au-delà de `--max-raw-mb`, carrousel continu (défaut ou `--loop`) hors écran sans borne,
`--loop` avec `--single-pass`, `--verify` sans `--states`, écran
simulé trop petit pour le format (`1000x500` ; `--module 64` à 3200 × 2000). À l'écran, le format
est contrôlé contre la taille physique de l'écran choisi AVANT la création de la fenêtre, et un
écran dont le HDR est signalé actif est refusé.

### 2.2 Architecture (fichiers plats de `apps/desktop/src/`)

| Module | Rôle |
|---|---|
| `fast_args.rs` | options, refus, réglages résolus, format, fenêtre automatique, compteur aléatoire (sans dépendance : `RandomState`) |
| `fast_prod.rs` | `FastSource` (session → `Ff1StateProducer` + `Ff1Renderer`) et `FastPipeline` : fil de pré-calcul « au-dessus de la normale », file bornée, **deux états prêts d'avance** (`AHEAD = 2` : un dans la file, un dans la main du fil), tampons d'image recyclés |
| `fast_present.rs` | `Presenter` : tenue, prolongations, manqués estimés, une ligne `state` par état présenté ; commun aux deux chemins |
| `fast_log.rs` | journal `vorqalux-ff1-txlog-1` (fil d'écriture, file bornée, taille bornée) |
| `fast_gpu.rs` | `LumaPipeline` : deux textures `R8Uint` à la résolution native, shader de copie exacte |
| `fast_window.rs` | fil de présentation plein écran (priorité « la plus haute »), Fifo/VSync, latence 1 |
| `fast_offscreen.rs` | chemin hors écran, index, images brutes, vérification de référence |

Modifications de l'existant, sans changement de comportement de P0 : `main.rs` (option
`--profile`, options aplaties, aiguillage, bilans), `app.rs` (mode `Fast`, `start_fast` ; le
champ `Active::params` devient `Option`, `Some` pour P0), `win32.rs` (`SetThreadPriority`),
`Cargo.toml` (dépendances internes `vq-fast`, et `rayon` 1.12.0 / `sha2` 0.11.0 déjà épinglés
dans le workspace, aucune crate nouvelle dans `Cargo.lock`), `tests/cli.rs` (4 tests). Le
chemin P0 (`broadcast.rs`, `gpu.rs`, `offscreen.rs`, `txlog.rs`, interface graphique) n'est pas
modifié. L'interface graphique ne propose pas le profil rapide.

### 2.3 Chaîne d'affichage (écrite et compilée ; exécution à l'écran NOT RUN)

- Texture de luminance **à la résolution native** de l'écran (par exemple 3200 × 2000), échelle 1 :
  le shader lit le texel par `textureLoad` à la coordonnée entière du pixel (aucun
  échantillonneur, aucun filtrage, aucune mise à l'échelle) ; la fenêtre plein écran sans bordure
  doit mesurer exactement la taille physique de l'écran, sinon arrêt en erreur (protection contre
  la virtualisation DPI), et la trame FF1 a exactement cette taille.
- Conversion luma → valeur affichée **identique à `lab-tx`** pour ses conditions binaires
  (`research/lab/apps/lab-tx/src/gpu.rs`, `research/lab/docs/EMETTEUR.md` §3) : texture `R8Uint`, sortie
  `(v, v, v)/255` dans une cible **non sRGB** (`Bgra8Unorm`, sinon `Rgba8Unorm`), donc octet
  affiché = octet de la luma (code sRGB). Niveaux FF1 : 0 et 255 (cellules, pilotes, bandeaux,
  règles, marqueurs), fond 188 (comme lab-frame v2). Pas de MSAA, de mélange ni de dithering.
- **TEST (GPU sans fenêtre)** : une vraie image FF1 3200 × 2000 (code 1) écrite dans chacune des
  deux textures et rendue vers une cible hors écran `Bgra8Unorm` puis `Rgba8Unorm` ressort
  identique pixel pour pixel (R = V = B = luma, A = 255), adaptateur Intel UHD Graphics
  (`fast_gpu::tests`). Ce test ne mesure ni la chaîne d'échange, ni le compositeur, ni l'écran.
- **HDR non géré** : avec la « couleur avancée » active, Windows convertit l'image SDR et les
  niveaux affichés ne sont plus les octets émis. L'émetteur refuse un écran signalé HDR actif
  (QueryDisplayConfig) et avertit si la surface le signale ; HDR coupé exigé (non vérifiable
  quand l'API ne répond pas : avertissement « non vérifié » de P0).
- Présentation : Fifo (VSync), `desired_maximum_frame_latency = 1`, fil de présentation en
  priorité « la plus haute », fenêtre au premier plan après la chaîne d'échange (comme P0).
  Deux textures : l'état suivant est écrit dans la texture libre dès qu'il est prêt, pendant la
  tenue de l'état affiché, et la copie est soumise aussitôt (leçon de la séance 1 de `lab-tx`,
  §7 bis) ; au changement d'état, seul le groupe de liaison change. Tenue de 8 (ou 6)
  rafraîchissements ; état suivant non prêt : l'état courant est re-présenté (prolongé, jamais
  sauté) ; intervalle d'acquisition > 1,5 période : rafraîchissements manqués estimés (borne
  haute, wgpu n'expose pas les statistiques DXGI ; même limite que P0). Amorçage : les deux
  premiers états sont préparés (et le premier écrit dans la texture) avant la première
  présentation. Échap arrête ; ni pause ni gel en profil rapide.
- L'émetteur est un diffuseur : il ne reçoit rien et n'attend rien. La tenue n'est pas écrite
  dans le bandeau ; le récepteur la mesure par la pente des compteurs (lecture du code au lot L4,
  décision 3 de l'ADR).

### 2.4 Journal `--txlog` (format `vorqalux-ff1-txlog-1`)

Lignes `start` (identification de l'émission : fichier, SHA-256, manifeste, étiquette, format,
code, tenue, ε, W, compteur initial ; écran ; ancre d'horloge et heure UTC à l'écran),
`first_present` (VIDÉE sur disque dès son écriture, avec `unix_ms` à l'écran, comme `lab-tx`,
pour lancer la capture après le début réel), une ligne `state` par état RÉELLEMENT présenté,
écrite quand il quitte l'écran, et `end` (bilan). Ligne `state` : `seq` (rang), `counter`
(compteur du bandeau), `tour`, `window`, `hold`, `presents`, `underflow_presents`, `missed_est`,
`missed_at_boundary`, `refreshes_est`, `prolonged`, `prolonged_uncertain`, `truncated`,
`first_present`, `last_present`, `t_first_ns`, `t_last_ns`, `t_ready_ns`, `lead_ms`, `prep_ms`,
`symbols_ms`, `render_ms`, `upload_ms` (écran), composition des blocs, `sha256` (hors écran).
Exemple : `data/ff1_L5/txlog_extrait_paced_c3_t8.jsonl`.

Compatibilité avec `vqlab-txlog-1` : mêmes champs et même sens pour `seq`, `tour`, `hold`,
`presents`, `underflow_presents`, `missed_est`, `missed_at_boundary`, `refreshes_est`,
`prolonged`, `prolonged_uncertain`, `truncated`, `first_present`, `last_present`, `render_ms`,
`upload_ms`, et même ligne `first_present` vidée aussitôt. **Écarts** : `state` (numéro d'état de
condition) devient `counter` (compteur du bandeau) ; pas de `cond` ; instants en nanosecondes de
l'horloge `QueryPerformanceCounter` (`t_*_ns`) au lieu de ticks (`qpc_*`) ; pas de lignes
`present` par rafraîchissement ni de statistiques DXGI ; `vqlab txlog` ne lit donc pas ce journal
tel quel (un lecteur reste à écrire si l'on veut le même tableau).

### 2.5 Chemin hors écran

`--offscreen DOSSIER` exécute la même chaîne que la fenêtre (session, `FastSource`,
`FastPipeline`, `Presenter`, `Ff1TxLog`) sans fenêtre ni GPU, avec une horloge de présentation
simulée (période `1/hz` exacte). Non cadencé (défaut) : chaque état est attendu, aucune
prolongation n'est possible ; `--paced` : chaque présentation attend son instant réel, un état non
prêt à temps est re-présenté comme à l'écran (l'instant retenu est l'instant visé : le retard de
réveil du fil, granularité de l'ordonnanceur Windows, n'est pas compté comme rafraîchissement
manqué). Sorties : `states.jsonl` (rang, compteur, SHA-256 de l'image, durées, composition),
`states.raw` avec `--store raw` (images concaténées, L × H octets par état, borne
`--max-raw-mb`), `summary.json`, journal. `--verify` recalcule chaque état avec une NOUVELLE
session, un NOUVEAU producteur, une NOUVELLE géométrie et un `Ff1Renderer` séquentiel (sans
pré-calcul, ni pool, ni recyclage), plus `vq_fast::ff1::render_state` pour les deux premiers
états, et compte les octets d'écart.

## 3. Amorçage et premiers états

Les premiers états d'une fenêtre construisent les encodeurs RaptorQ de ses chunks (lecture du
record, vérification Merkle, `BlockEncoder::new`) : 30 Mio = 120 chunks dans une seule fenêtre,
touchés par les 2 ou 3 premiers états ; part « symboles » de 390 à 572 ms pour l'état le plus
lourd (TEST, machine chargée), contre 0,2 à 0,3 ms en médiane ensuite. À l'écran comme hors écran
cadencé, les deux premiers états sont préparés avant la première présentation : la fenêtre
plein écran peut donc rester noire ≈ 0,5 à 1 s avant la première image (ligne `first_present`
du journal). Après correction de l'amorçage hors écran (attente du deuxième état), 0 prolongation
au démarrage avec 8 fils.

## 4. Mesures hors écran (3200 × 2000, M = 20, c = 2, ε = 10 %, binaire `release`)

Toutes : TEST, machine chargée ; `data/ff1_L5/essais_hors_ecran.csv`.

### 4.1 Vérification (critère « 0 octet sur 100 états »)

| Essai | Code | Fils | États | Octets comparés | Écart | Empreintes ≠ | Rendu unique ≠ | Durée de la vérification |
|---|---|---|---|---|---|---|---|---|
| `verify_c1` | 1 | 1 | 100 | 640 000 000 | 0 | 0 / 100 | 0 / 2 | 26,3 s |
| `verify_c3` | 3 | 1 | 100 | 640 000 000 | 0 | 0 / 100 | 0 / 2 | 26,9 s |
| `verify_t8_c1` | 1 | 8 | 100 | 640 000 000 | 0 | 0 / 100 | 0 / 2 | - |
| `verify_t8_c3` | 3 | 8 | 100 | 640 000 000 | 0 | 0 / 100 | 0 / 2 | - |

Empreintes de flux identiques entre 1 et 8 fils pour un même code (`68f5f729…` code 1,
`06c8c856…` code 3) : le pool ne change pas les images.

### 4.2 Préparation d'un état, un tour complet de 30 Mio

Tour unique (fin `SinglePassDone`) : 517 états au code 1, 387 au code 3 (TEST ; CALCUL :
120 chunks × Q / symboles de données par état = 120 × 1 132 / 263 = 516,5 et
120 × 1 134 / 353 = 385,5, plus la fin de passage où il ne reste que quelques chunks à servir).

| Fils | Code | p50 | p90 | p99 | max | Cadencé : états prolongés |
|---|---|---|---|---|---|---|
| 1 | 1 | 133,3 – 140,2 | 144,9 – 152,6 | 156,5 – 163,7 | 541 – 713 | 512 / 517 |
| 1 | 3 | 134,1 – 144,4 | 145,2 – 156,9 | 163,2 – 174,3 | 543 – 727 | 383 / 387 |
| 4 | 1 | 47,7 | 58,5 | 74,1 | 609 | - |
| 4 | 3 | 47,1 – 47,4 | 51,4 – 57,5 | 74,8 – 77,1 | 448 – 549 | 0 / 387 |
| **8** | **1** | **29,8 – 31,2** | **34,2 – 35,0** | **47,5 – 55,8** | 475 – 493 | **0 / 517** |
| **8** | **3** | **29,6 – 31,4** | **35,2 – 42,6** | **60,3 – 60,4** | 451 – 515 | **0 / 387** |
| 8, tenue 6 | 3 | 30,4 | 35,2 | 55,2 | 470 | 0 / 387 |

(ms ; plage = essais non cadencé et cadencé.) Le même banc de rendu du lot L3
(`ff1_bench render`), relancé pendant la campagne, donne au code 1 sur 1 fil p50 144,8 ms
(12,4 ms au lot L3) et sur un pool de 8 fils p50 25,8 ms (`data/ff1_L5/ff1_bench_render_meme_charge.csv`,
charge 67 à 73 %). La première version de ce rapport en concluait que « l'écart avec le lot L3
vient de la charge de la machine » : **c'est contredit par la mesure** (relecture adverse). Le même
banc, code de rendu inchangé depuis le lot L3 (`crates/fast/src/ff1/render.rs` intact depuis le
commit du lot L3), relancé le 2026-12-04 à **13 à 27 % de charge** (relevé du banc), donne encore
sur 1 fil p50 **118,7 ms (code 0) et 122,7 ms (code 1)** contre 10,7 et 12,4 ms au lot L3 (≈ 10
fois), et sur le pool global 17,5 et 16,9 ms contre 2,1 et 2,3 ms
(`data/ff1_L5/ff1_bench_render_relecture.csv`, TEST, machine chargée). Le relecteur a trouvé le même
ordre à 22 à 30 % de charge (147,0 et 163,3 ms). **Cause non établie** (hypothèses : fréquence du
processeur, plan d'alimentation « Utilisation normale », chauffe, ordonnancement sur les cœurs
d'efficacité ; machine sur secteur) ; le lot L6 trouve le même rapport ≈ 12 sur la détection des
marqueurs, cause commune probable. Conséquences : le **défaut de 8 fils** et le respect du critère
de 66 ms reposent sur cet état dégradé ; à remesurer une fois la cause corrigée (`--render-threads
1` compris) ; un contrôle bloquant est ajouté à la procédure de la séance B (§0 : 400 états
cadencés hors écran, 0 état prolongé).

### 4.3 Fichier à plusieurs fenêtres (100 Mio = 400 chunks, W = 64, code 3, 800 états)

8 fils, cadencé : 6 états prolongés sur 800 (0,75 %), tous à un changement de fenêtre (rangs
186, 369-370, 553, 736-737 : l'état affiché attend l'état suivant, dont la préparation construit
les encodeurs de la nouvelle fenêtre, 234 à 290 ms) ; p99 de la préparation 64,2 ms. 1 fil :
795 / 800. Remède proposé (non réalisé, il touche `vq-sched`) : pré-construire les encodeurs de
la fenêtre suivante pendant les attentes du fil de pré-calcul. Sans effet pour la séance B
(30 Mio, une seule fenêtre).

## 5. Tests cargo (sans fenêtre)

`cargo test -p vorqalux-tx --offline` : 51 tests unitaires et 14 tests de commande réussis,
1 ignoré (diffusion plein écran réelle, préexistant). Nouveaux (17) :
- `fast_args` (6) : défauts conformes aux décisions de l'ADR, codes décidés / expérimentaux /
  inconnus, tenue et bornes numériques, options hors écran et bornes des images brutes, écran
  trop petit pour le format, liste des options données ;
- `fast_present` (3) : cadence exacte (tenue 8, 15 états/s), classement prolongé / incertain /
  coupé, quantiles ; `fast_prod` (1) : composition des blocs ; `fast_log` (1) : `start` écrite
  aussitôt, borne de taille, `end` toujours écrite ;
- `fast_gpu` (1) : image FF1 3200 × 2000 identique pixel pour pixel après texture et shader
  (GPU sans fenêtre, ignoré sans adaptateur DX12) ;
- `main` (1) : `send` sans `--profile` = P0 et aucune option rapide ; analyse de
  `--profile fast` et de ses options ; valeurs refusées par l'analyseur ;
- `tests/cli.rs` (4) : options rapides refusées sans `--profile fast` (code 2, avant
  préparation) et présentes dans l'aide avec les options P0 ; 17 combinaisons invalides refusées
  avant préparation ; **déterminisme** (même fichier, même compteur initial → mêmes empreintes,
  autre compteur → empreintes toutes différentes), vérification octet par octet contre la
  référence (1920 × 1080, code 3, 10 états), journal (compteur du bandeau = compteur initial +
  rang, tenue 8) ; tour unique qui s'arrête de lui-même, tenue 6 et code expérimental 4 admis
  avec avertissement, cadencé.

Workspace : voir §8 (validation finale).

## 6. Ce qui n'est pas fait, limites, écarts

- **NOT RUN** : affichage réel en plein écran, cadence réelle, part d'états prolongés à l'écran,
  entrée en plein écran (première image), comportement du compositeur, HDR réel ; aucune
  fenêtre n'a été ouverte. Le code du chemin fenêtre est compilé et vérifié par clippy, pas
  exécuté.
- Aucune trame FF1 filmée : la lisibilité de l'image produite par ce chemin est établie
  seulement par la boucle idéale et les tests du lot L3 sur la MÊME bibliothèque de rendu, et ici
  par l'égalité octet pour octet avec le rendu de référence ; à l'écran, non établie.
- Fichiers à plusieurs fenêtres : prolongations aux changements de fenêtre (§4.3).
- Pas d'option `--lead-in` (amorce) ni de lignes `present` par rafraîchissement dans le journal ;
  pas de lecteur `vqlab txlog` pour ce format.
- L'interface graphique ne propose pas le profil rapide ; pas d'auto-test à l'écran (capture GDI)
  pour FF1.
- **Pas de reprise du carrousel** (relecture adverse) : l'émetteur ne sauvegarde ni ne restaure
  l'état de `FastCarousel` (`Ff1StateProducer::save_state` / `restore_state` ne sont exercés qu'en
  simulation, lot L4). Relancé, il repart du tour 0 avec les symboles sources : un récepteur déjà
  avancé (par exemple 95 % d'une fenêtre unique de 30 Mio) ne reçoit presque que des doublons
  pendant l'essentiel d'un tour (≈ 22 s au réglage T). Option `--resume-state` non réalisée ; si
  elle l'est, ajouter l'étiquette du manifeste à l'empreinte de `FastCarousel` (aujourd'hui des
  tailles seulement) pour refuser l'état d'un autre fichier de même taille.
- Incident de procédure : un `sed -i` a été lancé une fois, par erreur, sur un fichier NOUVEAU du
  lot (`apps/desktop/src/fast_present.rs`, LF) pour ajouter un argument dans deux tests ; la
  modification était celle voulue, le fichier est resté en LF, la copie `.bak` créée a été
  supprimée ; aucun fichier existant du dépôt n'a été touché par `sed`.

## 7. Commandes pour l'essai à l'écran (orchestrateur, avec l'utilisateur)

Préalables : écran A (3200 × 2000, 120 Hz), **HDR coupé**, PC au repos (aucun autre lot),
binaire `release` : `cargo build --release -p vorqalux-tx --offline` puis
`D:/dev/VORQALUX/.target/main/release/vorqalux-tx.exe` (copie du lot :
`D:/dev/VORQALUX/work/ff1/L46/L5/bin/vorqalux-tx-L5.exe`). Fichiers de 30 Mio : par exemple
`D:/dev/VORQALUX/work/ff1/L46/L5/in/f30m.bin` (pseudo-aléatoire, SHA-256 affiché à la
préparation).

1. Inventaire : `vorqalux-tx displays` → index `N` de l'écran A ; vérifier
   **3200×2000 px physiques, 120 Hz, HDR actif non**, échelle Windows sans importance (la
   fenêtre est contrôlée en pixels physiques).
2. Répétition hors écran du même fichier (aucune fenêtre) :
   `vorqalux-tx send f30m.bin --profile fast --code 3 --offscreen D:/…/repet --states 100 --store raw --verify --initial-counter 1`
   puis supprimer `repet/states.raw` (640 Mo).
3. **Critère L5 « ≤ 2 % d'états prolongés », 60 s** (PC au repos) :
   `vorqalux-tx send f30m.bin --profile fast --code 3 --loop --duration 60 --display N --txlog tx60.jsonl --report tx60.json`
   Lire dans le bilan « part d'états prolongés » (états complets prolongés / états complets),
   « états/s mesurés », les avertissements, et dans `tx60.json` `window.presents`. Recommencer
   avec `--render-threads 1` pour trancher le nombre de fils au repos.
4. **Séance B** (rafale de ≈ 31 s filmée à 30 i/s en 3840 × 2160) : réglage T, une fenêtre,
   carrousel continu pour que des réparations neuves suivent le premier tour :
   `vorqalux-tx send f30m.bin --profile fast --code 3 --loop --duration 40 --display N --txlog seanceB_tx.jsonl --report seanceB_tx.json`
   Lancer la capture après la ligne `"type":"first_present"` du journal (vidée aussitôt) plus une
   marge (≥ 0,5 s, comme `lab-run.sh`). Durée d'un tour : 387 états = 25,8 s à 15,000 états/s,
   26,7 s à 14,475 états/s (CALCUL) ; au code 1 (R), un tour = 517 états = 34,5 à 35,7 s, plus
   long qu'une rafale de 31 s (même conclusion qu'au lot L4).
5. Facultatif, EXPÉRIMENTAL : `--hold 6` (20 états/s) ; `--code 4 --experimental-codes` (le
   récepteur hors ligne exige la même option).

## 8. Validation

- `cargo fmt -p vorqalux-tx -- --check` : propre (seule crate modifiée ; tous ses fichiers sont
  en LF). `git diff --stat` et `git diff --stat --ignore-cr-at-eol` concordent.
- `cargo clippy --workspace --all-targets --offline -- -D warnings` : propre (TEST).
- `cargo test -p vorqalux-tx --offline` : 51 + 14 réussis, 0 échec, 1 ignoré (préexistant).
- `cargo test --workspace --offline --no-fail-fast` (lancé pendant que le lot L6 modifiait
  `apps/cli` en parallèle, machine chargée) : **661 réussis, 2 échecs, 17 ignorés** (référence
  avant le workflow 621 / 0 / 17 ; après le lot L4 636 / 0 / 17 ; + 17 tests de ce lot). Les deux
  échecs sont hors du lot L5 : `apps/cli` `capture::tests::inconsistent_meta_is_an_error`
  (module en cours d'écriture par le lot L6) et `apps/cli/tests/analyze_trace.rs`
  `long_trace_analysis_is_not_quadratic` (seuil de durée de 30 s dépassé : 35,4 s sous la charge
  de la machine ; test préexistant, aucun fichier qu'il exerce n'est touché par ce lot).
- Binaire mesuré : `release` construit depuis l'arbre final (pool de 8 fils par défaut) pour
  `verify_t8_*` ; les autres essais avec des binaires intermédiaires qui ne diffèrent que par le
  défaut de `--render-threads` (enregistré dans chaque bilan) et, pour les essais cadencés
  antérieurs, par l'amorçage hors écran (essais refaits : seuls les essais cadencés refaits sont
  dans le CSV).
- Confidentialité : aucune adresse, aucun compte, aucune clé, aucun numéro de série, aucun
  chemin d'utilisateur dans les fichiers ajoutés ; aucune image ; pièces < 6 Ko chacune.

## 9. Texte proposé pour l'ADR 0012 (« Précisions du lot L5 »)

(Texte HISTORIQUE proposé avant la relecture adverse ; l'ADR porte le texte corrigé : carrousel
continu par défaut, critère « 0 octet » qualifié de contrôle de plomberie, lenteur du rendu non
attribuée à la charge, absence de reprise du carrousel.)

> ## Précisions du lot L5 (2026-12-03)
>
> Ajout du lot L5 (émetteur `vorqalux-tx send --profile fast`) ; les décisions ci-dessus ne sont
> pas réécrites. Preuves : `research/reports/FF1_L5_emetteur.md` et `research/reports/data/ff1_L5/`.
> Aucune trame FF1 n'a été affichée à l'écran ni filmée : l'affichage réel, la cadence réelle et
> le taux d'états prolongés sont NOT RUN.
>
> | Point de l'ADR | Précision ou contradiction | Preuve |
> |---|---|---|
> | Vue d'ensemble : « wgpu (chemin exact existant), tenue 8 » | Le chemin P0 (canevas 416 × 224 agrandi) ne convient pas : chemin séparé, texture `R8Uint` à la résolution native de l'écran, échelle 1, shader de copie exacte, cible non sRGB (conversion identique à `lab-tx`), deux textures (l'état suivant écrit pendant la tenue de l'affiché) ; P0 inchangé. HDR non géré : écran signalé HDR actif refusé | rapport §2.3 ; test GPU sans fenêtre (image FF1 3200 × 2000 identique pixel pour pixel) |
> | L5 : « rendu R8 sur fil de pré-calcul » ; précision L3 : « deux états préparés d'avance », « fil dédié ou pool borné » | Fil de pré-calcul « au-dessus de la normale », deux états prêts d'avance ; rendu sur un **pool borné de 8 fils par défaut** : sur le PC partagé chargé, le fil unique (p50 133 à 145 ms) prolonge presque tous les états, 8 fils tiennent p99 47,5 à 60,4 ms ; contredit le classement du lot L3 (fil unique le plus régulier), obtenu sous une autre charge : à remesurer au repos (`--render-threads 1`) | rapport §4.2 (TEST, machine chargée) |
> | L5 : « préparation d'un état < 66 ms au 99ᵉ centile » | Atteint à 3200 × 2000, codes 1 et 3, avec 8 fils (p99 ≤ 60,4 ms) ; non atteint avec 1 ou 4 fils sous la charge du moment. Les premiers états d'une fenêtre (encodeurs RaptorQ) coûtent 450 à 730 ms : absorbés par l'amorçage (deux états préparés avant la première image) ; aux changements de fenêtre (fichiers > 32 Mio), 0,75 % d'états prolongés hors écran cadencé, remède : pré-construire les encodeurs de la fenêtre suivante | rapport §3, §4.3 |
> | L5 : « auto-test hors écran 0 octet d'écart sur 100 états » | Atteint : codes 1 et 3, 2 × 640 000 000 octets, contre un rendu de référence direct (nouvelle session, nouveau producteur, nouvelle géométrie, rendu séquentiel ; `render_state` pour 2 états), sur 1 et sur 8 fils | rapport §4.1 (TEST) |
> | L5 : « ≤ 2 % d'états prolongés, plein écran, PC au repos, 60 s » | NOT RUN (aucune fenêtre ouverte) ; hors écran cadencé : 0 / 387 et 0 / 517 avec 8 fils | rapport §1, §7 (commande exacte) |
> | Décision 3 : tenue 6 paramètre expérimental | `--hold 6` (aide et avertissement « EXPÉRIMENTALE ») ; toute autre tenue refusée ; la tenue n'est pas écrite dans le bandeau | rapport §2.1 |
> | Décision 1 : codes 4 à 6 par option de labo de l'émetteur | `--experimental-codes` ; sans elle, code 2 de sortie avant toute préparation | test `fast_invalid_combinations_are_refused_before_preparation` |
> | D1 : compteur initial tiré au hasard à chaque démarrage | Fait (graine aléatoire du processus) ; `--initial-counter` le fixe (émission reproductible : mêmes empreintes d'états) | test `fast_offscreen_is_deterministic_and_matches_the_reference_render` |
> | L5 : « journal `--txlog` par état » | Format `vorqalux-ff1-txlog-1` : `start`, `first_present` vidée aussitôt, une ligne `state` par état réellement présenté (champs de `vqlab-txlog-1`, `counter` au lieu de `state`, instants en ns), `end` | rapport §2.4 |
> | Émission bornée (précision L4) | Sans `--loop`, l'émetteur fait UN tour (chaque chunk reçoit `Q` symboles) puis s'arrête ; `--loop` : carrousel continu ; `--states`, `--duration` bornent l'émission | rapport §2.1 |

## 10. Relecture adverse : ce qui a changé (2026-12-04)

Constats revérifiés par le correcteur ; tous fondés.

- **Défaut d'émission (code)** : le défaut était UN tour puis arrêt, alors que `FastConfig::max_tours`
  documente `None` comme « cas du produit » et que, l'émetteur ne sachant pas quand la caméra
  démarre (protocole unidirectionnel), un récepteur arrivé ≈ 3 s en retard ne finit jamais un tour
  unique, même sans perte (SIMULATION revérifiée : code 3, 30 Mio, arrivée à l'état 30 → PASS, 40
  → INCOMPLETE ; code 1 : 40 → PASS, 60 → INCOMPLETE). Désormais **carrousel continu par défaut** ;
  `--single-pass` (avertissement) pour un tour ; `--loop` accepté ; hors écran, le carrousel continu
  exige `--states` ou `--duration`. Tests de commande et unitaires mis à jour (défaut sans option :
  `max_tours = None`).
- **Critère « 0 octet »** : qualifié de contrôle de PLOMBERIE (même producteur, même rendu) ; la
  preuve indépendante (images de l'émetteur relues par le récepteur) est maintenant un test cargo,
  `apps/desktop/tests/ff1_croise.rs` (vrai binaire hors écran, carrousel continu par défaut,
  caméra synthétique arrivée 0,5 s après la première image, `fast-decode --expect-sha256` : PASS,
  TEST sur canal SIMULÉ).
- **Lenteur du rendu** (§4.2) : « l'écart vient de la charge » retiré ; le banc du lot L3, code
  inchangé, donne ≈ 10 fois L3 à 13–27 % de charge ; cause non établie ; défaut de 8 fils et
  critère de 66 ms à remesurer ; contrôle bloquant ajouté à la procédure de la séance B (essai :
  1 puis 0 état prolongé sur 400, p99 41,3 et 36,1 ms, machine chargée, horloge simulée).
- **Reprise** (§6) : l'émetteur ne reprend pas son carrousel ; conséquence écrite.
- **Fichiers temporaires des tests** : les tests du profil rapide de `tests/cli.rs` écrivent sous
  `CARGO_TARGET_TMPDIR` (D:) avec un garde qui supprime même en cas d'échec ; les tests P0
  préexistants ne sont pas modifiés.
- Le texte proposé pour l'ADR (§9) est gardé pour l'historique ; l'ADR porte le texte corrigé.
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
