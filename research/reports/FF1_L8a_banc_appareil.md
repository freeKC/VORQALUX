# FF1 : lot L8a, banc de mesure du récepteur sur l'appareil (`vq_fast_bench`)

Date : 2026-12-04. Poste : Windows 11 (Git Bash), Rust de `tools/env.sh`, NDK 29.0.14033849,
cargo-ndk 4.1.2. Source : instantané de HEAD e3ba121 (`git archive`) plus le nouvel outil
`crates/fast/devbench` ; empreinte des sources `c099f1b9e52c2b64`, empreinte de configuration du
récepteur `433090d0a14e7eaa`.

> **Révision après relecture adverse (même jour, §11).** Le banc est maintenant raccordé au cœur
> temps réel du lot L8a (commande `realtime`, suivi des marqueurs et recalage amorti mesurés côte
> à côte dans `stages`), corrigé sur les douze constats de la relecture (épinglage vérifié,
> préparation périmée refusée, références LDPC complètes, délais bornés sur le téléphone…) et
> préparé sur un extrait d'images RÉELLES (rafale F-r3 de la séance B). Le §11 PRIME sur les §1 à
> §10. **Commande, téléphone branché : `research/tools/ff1_bench_phone.sh run`** (§11.4). Rien n'a tourné
> sur le téléphone.

**Statut (première version).** L'ADR 0012 prévoyait au lot L6 un banc `vq_fast_bench` sur le Galaxy S24+ pour lever
tôt le risque « coût CPU du téléphone » ; il n'avait jamais été réalisé. Il existe maintenant :
binaire Windows et aarch64-linux-android, script d'enchaînement `research/tools/ff1_bench_phone.sh`
éprouvé de bout en bout contre un FAUX adb, extrait d'images et référence PC préparés. **Rien n'a
tourné sur le téléphone : tout coût « sur l'appareil » de ce rapport est NOT RUN.** Dans les §1 à
§10, les images viennent de la caméra SYNTHÉTIQUE (`vorqalux fast-synth`, non calibrée) ; des
rafales FF1 RÉELLES ont été filmées pendant la séance B du même jour (F-r1 à F-r4) et l'extrait du
§11 vient de F-r3. Les chiffres PC sont des TEST de coût sur ce
PC, session déverrouillée (`LogonUI.exe` absent à chaque relevé), charge relevée 0 à 19 % mais
d'autres agents compilaient et testaient en même temps : machine possiblement chargée.

## 1. Livrables

| Élément | Chemin |
|---|---|
| Outil hors workspace (même montage que `crates/fast/labreplay`) | `crates/fast/devbench/` (`Cargo.toml` avec `[workspace]` vide ; dépendances par chemin vers `vq-fast`, `vq-softfec`, `vq-rx`, `vq-sched` ; `rayon`, `serde_json`, `sha2`, `libc` aux versions déjà dans le `Cargo.lock` du workspace ; aucune dépendance nouvelle) |
| Sources | `src/main.rs` (commandes, codes de retour), `src/stages.rs`, `src/ldpc.rs`, `src/ingest.rs`, `src/thermal.rs`, `src/capture.rs` (lecture et extrait `vqlab-capture-1`), `src/compare.rs`, `src/sys.rs` (cœurs, classes, épinglage, températures), `src/util.rs` ; 7 tests unitaires |
| Faux adb (preuve de l'enchaînement) | `crates/fast/devbench/tests/fake_adb.sh` |
| Script réservé à l'orchestrateur | `research/tools/ff1_bench_phone.sh` (`prepare` sans téléphone, `run` téléphone branché) |
| Pièces | `research/reports/data/ff1_L8a_banc/` (README) |
| Préparé pour la séance (hors dépôt) | `D:/dev/VORQALUX/work/ff1/L8a/banc/prep/` : `bin/vq_fast_bench` (Android, 2 972 864 o), `bin/vq_fast_bench.exe`, `extrait/` (26 images, 215 654 400 o de `luma.raw`), `reference_pc/` (empreintes PC), `manifeste.txt` |

Cible de compilation : `D:/dev/VORQALUX/.target/ff1-devbench` (Windows et Android). Aucune crate
existante n'a été modifiée.

## 2. La commande unique

> **Première version, PÉRIMÉE** (fonction `suivi-marqueurs`, option `--suivi`, extrait synthétique
> supprimé) : la commande et la préparation actuelles sont au §11.4.

Préparation, SANS téléphone (déjà faite ; à refaire seulement si le code du récepteur change,
par exemple quand le suivi des marqueurs sera commité) :

```text
research/tools/ff1_bench_phone.sh prepare                      # recompile, contrôle l'ELF, refait la référence PC
                                                      # sur l'extrait déjà présent dans prep/extrait
VQ_BENCH_FEATURES=suivi-marqueurs research/tools/ff1_bench_phone.sh prepare   # idem avec le point de raccord §5.5
```

Régénérer l'extrait s'il a été supprimé (≈ 15 s ; capture de 81 images, 672 Mo, à supprimer
ensuite) :

```text
research/tools/ff1_croise.sh --mode pleine --code 3 --size 2621440 --states 40 --no-build --keep \
    --work D:/dev/VORQALUX/work/ff1/L8a/banc/croise
research/tools/ff1_bench_phone.sh prepare --capture D:/dev/VORQALUX/work/ff1/L8a/banc/croise/cap --frames 20..46
rm D:/dev/VORQALUX/work/ff1/L8a/banc/croise/tx/states.raw D:/dev/VORQALUX/work/ff1/L8a/banc/croise/cap/luma.raw
```

**Téléphone branché (une commande) :**

```text
research/tools/ff1_bench_phone.sh run            # options : --dry-run, --quick, --thermal 300, --suivi, --out DOSSIER
```

Enchaînement : contrôle qu'un seul appareil est en état « device » (numéro de série gardé en
mémoire pour le masquage, jamais affiché), ABI `arm64-v8a`, place libre sur `/data/local/tmp` ;
`rm -rf` puis création de `/data/local/tmp/vqbench/` ; envoi du binaire et des trois fichiers de
l'extrait ; `info` ; `stages` sur chaque classe de cœurs lue par `info` (un fil épinglé, 2
répétitions, budget 40 s par classe) ; `ldpc` sur chaque classe (codes 0 à 3, seuil et +1 dB, 1 et
2 fils, 32 blocs, 2 passes, budget 25 s) ; `ingest` (30 Mio, réglage T) sur la classe la plus lente
puis la plus rapide ; `thermal` si demandé ; rapatriement fichier par fichier dans
`D:/dev/VORQALUX/work/ff1/L8a/banc/mesures/<date>/json/` ; suppression de `/data/local/tmp/vqbench`
vérifiée ; puis, sur le PC, comparaison des empreintes de chaque classe à la référence PC et
`resume.txt`. Aucun réglage du téléphone n'est touché (ni `settings`, ni `setprop`, ni `svc`, ni
`cmd`, ni racine, rien d'installé). Numéro de série et adresses réseau masqués dans le journal et
les sorties ; contrôle final : le numéro de série ne doit apparaître dans aucun fichier rapatrié.

Codes de retour : 0 banc complet, empreintes identiques au PC ; 1 étape en échec (résultats
partiels rapatriés si possible, nettoyage tenté) ; 3 prérequis absent (aucun ou plusieurs
appareils, ABI, place, préparation absente) : rien n'est poussé ; 4 empreintes différentes du PC ;
5 nettoyage non vérifié ou numéro de série retrouvé ; 6 banc partiel (délai global atteint,
étapes restantes NOT RUN) ; 64 usage. Garde-fous : délai global `DEADLINE` (255 s après la
vérification de l'appareil) au-delà duquel les étapes restantes ne sont pas lancées ; délai par
étape `STEP_TIMEOUT` (180 s) côté PC.

Note : la campagne M3 avait laissé `/data/local/tmp/vq-ffi-m3` sur le téléphone
(`M3_ffi_arm.md` §7) ; le script n'y touche pas (pas à lui).

## 3. Durée de connexion (CALCUL)

| Poste | Base | Durée |
|---|---|---|
| Envoi | 208 Mio (binaire 2,8 Mio + extrait 205,7 Mio) à 18 Mio/s mesurés au labo (14 Mio/s en rapatriement, `LAB_seance1` §2) | 11,6 s (14,9 s à 14 Mio/s) |
| `info`, rapatriement (≈ 20 fichiers de quelques dizaines de Kio), nettoyage | - | ≈ 5 s |
| `stages`, par classe | sur PC un passage de l'extrait coûte ≈ 26 × 0,10 s = 2,6 s sur un fil (moyenne de `push_frame` 98,8 à 103,7 ms) ; 2 répétitions + préchargement de 216 Mo | 6 s × f |
| `ldpc`, par classe | 2 s sur PC avec ces réglages (faux adb) | 2 s × f |
| `ingest`, deux classes | ≈ 1 s sur PC (un seul fil : `worker_threads = 0`, voir §11.2 R2-6) | ≤ 15 s × f par classe (HYPOTHÈSE large, tout tient sur un cœur au téléphone) |

`f` = lenteur d'un cœur du téléphone par rapport à un cœur de ce PC : NON ÉTABLIE. Seul repère :
le décodeur LDPC entier sur le téléphone, fil non épinglé, a donné en séance 1 des débits du même
ordre que le PC (`LAB_seance1` §4 : 17,6 et 56,4 Mbit/s pour LDPC(16128, 8064) au seuil et à +1 dB ;
PC : 10 à 50 Mbit/s selon le code, §6). Avec f = 1 (X4), 2 à 3 (A720) et 6 à 8 (A520) (HYPOTHÈSE)
le banc dure ≈ 12 + 5 + (6 + 15 + 15 + 45) + (2 + 5 + 5 + 16) + (15 + 105 → borné) ≈ 150 à 250 s.
Au pire (f = 8 partout), les budgets internes (une répétition au moins par classe) et le délai
global de 255 s coupent : connexion ≤ 255 s + l'étape en cours (≤ 60 s) + nettoyage ≈ 5 min ;
l'`ingest` de la classe rapide est alors la première étape sacrifiée (code 6). Pour rester sûr
sous 5 min en cas de doute : `run --quick` (1 répétition, budgets 15 / 10 s, 16 blocs LDPC).
`--thermal S` ajoute S secondes hors de ce budget.

## 4. Ce que chaque chiffre voudra dire

Chaque commande écrit `<commande>_<classe>.json` (et `.txt`) avec un en-tête commun : version,
empreinte des sources (posée par `prepare`), cible (`aarch64-android`), empreinte de
configuration (réglages du récepteur, table des codes, décodeur, échelle des LLR, σ des points LDPC
; même valeur attendue sur PC et téléphone).

- **`info`** : cœurs, `cpu_capacity`, fréquence maximale, « CPU part » (0xd80 = A520, 0xd81 =
  A720, 0xd82 = X4 d'après `M3_ffi_arm.md`), regroupés en classes `c0` (la plus lente) … `cN` ;
  cœurs permis au processus (`sched_getaffinity` : `adb shell` hérite d'un cpuset Android, qui peut
  exclure des cœurs) ; `/proc/self/cpuset` et cgroup ; fréquences courantes, fréquence maximale
  permise et gouverneur par cœur ; températures lisibles (zones refusées comptées, jamais
  inventées) ; mémoire ; taille de page ; `ro.soc.model`, `ro.soc.manufacturer`, version
  d'Android. Aucun numéro de série, aucun modèle d'appareil.
- **`stages`** (un fil épinglé par `sched_setaffinity` sur un cœur de la classe ; tout le
  parallélisme interne de `vq-fast` confiné dans un pool `rayon` d'un fil) : par image, p50 / p95 /
  max / moyenne de **marqueurs** (détection complète + homographie ; l'image qui amorce est publiée
  à part), **bandeaux**, **règles**, **recalage**, **échantillonnage**, **égalisation**, front total
  (et front selon le nombre d'états observés dans l'image), **assemblage et divers par
  différence** (majorant), `push_frame` complet ; par état : **étalonnage**, **π⁻¹ et
  débrouillage**, **LDPC** (mur, itérations réelles, moyenne et max) ; images par état ;
  « charge » CALCULÉE = cœurs de cette classe occupés à 30 images/s et 15 (ou 20) états/s,
  à partir des moyennes ; **empreintes** : `empreinte_etats` (compteur, époque, blocs, décodés,
  pertes par raison, itérations) et `empreinte_blocs` (SHA-256 des charges décodées dans
  l'ordre) ; stabilité entre répétitions ; cœur observé à chaque image (une image vue sur un autre
  cœur que celui épinglé est comptée) ; fréquences et températures avant / après.
- **`ldpc`** : débit du décodeur entier par lots de 16 (`BlockCodec`, débrouillage et CRC
  compris) en Mbit/s codés, agrégé sur 1 et 2 fils épinglés, médiane des passes, converti en
  « états/s équivalents » (blocs par état de l'écran 3200 × 2000, M = 20) ; itérations moyennes ;
  BLER du point synthétique ; plafond d'itérations (`--max-iter`) ; **empreinte** des issues bloc
  par bloc, identique sur toute plateforme (bruit portable, opérations IEEE de base).
- **`ingest`** : symboles/s remis à `vq-rx` par `Ff1Ingest` sur UN seul fil (`ff1_limits` garde
  `worker_threads = 0` : `vq-rx` ne crée aucun fil de décodage ; corrigé, §11.2 R2-6), états/s, ms par état (p50 / p95 / max),
  finalisation (SHA-256 relu), mémoire estimée de `vq-rx`, besoin CALCULÉ au rythme réel
  (symboles de données par état × 15 ou 20).
- **`thermal`** (facultatif) : 5 fils de LDPC (code 3, +1 dB) pendant S secondes, toutes les 10 s
  débit agrégé, température processeur maximale lisible, batterie, fréquences : pente du bridage.

## 5. Preuves sans appareil

### 5.1 Compilation et ELF Android (TEST)

`cargo build --release --offline` (Windows) et `cargo ndk -t arm64-v8a --platform 26 build
--release --offline` avec `-Wl,-z,max-page-size=16384 -Wl,-z,common-page-size=16384` : réussis.
`cargo clippy --all-targets -- -D warnings` et `cargo fmt --check` de l'outil : propres ; `cargo
test` : 7 réussis, 0 échec. Contrôle de `prepare` (`data/…/prepare_controle_elf.txt`) :

| Contrôle | Résultat |
|---|---|
| Type, machine | ELF64, AArch64, `DYN` ; `FLAGS_1 NOW PIE`, interpréteur `/system/bin/linker64` (exécutable PIE) |
| Segments LOAD | 3, alignement 0x4000 (16 Kio) chacun |
| Dépendances dynamiques | `libdl.so`, `libm.so`, `libc.so` seulement ; pas de `libc++_shared` |
| Importations réseau | aucune (`socket`, `connect`, `bind`, `getaddrinfo`, `sendto`… absents) |
| Taille | 2 972 864 o sans informations de débogage (poussé) ; 15 453 968 o complet (reste dans la cible) |

### 5.2 Capture synthétique et extrait (SIMULATION)

`research/tools/ff1_croise.sh --mode pleine --code 3 --size 2621440 --states 40 --no-build --keep` (binaires
`vorqalux-tx` et `vorqalux` déjà construits, dont le décodage est celui de HEAD) : écran 3200 × 2000,
M = 20, capteur 3840 × 2160, 81 images, 40 états, PASS (SHA-256 identique, 0 bloc perdu). Extrait :
rangs 20 à 45 (26 images, 13 états, 215 654 400 o). La capture complète (672 Mo) et les images
brutes de l'émetteur (256 Mo) ont été supprimées après usage.

### 5.3 Le calcul est le même (TEST)

| Comparaison | Résultat |
|---|---|
| `stages` sur la capture complète contre `etats.csv` de `fast-decode` (32 fils) | 40 états, 2 360 / 2 360 blocs, `empreinte_etats` identique (`a1cba2d7…`) |
| `stages` sur l'extrait contre `fast-decode` sur l'extrait | 13 états, 767 / 767, identique (`546b61c7…`) |
| `stages` sur l'extrait contre `fast-decode --frames 20..46` sur la capture complète | identique : l'extrait ne change rien à l'entrée du récepteur |
| `empreinte_blocs` entre répétitions (3), entre deux copies simultanées, entre quatre exécutions séparées | identique (`febaae7c…`) |
| Empreintes LDPC (bruit portable), deux exécutions | identiques pour les 8 points (`pc_ldpc_reference_32blocs.json` contre le faux adb) |

Réserve : ces jeux n'ont perdu aucun bloc ; l'accord est établi sur des états décodés en entier,
pas sur des pertes. `fast-decode` ne publie pas les charges : l'empreinte des blocs n'est
comparée qu'entre exécutions du banc (c'est elle qui comparera PC et téléphone).

### 5.4 Enchaînement complet contre le faux adb (TEST de l'enchaînement)

`FAKE_ROOT=… FAKE_BIN=prep/bin/vq_fast_bench.exe research/tools/ff1_bench_phone.sh run --adb
crates/fast/devbench/tests/fake_adb.sh` : code 0 en 14 à 16 s, 8 fichiers rapatriés, « téléphone »
nettoyé, empreintes `stages` et LDPC identiques à la référence PC (`faux_adb_*.txt`). Le faux adb
exécute localement le binaire Windows (une seule classe `c0`, épinglage ignoré). Refus éprouvés :
aucun appareil, deux appareils, ABI `x86_64`, préparation absente, `--suivi` sans référence →
code 3 ; `pull` en échec → code 1, message d'erreur du faux adb contenant le numéro de série de
test masqué en `<appareil>` dans le journal, aucun fichier rapatrié ne le contient ; délai global
de 3 s → code 6 (ldpc et ingest NOT RUN, nettoyage fait) ; `--dry-run` → code 0, commandes
affichées ; option inconnue → 64. Un premier essai a révélé un défaut du faux adb (lanceur qui se
relançait lui-même sous MSYS, étape bloquée) : corrigé, et le script a reçu à cette occasion le
délai par étape (`STEP_TIMEOUT`).

### 5.5 Point de raccord du suivi des marqueurs et du recalage amorti

> **OBSOLÈTE (arbre du moment).** Valeurs mesurées contre un arbre de travail intermédiaire ; le
> relecteur n'a pas retrouvé l'empreinte `5cb516cb…` (232dd7da… contre l'arbre suivant). La fonction
> `suivi-marqueurs` n'existe plus : voir §11.1 et les pièces `final_*`.

Un autre agent écrit en ce moment le suivi par région et le recalage une image sur N dans
`crates/fast/src` (NON COMMITÉ). Le banc par défaut ne dépend que de l'API de HEAD et refuse
`--markers suivi` et `--register-every` (code 1, « mesure NOT RUN »). La fonction cargo
`suivi-marqueurs` active la branche marquée « POINT DE RACCORD » de `src/stages.rs`
(`receiver_config`), écrite contre l'API observée dans l'arbre de travail
(`FrontOptions::tracking = TrackingOptions::enabled()`, `FrontOptions::register_every`). Essai
PROVISOIRE, binaire construit contre l'arbre de travail du moment (8 fichiers de `crates/fast`
modifiés ; à refaire sur le code commité), même extrait, un fil, 3 répétitions (TEST) :

| Réglage | marqueurs p50 (ms) | détection complète isolée p50 | front moyen / p95 | push moyen | cœurs PC CALCULÉS (30 i/s, 15 états/s) | empreinte des blocs |
|---|---|---|---|---|---|---|
| détection complète | 19,96 | 20,09 | 58,1 / 89,2 | 74,1 | 2,27 | `febaae7c…` (= HEAD) |
| suivi par région | 1,47 | 20,54 | 40,8 / 75,4 | 57,4 | 1,77 | `febaae7c…` (inchangée) |
| suivi + recalage 1 image sur 4 | 1,44 | 19,93 | 29,7 / 68,4 | 45,6 | 1,42 | `5cb516cb…` (767 / 767 blocs, itérations différentes) |

Lecture : le raccord fonctionne ; le suivi divise ici par ≈ 13 le coût des marqueurs sans changer
le décodage ; N = 4 change les itérations (donc l'empreinte) sans perte sur ce jeu synthétique ;
son effet sur de vraies images est non établi.

## 6. Coûts mesurés sur ce PC (TEST, un fil non épinglé, extrait de 26 images, code 3)

Trois exécutions de `stages --repeat 3` (ou 2) sur l'extrait (`pc_stages_extrait*.txt`,
`faux_adb_*`) ; plage des trois exécutions. La capture complète (81 images, 40 états) donne des valeurs voisines : marqueurs 20,9, front moyen 84,7, étalonnage 13,0, LDPC 18,9 ms (moyennes).

| Étage | p50 (ms) | p95 (ms) | moyenne (ms) |
|---|---|---|---|
| marqueurs (détection complète + homographie) | 19,4 – 20,5 | 20,8 – 22,6 | 19,5 – 20,6 |
| bandeaux | 0,08 | 0,09 – 0,10 | 0,08 – 0,09 |
| règles | 3,5 – 3,6 | 3,7 – 3,9 | 3,5 – 3,7 |
| recalage | 34,4 – 35,6 | 36,9 – 38,7 | 19,4 – 20,2 |
| échantillonnage | 32,1 – 33,7 | 34,4 – 36,1 | 18,3 – 19,2 |
| égalisation | 37,2 – 38,5 | 39,5 – 41,7 | 21,2 – 22,1 |
| front par image | 127,2 – 132,5 | 135,4 – 141,2 | 82,1 – 85,9 |
| assemblage et divers (par différence) | 1,0 – 1,2 | 7,1 – 8,9 | 3,5 – 4,4 |
| `push_frame` complet | 128,2 – 133,4 | 136,4 – 142,3 | 98,8 – 103,7 |
| amorçage (image qui amorce, marqueurs) | 35,3 – 37,4 | - | 35,1 – 38,3 |
| étalonnage, par état | 11,6 – 12,3 | 12,6 – 13,9 | 11,7 – 12,5 |
| π⁻¹ et débrouillage, par état | 0,60 – 0,64 | 0,79 – 0,83 | 0,61 – 0,66 |
| LDPC, par état (59 blocs, 3,59 itérations en moyenne, 6 au plus) | 17,7 – 18,5 | 19,1 – 20,6 | 17,6 – 18,6 |

Recalage, échantillonnage et égalisation sont bimodaux sur ce jeu : une image sur deux démodule un
état entier (≈ 35 ms chacun), l'autre très peu de rangées propres (phase de la caméra synthétique) ;
la moyenne règle le débit, le p95 la latence. Charge CALCULÉE à 30 images/s et 15 états/s : 3,0 à
3,2 cœurs de ce PC (front 2,5 ; étalonnage + π⁻¹ 0,2 ; LDPC 0,26 à 0,28 ; assemblage 0,1). Deux
récepteurs simultanés (`--copies 2`) : front moyen 88,0 ms, + 2 à 7 %. Repère : l'essai croisé de
l'orchestrateur (32 fils) donnait front 48,8 ms par image et marqueurs 34,7 ms ; ici, sur un fil,
les marqueurs coûtent 19,5 à 20,6 ms (écart non analysé : charge du moment, jeu différent).

LDPC synthétique (`pc_ldpc.txt`, 64 blocs, 3 passes), Mbit/s codés, 1 fil / 2 fils :

| Code | seuil | +1 dB | états/s équivalents sur 1 fil (seuil / +1 dB) |
|---|---|---|---|
| 0 (1/3) | 14,4 / 27,7 | 50,2 / 97,8 | 13,3 / 46,2 |
| 1 (1/2) | 11,1 / 21,6 | 40,5 / 79,6 | 10,1 / 37,0 |
| 2 (4/7) | 12,0 / 22,6 | 38,5 / 77,9 | 11,1 / 35,4 |
| 3 (2/3) | 10,4 / 19,8 | 44,0 / 88,8 | 9,5 / 40,1 |

Données réelles du jeu synthétique au code 3 : 17,6 à 18,6 ms par état sur un fil, soit ≈ 54
états/s (3,6 itérations) ; au seuil synthétique, 19 itérations, ≈ 9,5 états/s sur un fil : c'est
l'écart que règle le plafond d'itérations (§8).

Ingestion (`pc_ingest.txt`, 30 Mio, code 3, Windows non épinglé) : 135 626 symboles/s (384 états/s),
besoin 5 295 à 15 états/s et 7 060 à 20 ; par état p50 0,33 ms, p95 7,4 ms, **max 302,7 ms** ;
finalisation 19,1 ms ; SHA-256 identique.

## 7. Budget temps réel à remplir

Colonnes « téléphone » : NOT RUN, à remplir depuis `mesures/<date>/json/stages_cK.json`
(`par_image_ms.*.moyenne` et `p95`, `par_etat_ms.*`), `ldpc_cK.json` et `ingest_cK.json`. Budget
de D6 : 30 images/s, 15 états/s (20 en tenue 6) ; front × 2 fils en alternance (66,7 ms par image
et par fil au plus), étalonnage × 1 (66,7 ms par état ; 50 à 20 états/s), LDPC × 2 (133 ms par
état ; 100 à 20 états/s).

| Étage | PC, 1 fil, moyenne (p95) | Budget D6 | c0 | c1 | c2 | c3 |
|---|---|---|---|---|---|---|
| marqueurs, détection complète | 19,5 – 20,6 (20,8 – 22,6) ms | 2 à 4 ms visés avec suivi | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| marqueurs, suivi (raccord §5.5) | 1,5 (1,7) ms, arbre de travail | 2 à 4 ms | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| bandeaux + règles | 3,6 – 3,8 ms | < 1 ms (HYPOTHÈSE de l'ADR, non tenue sur PC) | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| recalage | 19,4 – 20,2 (36,9 – 38,7) ms | une image sur N | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| échantillonnage | 18,3 – 19,2 (34,4 – 36,1) ms | 5,6 à 28 ms (HYPOTHÈSE) | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| égalisation | 21,2 – 22,1 (39,5 – 41,7) ms | - | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| front par image | 82,1 – 85,9 (135,4 – 141,2) ms | ≤ 66,7 ms par fil (2 fils) ; critère L6 ≤ 33 ms sur ≤ 2 fils | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| assemblage (majorant) | 3,5 – 4,4 (7,1 – 8,9) ms | - | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| étalonnage + π⁻¹ par état | 12,3 – 13,2 ms | ≤ 66,7 ms (1 fil) | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| LDPC par état, données (code 3) | 17,6 – 18,6 ms | ≤ 133 ms (2 fils) | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| LDPC au seuil synthétique, 2 fils, code 3 / code 1 | 18,1 / 19,7 états/s | ≥ 15 (20) états/s | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| ingestion `vq-rx` | 135 626 symboles/s ; max 302,7 ms par état | ≥ 5 295 (7 060) symboles/s | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| cœurs CALCULÉS (30 i/s, 15 états/s) | 3,0 – 3,2 (HEAD) ; 1,4 – 2,3 (arbre de travail) | ≤ 5 fils prévus | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| empreinte des blocs = PC | - | identique exigée | NOT RUN | NOT RUN | NOT RUN | NOT RUN |

## 8. En déduire les paramètres de D6

D6 laisse au banc : N du recalage, fils par étage et affinités, plafond d'itérations, taille des
files. Règles proposées (à appliquer aux chiffres du téléphone, non décidées ici) :

1. **Affinité et fils du front.** Pour chaque classe `cK`, front moyen `F_K` (ms) ; deux fils en
   alternance tiennent 30 images/s si `F_K ≤ 66,7 × u` avec une occupation visée u ≈ 0,8
   (≈ 53 ms). Prendre la classe la plus lente qui tient (garder les cœurs rapides pour le reste).
   Si aucune ne tient en détection complète, le suivi (§5.5) et N sont les leviers ; l'écart de
   `--copies 2` mesure la contention entre les deux fils front.
2. **N du recalage.** Recalage moyen `R_K` par image ; le recalage amorti retire environ
   `R_K × (1 − 1/N)` : choisir le plus petit N qui ramène `F_K` sous le seuil du point 1. La
   justesse (dérive suivie par les marqueurs) n'est PAS jugée par ce banc : sur image synthétique,
   N = 4 n'a perdu aucun bloc ; sur vraies images, non établi (séance B).
3. **Étalonnage × 1.** Étalonnage + π⁻¹ par état ≤ 66,7 ms (50 ms en tenue 6) sur la classe
   choisie.
4. **LDPC × 2 et plafond d'itérations.** Débit agrégé à 2 fils en états/s équivalents : au point
   +1 dB il doit dépasser largement 15 (20) ; au seuil, s'il ne tient pas, mesurer `ldpc
   --max-iter 50,25,15 --threads 2` sur la classe retenue et prendre le plus grand plafond qui
   tient 15 (20) états/s, en lisant le BLER synthétique qu'il coûte (étape (3) de la dégradation
   graduée). Les données réelles (3,6 itérations sur l'image synthétique ; 5,5 à 6 en L1) sont loin
   du plafond : le plafond ne joue que dans les états difficiles.
5. **Ingestion.** Débit à comparer à 5 295 (7 060) symboles/s ; le max par état (302,7 ms sur PC,
   manifeste et décodages RaptorQ) dimensionne la file entre LDPC et ingestion : elle doit absorber
   ce pic sans bloquer le LDPC (D6 (1) : ne jamais bloquer la caméra).
6. **Taille des files.** File de 3 images : le p95 / max du front sur la classe retenue doit rester
   sous 3 × 33,3 ms au-dessus de la moyenne pendant une rafale ; sinon, étape (2) de la dégradation
   (jeter l'image dont toutes les rangées sont déjà couvertes).
7. **Thermique.** `run --thermal 300` (hors des 5 minutes) : si le débit agrégé baisse de plus de
   10 % en 5 min, prendre les coûts de fin de relevé, pas ceux du début.
8. **Identité.** Toute classe dont le DÉCODAGE diffère du PC (`empreinte_decodage` : charges et
   pertes) invalide ses chiffres (code de retour 4) ; un écart d'itérations seul (libm de bionic
   contre CRT Windows) est un avertissement (§11.2 R2-7).

## 9. Limites

- **Rien n'a tourné sur le téléphone.** Les classes `c0`…`cN` attendues (A520, A720 en une ou deux
  fréquences, X4) ne sont pas établies tant qu'`info` n'a pas tourné.
- **Un exécutable lancé par `adb shell` n'est pas une application au premier plan** : autre
  groupe de contrôle et cpuset (cœurs permis publiés par `info` ; un épinglage refusé ou un fil vu sur un autre cœur
  donne maintenant le code 5 de l'outil et le code 7 du script, §11.2 R2-1), autre priorité, pas de « boost » d'interaction, gouverneur et
  plafonds de fréquence tels que le système les a mis ; les mesures peuvent être plus lentes OU plus
  rapides que dans l'application.
- **Pas de caméra en marche pendant le banc** : ni ISP, ni flux 3840 × 2160 à 30 i/s, ni aperçu, ni
  écran tenu allumé par l'application, ni la bande passante mémoire qu'ils consomment, ni leur
  chaleur. Images préchargées en mémoire (pas de tampons `ImageReader`, pas de `rowStride`, pas de
  copie YUV) ; lecture du fichier exclue des temps.
- **Images synthétiques** (caméra `vq-sim` non calibrée, 0 bloc perdu, phase 0) : la détection
  permissive, les images difficiles et le nombre réel d'itérations ne sont pas représentés ; le
  coût de l'étalonnage et du LDPC sur de vraies trames FF1 est non établi.
- **Un fil par étape mesurée** : `stages` mesure la chaîne entière sur un cœur ; la disposition de
  D6 (deux fronts en alternance, fils dédiés par étage) n'est pas exécutée : `Ff1Front` garde un
  état d'une image à l'autre, deux fronts alternés ne donnent pas le même résultat qu'un seul.
  `--copies K` ne mesure que la contention de K récepteurs indépendants.
- **Windows sans épinglage** : les chiffres PC sont ceux d'un fil placé par l'ordonnanceur, sur une
  machine possiblement chargée par d'autres agents (session déverrouillée vérifiée).
- **LDPC synthétique** : bruit d'Irwin-Hall (queues tronquées), BLER non comparable aux seuils
  publiés ; seuls le débit et l'empreinte comptent.
- **Ingestion** : états logiques sans pertes, accord simulé ; un seul fil partout
  (`worker_threads = 0`), non épinglé sur PC.
- **Point de raccord** : écrit contre une API non commitée ; mesures §5.5 provisoires.
- **Thermique** courte : 5 minutes au plus si demandé ; 29 → 36,6 °C en 12 min avec P0 (STATUS) ne
  dit rien de FF1.

## 10. Points ouverts (première version ; voir §11 pour l'état actuel)

1. Lancer `research/tools/ff1_bench_phone.sh run` dès que le téléphone est branché (≈ 3 à 5 min), puis
   remplir le §7.
2. Quand le suivi et le recalage amorti seront commités : recontrôler la branche « POINT DE
   RACCORD » (`crates/fast/devbench/src/stages.rs`), `VQ_BENCH_FEATURES=suivi-marqueurs
   research/tools/ff1_bench_phone.sh prepare`, puis `run --suivi`.
3. Garder `D:/dev/VORQALUX/work/ff1/L8a/banc/prep/` (≈ 211 Mo) jusqu'à la séance ; le supprimer
   ensuite (`rm -r` sur son chemin littéral).
4. Rejouer `stages` sur des trames FF1 réelles (séance B) : même commande, `--capture` du jeu filmé.

## 11. Corrections après relecture adverse et raccordement au cœur temps réel (2026-12-04, après-midi)

Cette section PRIME sur les §1 à §10 partout où ils diffèrent (ils décrivent la première version,
construite sur HEAD e3ba121). Le binaire est maintenant construit depuis l'arbre de travail qui
contient le lot L8a corrigé (`FF1_L8a_temps_reel.md` §12) ; empreinte des sources de la
préparation : `dd9dc04da46336d9` (`prepare_manifeste.txt`). **Rien n'a tourné sur le téléphone : tout coût
« sur l'appareil » reste NOT RUN.**

### 11.1 Raccordement au cœur temps réel (lot L8a)

- **`stages`** mesure maintenant, côte à côte et en alternance à chaque répétition, deux réglages
  du front : `complet` (détection complète, recalage à chaque image : le réglage hors ligne de
  `fast-decode`) et `suivi_n2` (suivi des marqueurs par région + recalage amorti une image sur
  N = 2, le réglage du temps réel ; `--register-every N`, `--markers les-deux|complet|suivi`).
  Sortie : un objet par réglage dans `reglages[]` et un tableau « côte à côte » ; la fonction
  cargo provisoire `suivi-marqueurs` et l'option `--suivi` du script n'existent plus.
- **`realtime`** (nouvelle commande) : le pipeline `Ff1Realtime` du lot L8a sur l'extrait rejoué
  EN BOUCLE au rythme du capteur (`--speed X`, `--seconds S`), fils (`--front-threads`,
  `--ldpc-threads`), files, `--register-every`, `--no-tracking`, `--no-degrade`, et affinités PAR
  ÉTAGE (`--affinity-front`, `--affinity-calib`, `--affinity-ldpc`, `--affinity-submit`), posées
  au démarrage de chaque fil par le nouveau crochet `RealtimeConfig::on_thread_start`. Mêmes
  compteurs (mêmes noms de champs) que `vorqalux fast-decode --realtime` : images soumises,
  acceptées, retirées (prédites couvertes), refusées, pertes consécutives ; états clos, décodés,
  abandonnés par cause, jamais vus, perdus ; `realtime_held` ; blocs ; retards par étage (dont la
  COPIE de l'image de 8,3 Mo dans `submit`) ; files ; occupation des fils. La première image est
  traitée avant le départ de l'horloge (l'amorçage n'est pas un coût par image). À chaque tour, le
  compteur recule de toute la longueur de l'extrait : le recul toléré est ramené à 4 états pour
  que le récepteur ouvre une nouvelle époque (`abandoned_epoch` ≈ 2 états par jointure, comptés à
  part, hors « perdus »). Ce rejeu en boucle a révélé un défaut de la règle (2) du cœur (couverture
  gardée par compteur sans borne de temps : états jamais clos quand le compteur repasse par les
  mêmes valeurs), corrigé dans `vq-fast` (rapport temps réel §12.2).
- **Extrait** : 26 images RÉELLES de la rafale F-r3 de la séance B (code 3, tenue 6, rangs 300 à
  325, 17 états, 1 003 blocs ; REJEU, lecture seule) au lieu de l'extrait synthétique, qui a été
  supprimé. Le brut de F-r1 avait déjà été supprimé du PC ; F-r3 est la seule rafale réelle au code
  3 disponible (tenue 6, le cas le plus chargé : 20 états/s).
- **`research/tools/ff1_bench_phone.sh run`** enchaîne : contrôle de PRÉPARATION À JOUR, envoi, `info`,
  **`realtime` ×1 sans épinglage, ×1 avec l'allocation de D6 (front × 2 sur l'avant-dernière
  classe, étalonnage sur la plus rapide, LDPC × 2 sur la précédente, soumission sur la plus lente ;
  HYPOTHÈSE d'allocation, si au moins trois classes), ×1 avec 3 fils de front**, puis `stages`
  (les deux réglages) par classe, `ldpc` par classe, `ingest`, `thermal` facultatif.

### 11.2 Sort de chaque constat du banc

| Constat | Vérification | Correction |
|---|---|---|
| R2-1 (important) : épinglage refusé ou migration passés sous silence, code 0 | **fondé** (lecture du code) | `resolve_affinity` croise la classe avec `/sys/devices/system/cpu/online` et les cœurs permis au processus, écarte et publie les autres (`coeurs_ecartes_hors_ligne_ou_non_permis`), REFUSE une classe sans cœur utilisable (code 2) ; `stages`, `ldpc` (cœur relevé après chaque passe), `ingest`, `thermal` (cœur relevé à la fin), `realtime` (résultat de chaque épinglage) publient `epinglage_resume.ok` ; s'il est faux, code de retour **5** (sorties écrites quand même) ; le script le traite comme « épinglage non effectif » (code **7** en fin de banc) et le résumé affiche l'état effectif de l'épinglage de chaque sortie. Test `classes_follow_capacity_then_frequency` étendu (cœur hors ligne, hors cpuset, classe vide) |
| R2-2 (important) : préparation périmée non détectée | **fondé** | `run` recalcule l'empreinte des sources (sources ET `Cargo.toml` des crates, `Cargo.lock` du dépôt) et REFUSE une préparation dont la ligne `sources` diffère (code 3), sauf `--allow-stale`. Éprouvé : préparation faite, une source du banc modifiée → « préparation PÉRIMÉE », code 3, rien de poussé |
| R2-3 (mineur) : `--quick` sans référence LDPC, conclu « identique » | **fondé** | `prepare` écrit les références LDPC à 32 ET 16 blocs (`ldpc_pc.json`, `ldpc_pc16.json`) ; un point sans référence compte « NON COMPARÉ » et donne le code 4 |
| R2-4 (mineur) : 2 fils LDPC sur une classe d'un seul cœur publiés comme débit à 2 cœurs | **fondé** (`cpu_for` tourne en boucle) | plus de fils que de cœurs dans l'affinité : point NOT RUN, motif publié ; le résumé affiche les cœurs de chaque point |
| R2-5 (mineur) : délai par étape côté PC seulement, borne fausse, `--thermal` soumis au délai global | **fondé** | commande distante sous `timeout -k 5 (STEP_TIMEOUT − 10)` de toybox (repli sans `timeout` s'il manque) ; nettoyage : `pkill -f '[v]q_fast_bench'` (motif qui ne désigne pas le shell distant lui-même), puis contrôle du dossier ET de l'absence de processus ; `thermal` exempté du délai global ; borne corrigée (DEADLINE + une étape ≤ 190 s + rapatriement) |
| R2-6 (mineur) : « fils RaptorQ qui héritent de l'épinglage », « multi-fils sur PC » | **fondé** : `ff1_limits` garde `worker_threads = 0` (`Limits::default()`), aucun `WorkerPool` | commentaire de `ingest.rs` et rapport corrigés : un seul fil partout |
| R2-7 (mineur) : identité au bit près exigée entre PC et téléphone (libm de bionic contre CRT Windows) | **plausible**, non démontré | nouvelle `empreinte_decodage` (charges et pertes par cause, SANS itérations) ; `compare` juge à deux niveaux : « identique » (bits) et « même décodage » ; seul un décodage différent est un désaccord (code 4), un écart d'itérations seul est un avertissement |
| R2-8 (mineur) : le banc ne mesure pas le chemin temps réel | **fondé** | commande `realtime` (§11.1), lancée en premier par le script |
| R2-9 (mineur) : `Cargo.lock` laissé si la compilation échoue | **fondé** | `trap` EXIT qui le retire |
| R2-10 (mineur) : `--dry-run` infidèle | **fondé** | le dry-run affiche aussi `adb devices`, `getprop`, `df`, `ls` du rapatriement, `ls` et `pgrep` du nettoyage ; classes marquées « HYPOTHÈSE (info non lancé) » |
| R2-11 (mineur) : §5.5 obsolète, F-r1 existe | **fondé** | §5.5 marqué obsolète (arbre du moment) ; extrait réel (F-r3) ; phrase « aucune trame FF1 filmée » remplacée |
| R2-12 (mineur) : coût d'une tentative de réamorçage compté dans les marqueurs | **fondé** (lecture du code) | images à `rebootstrap_attempt` publiées à part (`reamorcage_marqueurs`), exclues des étages par image |

### 11.3 Preuves sans appareil (TEST)

| Preuve | Résultat | Pièce |
|---|---|---|
| Outil : `cargo test` (8 tests, dont `settings_side_by_side` et l'extension de `classes_follow_capacity_then_frequency`), `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | réussis / propres | - |
| ELF Android reconstruit par `prepare` depuis l'arbre corrigé | `DYN`, `FLAGS_1 PIE`, interpréteur `/system/bin/linker64`, 3 segments LOAD alignés sur 0x4000, aucun segment TLS, aucune TEXTREL, NEEDED `libdl` / `libm` / `libc` seulement, aucune importation réseau ; 3 358 912 o dépouillé (17 753 864 o complet) | `final_prepare_controle_elf.txt` |
| `stages` sur l'extrait F-r3 (PC, 3 répétitions) | `complet` : 17 états, 1 003 / 1 003 blocs, `empreinte_etats` `789095f8…` = celle du binaire de HEAD sur le même extrait ; `suivi_n2` : 1 003 / 1 003, MÊME `empreinte_decodage` (`5062269c…`) que `complet` (itérations différentes : `empreinte_blocs` `cb677edb…` contre `34d8e516…`) ; stables sur les répétitions | `final_pc_stages_reference.txt` |
| `realtime` sur l'extrait (PC, ×1, 10 s, 11,5 tours) | tenu : 300 images, 0 retirée, 174 états décodés, 0 jamais vu, 10 266 / 10 266 blocs ; front p50 ≈ 28 à 50 ms selon la charge du moment (non tenu à ×1 dans un essai sous charge : 20 états jamais vus, avant la correction de la règle (2) ; voir rapport temps réel §12.2) | `final_pc_realtime.{txt,json}` |
| Enchaînement complet contre le FAUX adb | code 0 en 53 s (`--quick` : 37 s) ; « téléphone » nettoyé ; même décodage que la référence PC pour les deux réglages, 16 empreintes LDPC = PC, épinglage « effectif » (non demandé sous Windows) | `final_faux_adb_{resume,journal}.txt` |
| Refus et cas d'erreur | aucun appareil, deux appareils, ABI `x86_64`, préparation PÉRIMÉE → code 3 ; `pull` en échec → code 1 ; délai global de 3 s → code 6 ; `--dry-run` → code 0 avec les commandes de contrôle ; numéro de série de test absent de toutes les sorties | `final_faux_adb_scenarios.txt` |

Non éprouvé sans appareil : le code 5 / 7 d'un épinglage refusé (Windows n'épingle pas ; seule la
résolution des classes est testée), la commande distante `timeout` et `pkill` de toybox (le faux
adb exécute les commandes sous Git Bash).

### 11.4 La commande, téléphone branché

```text
research/tools/ff1_bench_phone.sh run
```

(préparation faite et à jour : `dd9dc04da46336d9` ; si `run` répond « préparation PÉRIMÉE », relancer
d'abord `research/tools/ff1_bench_phone.sh prepare`, ≈ 3 min, sans téléphone ; l'extrait F-r3 est déjà dans
`prep/extrait`.) Durée (CALCUL, lenteur des cœurs du téléphone NON ÉTABLIE) :

| Poste | Base | Durée |
|---|---|---|
| Envoi | 209 Mio (binaire 3,2 Mio + extrait 205,7 Mio) à 18 Mio/s mesurés au labo | ≈ 12 s |
| `info`, rapatriement, nettoyage | - | ≈ 6 s |
| `realtime`, 3 passes | 15 s de rejeu + chargement de l'extrait en mémoire (216 Mo) + vidage | ≈ 3 × 20 s = 60 s |
| `stages`, 4 classes | un passage des deux réglages ≈ 3,7 s sur un fil de PC (`push_frame` 87 + 56 ms × 26) ; 2 répétitions si le budget de 20 s le permet | ≈ 7 s × f par classe, ≤ 20 s + un passage |
| `ldpc`, 4 classes | ≈ 2 s × f, budget 15 s | ≤ 60 s |
| `ingest`, 2 classes | ≈ 1 s × f | ≤ 20 s |

Avec f = 1 (X4), 2 à 3 (A720), 6 à 8 (A520) (HYPOTHÈSE) ≈ 12 + 6 + 60 + (45 + 20 + 15 + 7) +
(15 + 6 + 6 + 2) + 10 ≈ **3 min 30 s** ; au pire, le délai global de 255 s coupe les étapes
restantes (code 6) : connexion ≤ 255 s + une étape (≤ 190 s) + rapatriement et nettoyage ≈ 7 min
40 s. `run --quick` (une répétition, budgets 10 / 8 s, 10 s de rejeu) pour rester sous 5 min.

### 11.5 Ce qui reste NOT RUN

Tout ce qui touche le téléphone : coûts par classe de cœur, temps réel ×1 sur l'appareil (tenu ou
non), copie de l'image, effet de l'allocation de D6 et d'un troisième fil de front, chaleur ;
identité du décodage PC / téléphone. Le faux adb prouve l'enchaînement, pas une mesure.
