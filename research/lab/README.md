# VORQALUX Optical Lab

Module indépendant de caractérisation expérimentale du couple **écran → caméra**, sans RaptorQ ni
stockage : séquences pseudo-aléatoires reproductibles, taux d'erreur, densité maximale de cellules,
niveaux photométriques discernables, réponse en contraste et en temps, et débits distingués
(brut affiché, brut reçu correct, information, corrigé, nouveaux/doublons, utile final). Le même
jeu de captures se rejoue avec n'importe quel démodulateur et n'importe quels paramètres.

Le labo est **strictement unidirectionnel** : l'émetteur affiche une campagne déterministe,
l'identité de chaque image (condition, état) est écrite dans l'image, et l'analyse recalcule la
vérité terrain à partir du seul fichier de campagne. Aucun canal de retour n'est supposé ; le
pilotage par adb et les journaux de l'émetteur ne sont qu'un banc de mesure.

> État au 2026-12-02 : chaîne complète validée en **simulation** et par allers-retours sans
> canal. **Aucune mesure physique n'a encore été faite par le labo.**

## Organisation

| Chemin | Rôle |
|---|---|
| `Cargo.toml` | workspace cargo séparé (membres `crates/*`, `apps/*`), son propre `Cargo.lock` |
| `crates/vq-lab-core` | campagnes, générateur, rendu lab-frame, jeux de captures, front-end géométrique, égalisation, modulations de référence, mode codé, métriques, simulation |
| `apps/vqlab` | outil en ligne de commande |
| `apps/lab-tx` | émetteur plein écran Windows (lot séparé) |
| `android/` | application de capture brute (lot séparé, `docs/CAPTURE_ANDROID.md`) |
| `docs/FORMAT.md` | formats normatifs : campagne, générateur et vecteurs (générateur et rendu), lab-frame v2, mode codé (plages codées séparément comprises), jeu de captures, analyse |
| `docs/METRIQUES.md` | définition exacte de chaque métrique et de chaque colonne (intervalles par blocs, par grappes, par états ; `vqlab codes` ; verdict multi-récepteurs) et de ses limites |
| `docs/MODULATIONS.md` | modulations Haar P0 / P1, témoin `binary_mix`, rejeu multirésolution, règles d'équité et règle multi-récepteurs §6.1 (amendements 1 à 5), comparaisons en SIMULATION |
| `docs/CODES.md` | évaluation hors ligne des codes souples (`vqlab codes`, `vqlab codes-bench`) ; exigences pour le futur transport (§9) |
| `docs/PLAN_EXPERIENCES.md`, `docs/PROCEDURE.md` | plan et marche à suivre des séances (séance A de l'ADR 0012 en tête, puis séance 1 ; mesures physiques), répétitions en SIMULATION |
| `docs/RESONANCE.md`, `docs/EMETTEUR.md`, `docs/CAPTURE_ANDROID.md` | cadences caméra / écran, émetteur `lab-tx`, application de capture |
| `docs/SEANCE_G.md` | séance G : émission continue FF1-H (`tools/seanceG/emission.py`), cadrage sur le signal, prises `ff1h`, conduite `tools/seanceG/conduite_G.sh`, plan `campaigns/seanceG/plan_G.tsv` |
| `campaigns/` | campagnes d'exemple ; `campaigns/seance1/` : campagnes et plan de la séance 1, générés par `tools/seance1/gen_campaigns.py` |
| `tools/` | `lab-run.sh` (une étape de séance : capture ou simulation, analyse, rejeux, codes, critères, déchargement `--offload` ; capturer d'abord `--defer-pull`, rapatrier ensuite `--finish`, état `--status`), `lab-lib.sh` (téléphone par adb, commandes vérifiées, attente de l'émetteur), `pull-capture.sh` et `bench-pull.sh` (rapatriement vérifié, mesure des méthodes), `test_seance.py` et `fakephone/` (tests sans téléphone : faux `adb`), `seance1/*.py` (génération, critères, bilan, verdicts multi-récepteurs `multirecepteurs.py`), `remote/` (machine de calcul : déchargement vérifié des captures brutes, codes à distance, rapatriement, build et équivalence de `vqlab` distant ; `vqremote.sh`, `vqremote.py`, `compare_runs.py`), `resonance/` |

Dépendances internes autorisées : `crates/phy` (ArUco, détection, homographie, sRGB),
`crates/wire` (Reed-Solomon, CRC32C), `crates/sim` (canal optique simulé). Jamais
`fountain`, `rx`, `sched`. Dépendances externes épinglées (`=x.y.z`) et déjà présentes dans le
cache local : serde, serde_json, png, rayon, thiserror, clap (MIT OR Apache-2.0).

## Construire et tester

```sh
source tools/env.sh && export CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/lab
cd research/lab
cargo test --workspace --offline
cargo clippy --workspace --all-targets --offline -- -D warnings
cargo fmt -p vq-lab-core -p vqlab -p lab-tx -- --check   # jamais `cargo fmt --all` (fins de ligne mixtes)
cargo build --offline --release -p vqlab     # → D:/dev/VORQALUX/.target/lab/release/vqlab.exe
python -I -X utf8 tools/seance1/test_multirecepteurs.py   # verdicts multi-récepteurs, campagne dédiée
python -I -m unittest discover -s tools/resonance -p "test_*.py"
python -I tools/seance1/gen_campaigns.py --check          # campagnes et plan à jour
python -I -B -X utf8 tools/remote/test_offload.py          # déchargement vérifié, pannes, contrôles tolérants (sans réseau)
python -I -B -X utf8 tools/test_seance.py                  # capturer d'abord / --finish, pannes du téléphone (faux adb, sans téléphone)
```

## Outil `vqlab`

```sh
vqlab vectors                                   # vecteurs de test du générateur (FORMAT.md §2.1)
vqlab validate campaigns/caracterisation_v1.json [--screen 1920x1080 --refresh 74.973]
vqlab render campaigns/exemple_minimal.json --screen 3200x2000 --out png/ [--cond 3 --state 0 --count 4] [--gray]
vqlab bench-render campaigns/bench_rendu.json --screen 3200x2000 --refresh 120 --states 60 --format bgra [--threads 8]
vqlab simulate campaigns/exemple_minimal.json --out sim/ --screen 1280x800 --refresh 60 \
      --channel typical [--sensor 1920x1080 --fps 30 --exposure-ms 8 --readout-ms 20 --frames 140 --start-refresh 0]
vqlab analyze <jeu de captures> --campaign <campagne> --out res/ [--screen LxH] [--refresh Hz] \
      [--align pilots|truth|none] [--eq local|global|ramp] [--purity 0.95] [--window 0] \
      [--decoder étiquette=nom ...] [--first N --frames N] [--txlog tx_log.jsonl] [--exclude-off-target]
vqlab downscale <jeu> --out jeu_x2/ --factor 2 [--sigma 0.8 --noise 1.0 --tone srgb]    # MODULATIONS.md §5
vqlab multires <jeu> --campaign … --out mr/ [--factors 1,1.5,2,3,4]   # rejeu réduit, NON VALIDÉ au-delà de ÷1,5
vqlab codes <jeu> --campaign … --out res_codes/ [--interleave aucun,etat] [--batch 3] \
      [--select-from autre/best.json]                        # codes souples hors ligne (CODES.md §3)
vqlab codes-bench --out bench/ --seed 2                      # banc SYNTHÉTIQUE des mêmes codes (CODES.md §4)
```

Séance 1 (PLAN_EXPERIENCES.md, PROCEDURE.md) : `tools/lab-run.sh --step <étape> [--rep N]
[--codes] [--simulate] [--offload | --drop-raw]` enchaîne une étape (capture ou simulation,
analyse, rejeux réduits, codes, critères de validité, puis, avec `--offload`, déchargement vérifié
du brut vers la machine de calcul : mode B, défaut de la séance ; `--drop-raw` = mode A, brut
détruit, sur décision explicite ; répétition N ≥ 2 d'une étape multi-récepteurs : variante à
graine distincte `campaigns/seance1/repetitions/`) ; `python -I -X utf8
tools/seance1/multirecepteurs.py <séance>` rend les verdicts multi-récepteurs de MODULATIONS.md
§6.1 (RS dur et codes souples, répétitions cumulées, R complet exigé, amendement 5) ;
`bilan.py`, `check_run.py`, `predict_temps.py` : PLAN_EXPERIENCES.md.

Capturer d'abord, rapatrier ensuite (séance A de l'ADR 0012 et séances suivantes, PROCEDURE.md
§A) : `tools/lab-run.sh --step <étape> --play --defer-pull [--reserve-for E1,E2,…]` s'arrête dès
la rafale enregistrée sur le téléphone (place et plafond du téléphone vérifiés, HDR et index de
l'écran lus dans `lab-tx displays`, téléphone joignable, déverrouillé, application au premier
plan, émetteur contrôlé par son journal) ; `tools/lab-run.sh --finish <étape|séance> [--offload]
[--codes]`, sans l'utilisateur, rapatrie avec vérification des tailles et SHA-256, supprime le jeu
du téléphone seulement après vérification (suppression contrôlée), analyse et contrôle, dans
l'ordre de capture, reprise sûre après interruption ; `--status` dit où en est chaque étape.
Toute rafale envoyée est consignée AVANT la commande CAPTURE (`run.json`, `finish.json`,
`PULL_PENDING`) : une capture dont la fin n'a pas été constatée (adb hors ligne jusqu'au délai,
téléphone verrouillé, interruption) est « À VÉRIFIER » et `--finish` lit le téléphone (jeu
complet : rapatrié ; partiel : code 26, `--discard` ou `--accept-partial` ; absent : étape
close) ; une étape abandonnée (`--discard`) n'est plus jamais reprise.

Machine de calcul (mode B, PROCEDURE.md §0, §4, §7, §9 ; destination dans `session.env` ou
l'environnement : `OFFLOAD_SSH`, `OFFLOAD_DIR`, `OFFLOAD_LAB`, `OFFLOAD_TOOLCHAIN`… ; aucune
valeur privée dans le dépôt) :

```sh
tools/remote/vqremote.sh build | check-build      # sources suivies → vqlab release distant (hors ligne) ; build.json
tools/remote/vqremote.sh offload <étape|séance> [--keep-raw] [--include-failed] [--verify] [--replace]
                                                  # copie, taille + SHA-256 des deux côtés, offload.json, PUIS suppression locale du brut ;
                                                  # jamais d'écrasement silencieux (--replace : décision explicite, ancienne copie gardée à côté) ;
                                                  # séance : bilan par étape, code 8 si un brut reste en local sans copie vérifiée
tools/remote/vqremote.sh verify <étape|séance>    # RELIT les SHA-256 de la copie distante (avant toute décision de nettoyage)
tools/remote/vqremote.sh codes <étape|séance>     # vqlab codes distant, options de lab-run.sh --codes, → <étape>/codes/ (+ remote.json)
tools/remote/vqremote.sh fetch-raw <étape> [--replace]  # rapatrie le brut (SHA-256 vérifié) pour rejouer un autre décodeur
tools/remote/vqremote.sh equiv <étape>            # analyze + codes distants comparés au local, champ par champ
tools/remote/vqremote.sh status <étape|séance>    # brut local / déchargé, codes locaux / distants
python -I -B -X utf8 tools/remote/compare_runs.py <A> <B> [--rel-tol R]   # comparaison de deux sorties vqlab
```

`validate` affiche par condition la grille, les pilotes, le nombre d'états, la cadence, le débit
brut affiché et l'instant de début dans le tour de campagne (pour viser une condition en
simulation avec `--start-refresh`). `simulate` écrit un jeu au format du contrat (luma seule) plus
`truth_sim.jsonl` (hors contrat) ; canaux `ideal`, `typical`, `harsh`, `handheld` de `vq-sim` ou
fichier JSON de `ChannelParams`.

## API pour les lots suivants

- **Modulations (Haar P0, Haar récursif P1…)** : implémenter
  `vq_lab_core::modulation::DataModulation` et l'enregistrer dans un `ModulationRegistry`
  (FORMAT.md §5.5). Le front-end, les pilotes, l'égalisation (`equalize::Equalizer`), le mode
  codé et toutes les métriques sont partagés à l'identique avec `binary` et `pam` : la
  comparaison se fait sur exactement les mêmes images et les mêmes cellules. Un démodulateur
  alternatif se choisit au rejeu par `--decoder étiquette=nom` (ou
  `AnalyzeOptions::decoders`). Le test `tests/simulate.rs` montre un greffon minimal. Une
  modulation peut déclarer des classes de symboles (`symbol_classes`, métriques par classe dans
  `stages.csv`) et des plages codées séparément (`coding_segments` : en mode codé, aucun bloc ne
  chevauche deux plages ; une seule plage par défaut, plan inchangé).
- **Témoin multirésolution non ondelette** : `binary_mix` (`mixed.rs`), binaire à cellules de 2
  à 5 tailles entrelacées dans la même image, une classe (et une plage codée) par taille,
  décodeurs `binary_mix_sK` (classes grossières seules) et `binary_mix_dd` (seuils adaptés) ;
  paramètres, règle d'équité écrite avant tout résultat (et ses amendements : intervalles par
  grappes d'états, paire à excursion appariée, intervalle conservateur par états avec analyse de
  puissance et campagne dédiée `seance1/multirecepteurs_ecran*.json`, verdict à codes souples,
  complétude des résolutions, dominance sans écart de valeur contraire, saturation, puissance à
  80 % et répétitions à graine distincte) et
  confrontation en simulation à P1 : `docs/MODULATIONS.md` §1.5, §6.1, §8.7, §8.8 ; verdicts par
  `tools/seance1/multirecepteurs.py` (tests : `python -I -X utf8
  research/lab/tools/seance1/test_multirecepteurs.py`). Intervalle conservateur partagé :
  `analyze::states_wilson95` (colonnes `m_eff`, `verified_fraction_states_ci95_*`).
- **Émetteur** : `render::FrameRenderer::new(&campagne, &registre, L, H, f)` puis, pour le
  rafraîchissement `k` depuis le début, `at_refresh(k) → (condition, état)` et
  `render_with(cond, état, PixelFormat::Bgra8, &mut tampon, &mut scratch)`. Le rendu est en
  deux étages réutilisables séparément : `cell_plane_into` (plan de cellules, parallélisable
  d'avance sur des fils de travail) et `compose_plane` (image finale). Tous les appels sont
  `&self` et déterministes.
- **Capture** : `capture::CaptureSet` (lecture) et `capture::CaptureWriter` (écriture) du contrat
  `vqlab-capture-1` (FORMAT.md §7).
- **Analyse** : `analyze::Analyzer::process(…)` image par image, ou `analyze::analyze_capture`
  sur un jeu ; `output::write_report` écrit JSON, CSV et résumé.

## Vérifications exécutées (2026-12-02)

Toutes les commandes depuis `research/lab/` avec l'environnement ci-dessus.

| Commande | Résultat |
|---|---|
| `cargo test --workspace` (après les corrections de relecture) | 82 tests, 0 échec : `vq-lab-core` 46 unitaires + 1 vecteurs dorés + 3 Haar + 8 allers-retours + 4 simulations ; `lab-tx` 17 + 3 |
| `cargo test --workspace --offline` (2026-12-03, témoin `binary_mix` et plages codées compris) | 108 tests, 0 échec : `vq-lab-core` 67 unitaires (dont `mixed::tests` 6, `coded::tests` 2) + 2 codes + 1 vecteurs dorés (inchangés) + 3 Haar + 3 témoin (`tests/mixed.rs`) + 8 allers-retours + 4 simulations ; `lab-tx` 17 + 3 |
| Témoin `binary_mix` sans canal (TEST) | 0 erreur dans chaque classe (5 géométries, recalage aveugle et assisté), blocs codés par classe sans chevauchement, `binary_mix_sK` = exactement les blocs des classes gardées ; `lab-tx verify` hors écran : identique octet pour octet sur 3 adaptateurs |
| `python -I -m unittest discover -s tools/resonance -p "test_*.py"` | 12 tests, 0 échec |
| `./gradlew --offline testDebugUnitTest assembleDebug lint` (`android/`) | 27 tests JVM, 0 échec ; lint 0 erreur, 2 avertissements ; APK 3 284 479 octets, SHA-256 `ffa48d4c…35cf9572` |
| `cargo clippy … -D warnings`, `cargo fmt … --check` | propres |
| `cargo test --workspace --offline` (2026-12-03, verdict multi-récepteurs : intervalle par états, `codes_states.csv`) | 119 tests, 0 échec (117 avant ; ajoutés : `analyze::tests::states_interval_is_conservative_and_cumulates_exactly`, `tests/codes.rs::binary_mix_coded_classes_and_per_state_rows` ; renforcé : `coded_mode_measures_unique_verified_bytes`) |
| `python -I -X utf8 tools/seance1/test_multirecepteurs.py` | 19 tests, 0 échec (données SYNTHÉTIQUES : 6 états tout ou rien non significatifs, 24 significatifs, cumul des répétitions, validation croisée des codes, paramètres de la campagne dédiée) |
| Campagne dédiée `seance1/multirecepteurs_ecranA.json` (SIMULATION, MODULATIONS.md §8.8 ; PROCEDURE.md §8.2) | 9 étapes simulées (A-m1 et A-m3 répétées), toutes ALERTE pour pertes simulées, aucune ÉCHEC ; rendu hors écran 65,2 à 346,6 états/s en 3200 × 2000 (TEST) |
| Troisième relecture (2026-12-03, amendement 5 de MODULATIONS.md §6.1) | `test_multirecepteurs.py` : 33 tests, 0 échec (14 ajoutés : taille sautée ou en ÉCHEC → « incomplet », R réduit par `probe.json`, domination démentie par les valeurs, binaire simple nommé, saturation, dossier fourni deux fois, émission absente d'une répétition, capture refaite qui s'ajoute, numéro de répétition par le nom, codes absents à une résolution, codes hors préfixe, calibration sur symboles, variantes de répétition) ; `cargo test` 119 tests (code Rust inchangé) ; `gen_campaigns.py --check` à jour ; `vqlab validate` 92 campagnes dont 68 variantes de répétition ; secondes répétitions A-m1, A-m3 resimulées avec la variante r02 (SIMULATION, §8.8 version 2) ; rendu hors écran 70,5 à 351,4 états/s en 3200 × 2000 (TEST) |
| `python -I -B -X utf8 tools/remote/test_offload.py` (2026-12-03, mode B : déchargement vérifié) | 26 tests, 0 échec, sans réseau (destination locale ; pannes injectées : machine injoignable, transfert interrompu, copie altérée, espace insuffisant, émetteur en cours, étape en ÉCHEC ; contrôles tolérants de `check_run.py`, `bilan.py`, `multirecepteurs.py` ; comparaison `compare_runs.py`) ; `test_multirecepteurs.py` 33 tests, `test_resonance` 12 tests, `gen_campaigns.py --check` à jour ; code Rust inchangé |
| Relecture adverse du mode B (2026-12-03, PROCEDURE.md §8.3) | `test_offload.py` : 37 tests, 0 échec (11 ajoutés, 1 modifié ; les 12 échouaient avant correctif) : brut rapatrié puis modifié jamais renvoyé à la place de l'original vérifié, destination = source (chemin, jonction) refusée, même nom de séance ailleurs sans écrasement, brut tronqué refusé avant copie, bilan et code 8 d'une séance, guillemets de `session.env`, erreur d'entrée-sortie → code 6, verrou d'étape (code 13), fichier final apparu pendant le transfert jamais écrasé, `fetch-raw` sans écrasement local ; mêmes cas répétés en TEST réel vers la machine de calcul (captures SIMULÉES) |
| Mode B sur la machine de calcul (2026-12-03, PROCEDURE.md §8.3) | TEST : `vqlab` construit à distance hors ligne (44,7 s, 2 fils, `nice 19`) ; déchargement d'une rafale de 2,89 Gio 41,7 s de bout en bout (copie 77 à 123 Mio/s), rapatriement 24,9 à 37,3 s, identique octet pour octet ; transfert tué, octet distant altéré, machine injoignable : brut local intact, erreur dite (codes 6, 5, 3) ; équivalence Windows / Linux sur A-m6 simulée : tous les CSV identiques, aucun entier différent, flottants JSON ≤ 2·10⁻¹⁰ en relatif (`s_opt` ≤ 2,1·10⁻⁶) ; `vqlab codes` distant : 19 min 40 s (8 fils) à 54 min (2 fils, `nice 19`) par rafale 720p, résultats identiques ; répétition de bout en bout (3 étapes simulées, codes distants, `multirecepteurs.py`, rapatriement identique octet pour octet) |
| Capturer d'abord, rapatrier ensuite (2026-12-03, après la séance 1 ; PROCEDURE.md §A) | `python -I -B -X utf8 tools/test_seance.py` : 50 tests, 0 échec (après la relecture adverse : adb hors ligne pendant la rafale, capture « à vérifier », étape abandonnée jamais reprise, chemin `--play` avec un faux lab-tx sans fenêtre), SANS téléphone ni plein écran (faux `adb` jouant l'application, captures SIMULÉES par `vqlab simulate`) : série différée de 3 étapes puis `--finish` dans l'ordre de capture, coupure USB en plein rapatriement puis reprise (jeu jamais supprimé avant vérification SHA-256), DELETE ignoré puis corrigé, plafond ou place du téléphone insuffisants, téléphone verrouillé, éteint, hors ligne, gelé pendant la rafale, HDR contraire à l'étape, émetteur en retard ou arrêté (contrôle du journal), attente de la première image, `check_run.py` sur des copies des dossiers A-reglage et A-d1 de la séance 1 (résidu médian 0,56 px au lieu de 0,00), `bench-pull.sh` ; non-régression `lab-run.sh --step A-m7 --simulate --drop-raw` : code 0 ; NOT RUN sur le téléphone |
| Allers-retours sans canal (`tests/roundtrip.rs`) | binaire, PAM-4/8/16 × cellules 1 à 16 px : 0 erreur, I = log2 L ; RVB (PAM-4 en 4 px, PAM-2 en 8 px, chroma 4:2:0 synthétique) et canal seul (R PAM-4 4 px, V PAM-8 2 px) : 0 erreur ; recalage aveugle et assisté : 0 erreur ; mode codé : blocs uniques/doublons exacts ; mélange de deux états sur une bande de 80 lignes : les deux états identifiés, bande rejetée, 0 erreur ; étalonnages : contraste 1, bruit 0 |
| `vqlab simulate campaigns/exemple_minimal.json --channel typical --frames 140` puis `analyze` | SIMULATION : 140/140 images identifiées ; binaire 4 px : SER 0 ; PAM-4 4 px : SER 1,6·10⁻² avec `--window 0`, 3,1·10⁻² avec 0,25, 1,0·10⁻¹ avec 0,5 (même jeu rejoué) ; codé RS(255,223) : 0 faux positif |
| `vqlab simulate … caracterisation_v1.json --sensor 3840x2160 --frames 12 --start-refresh 2208` puis `analyze` | SIMULATION, capteur 4K, binaire 2 px : 12/12 images identifiées ; analyse 1,2 s (recalage aveugle) et 1,9 s (assisté) pour 12 images |

Performance du rendu 3200 × 2000 BGRA (`vqlab --threads 8 bench-render campaigns/bench_rendu.json
--screen 3200x2000 --refresh 120 --states 60 --format bgra`, i9-13980HX partagé avec d'autres
compilations : mesures dispersées de ±50 % d'un passage à l'autre ; médianes d'un passage) :

| Condition | Plan + composition | États/s |
|---|---|---|
| binaire, cellule 1 px | 7,9 + 9,9 ms | 60 |
| PAM-16, 1 px | 8,4 + 9,7 ms | 58 |
| PAM-4 RVB, 1 px | 16,6 + 10,9 ms | 37 |
| PAM-4, 4 px | 1,3 + 10,4 ms | 96 |
| binaire codé RS(255,223), 1 px | 18,0 + 10,1 ms | 36 |
| PAM-16 codé RS(255,191), 2 px | 9,3 + 9,6 ms | 54 |
| mire de fréquences, 1 px | 5,8 + 8,3 ms | 75 |
| aplats | 1,8 + 9,7 ms | 99 |

Lecture : la composition seule (≈ 10 ms) tient 60 états/s ; les cas extrêmes (1 px en couleur ou
codé) exigent que l'émetteur prépare les plans de cellules d'avance (`cell_plane_into` sur des
fils de travail) : le rendu étant déterministe, la campagne peut aussi être pré-rendue.

## Limites connues

- Règles temporelles verticales : filmer en paysage (FORMAT.md §4.2).
- `vq-sim` ne simule que la luminance : les conditions couleur ne sont testées que sans canal.
- Chaque observation est démodulée seule (pas de combinaison souple de captures d'un même état).
- La base de temps des débits est le temps d'affichage de la condition (METRIQUES.md §1),
  nominal ou corrigé par le journal de l'émetteur (`--txlog`) ; la durée observée par les
  horodatages capteur est publiée à côté et un écart est signalé.

## Corrections de relecture (2026-12-02)

Défauts signalés par la relecture du labo et corrigés, chacun avec un test qui échouait avant :
pureté des règles temporelles (référence tirée de bits purs, somme des contaminations), débits
normalisés par occurrence d'affichage (1 tour = 3 tours), visites aux frontières de conditions,
`corrige` sans doublons, durée observée et `--txlog`, étiquette de campagne couvrant toute la
campagne (lab-frame v2), vecteurs dorés du rendu (`tests/golden.rs`), référence d'identité bornée
par les horodatages, seuil aveugle du damier, colonnes de contexte des CSV, rejeu
multirésolution en lumière linéaire, contrôle 8 bits des amplitudes Haar, décodeurs
`binary_dd` / `pam_dd`, signalement des images hors consigne et des jeux incomplets ; côté
`lab-tx` : `repeat` sans débordement, `present_id` DXGI et `prolonged_uncertain` ; côté Android :
refus d'une rafale manuelle non verrouillée, `frame_duration_ns`, `meta.partial.json`. Détail :
METRIQUES.md, FORMAT.md, MODULATIONS.md, RESONANCE.md, CAPTURE_ANDROID.md, EMETTEUR.md.
