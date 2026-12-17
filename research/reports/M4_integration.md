# M4, intégration : analyse des images caméra, rejeu PGM, vérification d'ensemble

Date : 2026-12-02, 18 h 55 – 19 h 40. Arbre de travail sur `a06e32e` (branche main) avec les
lots ordonnanceur (`M4_ordonnancement.md`, ADR 0010) et récepteur (`M4_recepteur_exposition.md`)
déjà présents, non commités. Nature des preuves : tests Rust et JVM sur PC, images
**synthétiques** (export-frames, éventuellement floutées par le test), **simulation** vq-sim, et
un enregistrement réel du téléphone **sans écran émetteur dans le champ**. Aucun essai physique
avec émetteur : `vorqalux-tx.exe` n'a pas été lancé (NOT RUN).

## 1. Ce qui a été ajouté (apps/cli uniquement)

| Fichier | Contenu |
|---|---|
| `apps/cli/src/framedir.rs` (nouveau) | lecture d'un dossier d'images : PNG d'`export-frames` (via `ReplaySource`) ou enregistrement du récepteur (PGM `P5` 8 bits + `frames.jsonl`, format de `crates/ffi/src/session/framedump.rs`) ; `FrameMeta` équivalent à `FrameInput::to_meta` du cœur natif (rotation, pose, ISO, durée d'image, horodatage capteur, aucun recadrage) |
| `apps/cli/src/analyze.rs` (nouveau) | sous-commande `analyze-frames` |
| `apps/cli/src/decode.rs` | `decode-frames` passe par `framedir` : PNG comme avant, et désormais PGM + `frames.jsonl` |
| `apps/cli/src/cli.rs`, `lib.rs`, `Cargo.toml` (description), `README.md` | sous-commande, aide, documentation |
| `apps/cli/tests/analyze_frames.rs` (nouveau) | 3 tests d'intégration (§4) |

Corrections hors de apps/cli pour réparer la réunion des lots : **aucune** (rien n'était cassé :
voir §5).

### Format lu

`frames.jsonl` présent, ou des `*.pgm` sans aucun `*.png` → enregistrement PGM ; sinon PNG.
Avec index : une image par ligne valide, dans l'ordre de l'index ; champs inconnus ignorés,
champs absents à `null`. Entrée externe traitée comme hostile : index ≤ 64 Mio, ligne ≤ 64 Kio,
nom de fichier simple `*.pgm` obligatoire (`../x.pgm`, `a/b.pgm`, `C:x.pgm` refusés et listés
dans `index_problems`), en-tête PGM borné (côté ≤ 16 384, valeur max 255 seulement,
commentaires `#` admis), longueur du fichier comparée à l'en-tête **avant** de lire les pixels,
dimensions comparées à l'index, rotation ∈ {0, 90, 180, 270}. Un PGM illisible consomme sa place
(`unreadable`) sans arrêter la lecture. Sans index : `*.pgm` dans l'ordre des noms, horodatages
dérivés de la cadence déclarée (`--fps`).

## 2. `vorqalux analyze-frames DIR [--fps F] [--json]`

Par image : état (`locked`, `no_screen`, `invalid`, `unreadable`), marqueurs identifiés (ID,
distance de Hamming, niveaux noir/blanc médians), masque retenu, taille d'une macro-cellule en
pixels caméra, résidu RMS de l'homographie, angle de l'écran, par voie (B, H, V, D) tuiles
actives / tentées / paquets valides / échecs RS + CRC / contraste / SNR, par tuile et par voie
l'état `ok` / `rs_fail` / `low_snr` / `inactive` (même classement que la télémétrie native
`Telemetry::record_tiles`) avec SNR et `ring_quality`, codes observés des 7 étalons (rangées haute
et basse), origine de la LUT, étalons en butée, netteté, luminance moyenne, pose/ISO, résultat du
téléphone recopié de `frames.jsonl` (`phone`), durée de démodulation sur ce PC.

Résumé : comptes par état, histogramme du nombre de marqueurs, min / médiane / p90 / max de la
macro-cellule, du résidu, de la netteté, de la luminance et de l'écart d'étalons ; totaux par voie
(dont valides/tentées, SNR moyen, paquets distincts) ; tableau par tuile (valides / échecs RS /
sous le seuil pour B H V D) ; poses/ISO rencontrées ; comparaison téléphone / PC (état identique,
paquets valides par voie).

Texte : une ligne par image et une ligne par voie où chaque tuile est un caractère (`o` valide,
`x` échec RS, `s` sous le seuil, `.` inactive), puis le résumé. `--json` : rapport complet.

Choix de méthode, à garder en tête :

* chaque image est analysée **seule** (`Demodulator::reset_tracking` avant chacune) : les
  images enregistrées sont échantillonnées une sur N ; sur le téléphone le démodulateur suivait
  l'écran d'image en image, les résultats peuvent donc différer (d'où le champ `phone`) ;
* netteté = largeur de front 10–90 % en lumière linéaire (LUT des étalons de l'image), mesurée
  sur les bords **verticaux** des étalons 0,05 / 0,20 / 0,80 / 0,95 contre le fond 0,50 (au plus
  16 fronts), médiane en pixels caméra et en macro-cellules. Elle ne voit donc que le flou
  **horizontal** de l'écran, et seulement près des rangées d'étalons (haut et bas du canvas) ;
* `ring_quality` est rapporté mais **n'est pas** une mesure de netteté (mesuré quasi constant,
  §4) : il dit seulement si l'anneau en damier des tuiles a été lu.

## 3. `decode-frames` sur un enregistrement du récepteur

Avant ce lot, `decode-frames` ne lisait que des PNG (`ReplaySource` ne liste que `*.png`) : un
enregistrement PGM était refusé (« aucune image trouvée »). Il passe maintenant par `framedir` ;
pour un PGM, l'horloge du récepteur suit l'horodatage capteur de `frames.jsonl` (relatif à la
première image), sinon la cadence déclarée. Rapport : nouveaux champs `input_format`,
`frames_sensor_timestamp` (images horodatées par le capteur), `index_problems` ; ligne `start`
de la trace et champ `source` indiquant l'origine. Chemin PNG inchangé dans son résultat
(test `export_then_decode_frames_reconstructs_file` toujours vert).

## 4. Tests

| Test | Ce qu'il vérifie |
|---|---|
| `framedir::tests::pgm_header_accepts_comments_and_rejects_bad_input` (unitaire) | en-tête P5 avec commentaire ; refus de P2, 16 bits, côté 0 ou > 16 384, en-têtes tronqués, champ trop long |
| `framedir::tests::index_names_must_be_plain_pgm_names` (unitaire) | noms d'index : chemins et extensions refusés |
| `analyze_frames_reports_per_frame_lane_and_tile_diagnostics` | 8 présentations `export-frames` (échelle 3) converties en PGM + `frames.jsonl` de même forme que celui du téléphone (rotation 90, pose 8 333 333 ns, ISO 1232, `demod` recopié), image 5 avec l'intérieur de la tuile 0 remplacé par du gris, plus une image uniforme, un PGM tronqué, une ligne `../evasion.pgm` et une ligne non JSON : 10 images annoncées, 2 lignes refusées, 8 verrouillées (4 marqueurs, masque 15, macro-cellule 6 ± 0,1 px, résidu < 0,5 px), 1 sans écran, 1 illisible ; étalons croissants, LUT des deux rangées, aucun en butée ; fronts 0,3–1,5 px ; par voie `rs_fail = tentées − valides`, tuiles `ok` = paquets valides, somme des `rs_fail` par tuile = échecs de la voie pour H, V, D ; 18/18 paquets valides par voie sur les images intactes ; tuile 0 de l'image 5 jamais `ok`, tuile 1 toujours ; résumé 18·7 + 17 paquets par voie, tuile 0 valide 7 fois ; comparaison téléphone 9/9 ; même analyse sur les PNG d'origine : 144 paquets par voie ; mode texte ; dossier vide → code 1 |
| `analyze_frames_sharpness_tracks_known_blur` | une présentation (échelle 4) floutée en lumière linéaire (gaussienne σ = 0, 1, 2, 3 px), PGM sans index : front croissant, à 15 % près de 2,563·√(σ² + 1/6) px |
| `decode_frames_replays_a_receiver_frame_dump` | 500 présentations à 20 Hz (échelle 1, fichier de 50 000 octets) converties en PGM + `frames.jsonl` : `decode-frames` → PASS, SHA-256 identique, `input_format` = `pgm`, toutes les images horodatées par le capteur et verrouillées, trace `start` … `complete` |

Mesures du test de flou (`cargo test -p vorqalux --test analyze_frames sharpness -- --nocapture`,
version de mise au point qui imprimait les valeurs) :

| σ (px) | front 10–90 % mesuré (px) | attendu 2,563·√(σ² + 1/6) | `ring_quality` médian |
|---|---|---|---|
| 0 | 0,800 | 0,8 (interpolation bilinéaire seule) | 1,006 |
| 1 | 2,667 | 2,768 (−3,6 %) | 1,090 |
| 2 | 5,240 | 5,232 (+0,2 %) | 1,098 |
| 3 | 7,918 | 7,760 (+2,0 %) | 1,056 |

D'où la décision de ne pas présenter `ring_quality` comme une netteté (première version du test,
qui l'exigeait décroissant : échec `σ = 1 : anneau 1.0895862579345703`).

## 5. Vérification d'ensemble (arbre complet, tous lots réunis)

| Commande | Résultat |
|---|---|
| `python reference_vectors.py --check` | PASS (code 0) |
| `python research_vectors.py --check` | PASS (code 0) |
| `python v3_vectors.py --check` | PASS (code 0) |
| `sha256sum -c SHA256SUMS.txt` | 15/15 OK (code 0) : kit intact |
| `cargo fmt --all -- --check` | conforme (code 0) |
| `cargo clippy --workspace --all-targets -- -D warnings` | aucun avertissement (code 0) |
| `cargo test --workspace` (`CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/main`) | **458 réussis, 0 échec, 13 ignorés**, 65 binaires de test (dont 9 de doctests), 4 min 42 s ; vorqalux : 11 unitaires (2 nouveaux) + 3 `analyze_frames` (nouveaux) + 8 `cli_commands` + … ; les 13 ignorés sont des tests `#[ignore]` préexistants (aucun ajouté par ce lot), non lancés |
| `tools/build-android-libs.sh` | arm64-v8a 2 023 256 octets, sha256 `ff58df8f28c49078e31bb1c2bbe9b98f9e3d90323197575c9b01d019b29fa806` ; x86_64 2 275 056 octets, sha256 `cc842bda8f7f34d867f154ea78f151f7c52d69cf6112d441e57c8f2929283128` ; 19 symboles JNI (attendu 19), LOAD alignés 16 Kio, aucune importation réseau, dépendances libdl/libm/libc ; code 0. Octets identiques à ceux du lot récepteur (§8.7 de son rapport) : vq-ffi n'a pas changé depuis |
| `./gradlew lint testDebugUnitTest assembleDebug checkDebugApkPolicy` (apps/android) | BUILD SUCCESSFUL en 37 s ; lint : 2 avertissements préexistants (`ChromeOsAbiSupport`, `OldTargetApi`), 0 erreur ; `testDebugUnitTest`, `assembleDebug`, `checkDebugApkPolicy` **UP-TO-DATE** (entrées inchangées depuis le lot récepteur) ; `app-debug.apk` 18 937 548 octets |
| `./gradlew testDebugUnitTest --rerun checkDebugApkPolicy --rerun` (réexécution forcée) | BUILD SUCCESSFUL ; **51 tests JVM, 0 échec** (5 classes) ; « Politique APK : OK (aucune permission réseau, allowBackup=false, .so alignées 16 Kio) » |

Profil P0 conforme : toujours disponible (`--schedule p0` reste le défaut des commandes de
laboratoire) et testé (`cargo test --workspace` ci-dessus, dont `vq-sched` `p0_order` et les
tests de `vorqalux`). `__pycache__` à la racine : un dossier existait (créé à 12 h 51, avant ce
lot, ignoré par `.gitignore`) ; les trois oracles n'en ont pas créé de nouveau ; il a été
supprimé.

## 6. Essai sur un enregistrement réel du téléphone (sans émetteur)

Seul enregistrement réel disponible : `D:/dev/VORQALUX/work/rxlot/pulled2/20261202-180235`
(20 PGM 1920×1080 de l'essai B du lot récepteur, téléphone posé, aucun écran filmé).

* `vorqalux analyze-frames …/20261202-180235` : 20 images lues, 0 illisible, 20 « aucun écran »,
  0 marqueur sur les 20, luminance moyenne 75,5 à 112,5 (médiane 100,4) : mêmes valeurs que la
  mesure Python du lot récepteur (§8.1) ; poses/ISO : 19,99 ms × ISO 595 / 717 / 702 (1, 1, 3
  images), 8,333 ms × ISO 1684 / 1418 / 1232 (3, 4, 8 images) ; état identique au téléphone sur
  20/20 images ; démodulation PC médiane 9,7 ms (debug, opt-level 1).
* `vorqalux decode-frames …/20261202-180235 --store …/st_real` : 20 images, 0 paquet, statut
  INCOMPLETE (attendu : aucun écran).

Le format réel est donc lu correctement ; l'analyse d'images **avec** l'écran émetteur dans le
champ reste à faire sur le prochain essai physique (NOT RUN).

## 7. Chaîne réunie en simulation : la queue à partir de 93,8 %

Pour vérifier que les lots ordonnanceur, démodulateur et récepteur fonctionnent ensemble sur le
cas de l'essai 2 (16 chunks : 15/16 = 93,75 %, phase où l'essai réel a attendu 100 s), boucle
optique complète **simulée** (vq-sim, préréglage `typical`, écran 1920×1080, caméra simulée,
voies BHVD, graine 1), même fichier de 4 194 304 octets aléatoires
(SHA-256 `e2d0a8e1…0533`), binaire release :

```
vorqalux sim test-4MiB.bin --store … --preset typical --schedule p0|joint:64 --seed 1 \
  --max-seconds 900 --trace … --progress 1 --json
```

| Ordonnancement | Statut | Temps simulé total | 15/16 atteint (ligne `progress`, pas de 1 s) | Queue 15/16 → fichier complet | Secondes sans symbole nouveau (plus longue suite) | Échecs RS / tentatives B, H, V, D |
|---|---|---|---|---|---|---|
| `p0` | PASS, SHA identique | 230,93 s | t = 171,0 s | ≈ 60 s | 20 sur 229 (11 s) | 2 586 / 123 588 ; 6 726 / 123 296 ; 6 708 / 123 064 ; 5 917 / 123 519 |
| `joint:64` (défaut de `vorqalux-tx`) | PASS, SHA identique | 113,35 s | t = 113,0 s | < 1,4 s | 0 sur 112 (0 s) | 1 092 / 60 588 ; 3 281 / 60 446 ; 3 271 / 60 329 ; 2 902 / 60 561 |

Le premier lancement (sans `--progress`) a donné exactement les mêmes temps simulés (230,93 s et
113,35 s) : la simulation est déterministe à graine fixée. C'est une **simulation** : elle
confirme que la queue du carrousel P0 vient de l'ordre d'émission (le canal simulé est le même
dans les deux cas) et que l'ordonnancement conjoint la supprime sur ce cas, pas qu'il en sera
ainsi sur le matériel (NOT RUN).

## 8. Écarts et problèmes ouverts

1. **Aucune image réelle avec l'écran émetteur** n'a été analysée : `analyze-frames` n'est
   validé que sur images synthétiques (nettes, occultées, floutées) et sur un enregistrement réel
   sans écran. À faire au prochain essai : enregistrement d'images activé (par exemple 1 sur 10,
   100 images), rapatriement `tools/pull-frames.sh`, puis `vorqalux analyze-frames DIR`.
2. Netteté : seul le flou **horizontal** est mesuré (fronts verticaux des étalons), et seulement
   près du haut et du bas du canvas ; un flou de bougé vertical ou un flou local au centre n'est
   pas vu. Le front d'une image parfaite vaut 0,8 px (interpolation), pas 0.
3. Analyse image par image sans suivi : peut différer du téléphone (qui suivait l'écran) ; le
   champ `phone` permet la comparaison, non exercée sur des images verrouillées réelles.
4. `rs_fail` par tuile pour la voie B reste un minorant (repli par bandes de lignes, même limite
   que la télémétrie native) ; vq-phy ne rend toujours pas l'indicateur « tenté » par tuile.
5. Le format des captures du laboratoire (`luma.raw` + `frames.jsonl` sans champ `file`, par
   exemple `D:/dev/VORQALUX/work/lab/sim_typical`) n'est pas lu : `frames.jsonl` y est pris pour
   un index d'enregistreur, toutes ses lignes sont refusées et la commande s'arrête (code 1)
   avec le premier motif.
6. `docs/ARCHITECTURE.md` (§1) et `research/MATRIX.md` (MAT-REPLAY) ne mentionnent pas encore
   `analyze-frames` ni le rejeu PGM : hors du périmètre d'écriture de ce lot.
7. Gradle : le premier lancement a trouvé `testDebugUnitTest`, `assembleDebug` et
   `checkDebugApkPolicy` à jour ; les deux tâches de test et de politique ont été réexécutées de
   force (§5), `assembleDebug` non (APK du lot récepteur, sources Android inchangées depuis).
8. La simulation du §7 n'utilise qu'une graine et un préréglage ; le transfert de 100 Mio réel
   et tout essai physique avec émetteur : NOT RUN.
