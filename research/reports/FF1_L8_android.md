# FF1, lot L8 : récepteur rapide temps réel sur Android

Date : 2026-12-05. Lot L8 (directive du 2026-12-05, point F ; ADR 0012 D6). Ce rapport a deux
parties : la **partie native** (étape 1, ci-dessous : session rapide dans `vq-ffi`, JNI, tests
et rejeux sur PC, préparation du banc sur l'appareil) et la **partie application** (étape 2,
§ 12 : mode « Rapide (FF1) » de l'application, mesures, banc embarqué, commandes du téléphone).
Après la relecture adverse, une étape de correction a modifié le code des deux parties : le
§ 13 récapitule chaque constat et sa suite, le § 14 propose le texte des « Précisions du lot
L8 » de l'ADR 0012 (non inséré), le § 15 consigne la validation finale. Les sections 0 à 12
sont mises à jour là où la correction change ce qu'elles affirmaient (signalé « correction »).

Étiquettes : **TEST** (test automatisé, PC), **REJEU** (images enregistrées rejouées, PC),
**SIMULATION** (caméra synthétique `fast-synth`), **CALCUL**, **NOT RUN**. **Rien n'a tourné sur
le téléphone dans cette étape** (pas d'appareil) : tout chiffre de l'appareil est NOT RUN et la
commande unique qui le produit est donnée au § 10.

## 0. Résumé

- `vq_ffi::session::fast::FastSession` (Rust pur, sans `unsafe`) : possède un
  `vq_fast::ff1::Ff1Realtime` (fils de front, d'étalonnage et LDPC, files bornées, dégradation
  graduée, épinglage par étage en option, sonde du cœur par image) et la chaîne de transport de
  `apps/cli/src/fastrealtime.rs` (états décodés → `vq_rx::ff1::Ff1Ingest` → `vq_rx::Receiver`
  persistant, reprise, finalisation et SHA-256 relu). Soumission non bloquante, instantané JSON
  complet, trace JSONL d'une ligne par seconde, état de l'appareil transmis par l'application.
- JNI : 11 fonctions `nativeFast…` dans la classe `NativeCore` ; **ABI 2** ; **30 symboles
  JNI** exportés (19 + 11). `tools/build-android-libs.sh` attend 30 symboles et l'application
  porte la copie ABI 2 de `NativeCore.kt` (soldé à l'étape 2).
- Identité du décodage avec le PC (REJEU de l'extrait réel F-r3, 26 images 3840 × 2160) :
  **17 états, 1 003 blocs sur 1 003**, `empreinte_decodage` `5062269c…`, `empreinte_blocs`
  `cb677edb…` et `empreinte_etats` `e1b53c5f…` **identiques** à la référence
  `reference_pc/stages_pc.json` (réglage `suivi_n2`), par l'exemple Rust (debug et release) et
  par le vrai JNI depuis la JVM du PC.
- Équivalence avec la chaîne de la CLI (TEST, SIMULATION) : mêmes lignes d'état que
  `fast-decode --realtime` sans dégradation, mêmes blocs au bit près que le récepteur hors
  ligne `Ff1Receiver`, même SHA-256 de fichier.
- Temps réel sur PC (REJEU ×1, 12 tours de l'extrait, réglages par défaut 2 + 1 + 2 fils) :
  tenu, 0 état perdu, 182 états, 10 738 blocs sur 10 738, front p50 34,4 ms / p95 77,5 ms,
  1,95 fil occupé ; cohérent avec le banc `vq_fast_bench realtime` du PC (174 états pour
  11,54 tours, front p50 33,2 ms / p95 70,3 ms, 1,79 fil).
- Téléphone : **NOT RUN** ; préparation faite et vérifiée (`crates/ffi/tools/fast-phone.sh
  prepare` : binaires aarch64, 30 symboles JNI, aucune importation réseau, pages de 16 Kio,
  banc JNI en dex) ; commande unique au § 10.

## 1. Interface JNI (ABI 2)

Classe `com.vorqalux.receiver.core.NativeCore` (`object` Kotlin, `@JvmStatic external fun`),
référence complète avec KDoc : `crates/ffi/kotlin/NativeCore.kt` ; miroir Java du banc :
`crates/ffi/jvm/com/vorqalux/receiver/core/NativeCore.java`. Les 19 fonctions P0 sont
inchangées.

```kotlin
const val ABI_VERSION: Int = 2
const val FAST_ACCEPTED: Int = 0
const val E_QUEUE_FULL: Int = -9          // codes P0 réutilisés : E_INVALID_HANDLE -1,
                                          // E_INVALID_ARGUMENT -2, E_BUFFER_TOO_SMALL -3,
                                          // E_PAUSED -5, E_CLOSED -6, E_INTERNAL -8
@JvmStatic external fun nativeFastCreate(storeDir: String, configJson: String): Long
@JvmStatic external fun nativeFastDestroy(handle: Long)
@JvmStatic external fun nativeFastSubmitFrame(handle: Long, yPlane: ByteBuffer, width: Int,
    height: Int, rowStride: Int, pixelStride: Int, timestampNs: Long, frameNumber: Long,
    droppedBefore: Int): Int
@JvmStatic external fun nativeFastSnapshotJson(handle: Long): String
@JvmStatic external fun nativeFastConfirm(handle: Long, manifestIdHex: String)
@JvmStatic external fun nativeFastPause(handle: Long)
@JvmStatic external fun nativeFastResume(handle: Long)
@JvmStatic external fun nativeFastFinalize(handle: Long): String
@JvmStatic external fun nativeFastSetDeviceState(handle: Long, deviceJson: String)
@JvmStatic external fun nativeFastStartTrace(handle: Long, path: String)
@JvmStatic external fun nativeFastStopTrace(handle: Long)
```

Symboles : `Java_com_vorqalux_receiver_core_NativeCore_nativeFast{Create,Destroy,SubmitFrame,
SnapshotJson,Confirm,Pause,Resume,Finalize,SetDeviceState,StartTrace,StopTrace}`.

Règles (identiques au P0) : aucune panique ne traverse JNI (`EnvUnowned::with_env`) ; erreurs
= exceptions dont le message commence par un code stable (`[INVALID_ARGUMENT]`,
`[INVALID_STATE]`, `[INVALID_HANDLE]`, `[CLOSED]`, `[STORE_IN_USE]`, `[UNKNOWN_MANIFEST]`,
`[IO]`…), sauf `nativeFastSubmitFrame` qui rend un code ; handles opaques du registre (un
handle P0 passé à une fonction rapide, ou l'inverse, est `[INVALID_HANDLE]`) ; un seul handle
par magasin, P0 et rapide confondus ; `nativeListSessionsJson` et `nativeDeleteSession` servent
aux deux profils.

`nativeFastSubmitFrame` : `yPlane` DIRECT (`Image.planes[0].buffer`), lu pendant l'appel
seulement (fermer l'`Image` après le retour) ; largeur et hauteur 2..16384 ; `pixelStride` = 1 ;
tampon ≥ `(height − 1)·rowStride + width` ; `timestampNs` < 0 = inconnu ; `frameNumber` < 0 =
numérotation par la session (un saut de numéro = images perdues) ; `droppedBefore` < 0 = déduit
du saut. Retour : `FAST_ACCEPTED` ou un code négatif ; jamais d'exception.

`nativeFastFinalize` : arrêt définitif du pipeline, ingestion du reste, décodages terminés,
publication et SHA-256 RELU si complet ; JSON `{abi, status, reason, final_file, snapshot}`,
`status` ∈ `PASS`, `FAIL`, `INCOMPLETE`, `REFUSED`, `SUSPENDED`, `NOTHING_RECEIVED`. Seconde
finalisation : `[INVALID_STATE]`. `nativeFastDestroy` fait de même sans relire le fichier,
rend tout durable et libère le magasin (reprise ultérieure automatique).

## 2. Configuration (`configJson` de `nativeFastCreate`)

Tous les champs facultatifs, champ inconnu refusé (`crates/ffi/src/session/fast/config.rs`) :

| Champ | Défaut | Rôle |
|---|---|---|
| `front_threads`, `ldpc_threads` | 2, 2 | fils (1..8) ; étalonnage : 1 fil |
| `input_queue`, `calib_queue`, `ldpc_queue` | 3, 4, 4 | files (1..4096, 1..64, 1..64) |
| `degrade`, `skip_covered_backlog`, `ldpc_cap_backlog`, `ldpc_capped_iterations` | true, 2, 2, 20 | dégradation graduée de D6 |
| `register_every`, `tracking` | 2, true | recalage amorti, suivi des marqueurs |
| `back_tolerance` | 16 | recul de compteur toléré ; **4 pour un rejeu en boucle** (§ 8.4) |
| `experimental_codes` | false | codes 4 à 6 |
| `pin_front`, `pin_calib`, `pin_ldpc`, `pin_mode` | null, `per_thread` | épinglage par étage (`per_thread` : fil K → `liste[K mod n]` ; `set` : toute la liste) |
| `cpu_probe` | true | cœur relevé au début et à la fin de la démodulation de chaque image |
| `accept`, `expect_sha256`, `tag` | `manual`, null, null | consentement (comme P0 : `manual` attend `nativeFastConfirm` ; `first` : premier manifeste qui passe les filtres) |
| `max_file_size_bytes`, `disk_budget_bytes`, `temp_cap_bytes`, `decode_threads`, `reverify_on_open`, `fsync_interval_ms`, `auto_finalize` | comme `nativeCreate` | transport `vq-rx` (limites `ff1_limits(128)` de `fast-decode`) |
| `fingerprint` | false | empreintes SHA-256 du décodage (définitions de `vq_fast_bench stages`) |

`nativeFastSetDeviceState` (JSON, champs facultatifs) : `thermal_status` (0..6, négatif =
inconnu), `thermal_headroom`, `battery_current_ua`, `battery_voltage_mv`,
`battery_temperature_dc`, `battery_level_pct`, `charging`. Le natif ne lit aucun capteur : à
appeler à 1 Hz pendant une mesure (énergie = courant × tension, CALCUL côté analyse).

## 3. Schéma de l'instantané (`nativeFastSnapshotJson`)

Uniquement des grandeurs relevées ; inconnu = `null`. Compteurs du pipeline relus ≤ 1 fois par
seconde (`pipeline.stats_age_ms`), le reste à jour. ≈ 8 à 11 Kio. Types : `crates/ffi/src/
session/fast/snapshot.rs`.

```text
{ abi: 2, profile: "FF1", state: <état vq-rx>, paused, finished, accept: "manual"|"first",
  error, background_error, last_rejection, refusal,
  time:   {since_create_ms, active_ms, first_frame_ms, attach_ms, complete_ms},
  frames: {submitted, accepted, refused_queue_full, refused_invalid, refused_buffer_too_small,
           refused_paused, refused_closed, internal_errors, camera_dropped, processed, locked,
           with_banner, last_width, last_height, last_timestamp_ns, last_error},
  states: {decoded, mire, abandoned_before_calibration, abandoned_before_ldpc, ldpc_capped},
  blocks: {shown, decoded, lost_not_converged, lost_crc, lost_erased, rejected_header,
           per_state, loss_decoded_states, loss_with_lost_states},
  ingest: {states, states_mire, state_blocks, state_blocks_decoded, blocks, padding,
           refused_mire, refused_no_tag, refused_code, refused_length, refused_kind,
           refused_esi, refused_chunk, manifest_only, manifests, manifests_rejected, symbols,
           symbols_stored, symbols_buffered, symbols_duplicate, symbols_for_verified,
           symbols_other},
  manifest | pending_manifest: {manifest_id, tag, safe_name, file_size, chunk_count,
           file_sha256, resumable} | null,
  foreign_manifests: [{manifest_id, tag, file_sha256, file_size, reason}],
  progress: {verified_bytes, file_size, fraction, chunk_count, missing, partial, decoding,
           verified, quarantined} | null,
  throughput: {window_ms: 5000, window: {span_ms, fps_submitted, fps_processed, fps_sensor,
           states_per_s, blocks_per_s, verified_bytes_per_s, new_symbols_per_s},
           optical_verified_bytes, resumed_verified_bytes, verified_bytes_per_s_avg,
           seconds_useful_to_complete, useful_kio_s_sensor},
  final_file: {path, size, sha256, safe_name, manifest_id, manifest_sha256, sha256_reread}|null,
  events: [{kind, t_ms, detail}],   // manifest_confirmed, manifest_refused, session_attached,
                                    // complete, final_file, final_error, pipeline_panic,
                                    // ingest_error, finished (32 derniers)
  pipeline: {running, threads_config: [F, 1, L],
           counters: {submitted, accepted, refused_queue_full, evicted_predicted_covered,
             lost_consecutive, refused_invalid, refused_stopped, frames_processed,
             observations_skipped_covered, frames_all_skipped, states_closed, states_output,
             states_undecodable, abandoned_epoch, abandoned_before_calibration,
             abandoned_before_ldpc, ldpc_capped_states, forced_closes, states_never_seen,
             states_lost, worker_panicked, wall_s},
           realtime_held,
           queues: {input|calib|ldpc: {capacity, max, mean}},
           threads: [{name, busy_s, busy_fraction, busy_fraction_1s}],
           busy_threads, busy_threads_1s,
           tracking: {tracked, full_not_locked, full_control, full_lost, full_incoherent,
             tracked_three},
           stats_age_ms, stats_refresh_ms,
           latency_ms: {submit, input_wait, front, front_order_wait, analysis, demod,
             calib_wait, calib, ldpc_wait, ldpc, state_total, ingest}},
             // chacun {n, mean, max, p50, p95, recent_n, recent_p50, recent_p95, recent_max}
             // p50/p95 cumulés : histogramme logarithmique (±1 %) ; recent_* : 1 024 derniers
  cpu:     {probe, frames_by_core: [{core, frames}], frames_core_changed,
           frames_without_core, pin_plan, pinning: [{name, cpus, error, observed_cpu}],
           topology: [{cpu, capacity, max_khz}], cur_khz: [kHz|null]},
  process: {rss_bytes, rss_peak_bytes, threads, cpu_time_ns, cpu_cores_1s, cpu_cores_avg},
  device:  {thermal_status, thermal_headroom, battery_current_ua, battery_voltage_mv,
           battery_temperature_dc, battery_level_pct, charging, thermal_status_name, age_ms},
  storage: {temp_disk_bytes, temp_disk_cap, prebuffer_symbols},
  rx_counters: {…compteurs bruts de vq-rx…},
  fingerprint: {states, blocks_shown, blocks_decoded, decode_sha256, blocks_sha256,
           states_sha256} | null,
  trace:   {active, lines, run_id},
  config:  {…réglages effectifs…} }
```

Mémoire : `process.rss_bytes` vient de `VmRSS` de `/proc/self/status` (kio exacts) plutôt que
de `/proc/self/statm` (compté en pages : la taille de page, 4 ou 16 Kio selon l'appareil,
demanderait un appel système de plus) ; `rss_peak_bytes` = `VmHWM`. Sur PC (Windows) : `null`.

Trace JSONL (`nativeFastStartTrace`) : une ligne par seconde (`event = "progress"`) portant
l'instantané à plat, plus `run_id`, `monotonic_ns`, `source = "materiel"`, `event` (`start`,
`progress`, `pause`, `resume`, `finish`, `stop`) et `reason` ; `config`, `pin_plan`, `pinning`
et `topology` seulement sur `start`. ≈ 10 Kio par ligne (≈ 36 Mio par heure, CALCUL). Exemple :
`research/reports/data/ff1_L8/natif_extrait_x1_12tours.trace.jsonl` (REJEU sur PC).

## 4. Modèle de fils

```text
fil caméra ── nativeFastSubmitFrame ─► Ff1Realtime : vq-ff1-front-K ×F ─► vq-ff1-etalonnage
  (validation, verrou court, copie du plan Y              ─► vq-ff1-ldpc-K ×L   (épinglés en
   dans un tampon recyclé ; jamais d'E/S)                                          option)
                                         │ événements (canal non borné)
                                         ▼
                       vq-ff1-ingest : Ff1Ingest → vq_rx::Receiver (disque, commits, fsync),
                       consentement, complétion, SHA-256, débits, relevé des compteurs (1 Hz),
                       trace JSONL ;  + fils RaptorQ/Merkle de vq-rx (decode_threads)
```

- **Fil caméra** : n'attend jamais le traitement (règle (1) de D6 : file pleine → image refusée
  `E_QUEUE_FULL` ou image en file retirée). Verrous pris : compteurs de soumission (deux fois,
  quelques opérations) et le pipeline. Le fil d'ingestion ne prend le verrou du pipeline que le
  temps de COPIER les compteurs de `vq-fast` (`Ff1Realtime::stats`, qui recopie aussi ses
  vecteurs d'échantillons de retards : jusqu'à 2²⁰ par étage, coût croissant avec la durée,
  dette § 9.2b) ; le cumul, l'extraction et la libération de la copie se font hors verrou, et
  les lectures de `/proc` et `/sys` avant tout verrou (correction). Le relevé a lieu au plus une
  fois par seconde et **sa période s'allonge avec son coût mesuré** : au moins 500 fois la durée
  du dernier relevé, au plus 30 s (le verrou n'est jamais tenu plus de 0,2 % du temps par le
  relevé ; correction). Publiés : `pipeline.stats_refresh_ms`, `stats_refresh_ms_max`,
  `stats_period_ms`, et `latency_ms.submit.max` (attente éventuelle du fil caméra). Aucune E/S.
  **Allocations (TEST, `tests/fast_alloc.rs`, corrigé)** : la même séquence est soumise par
  `Ff1Realtime::submit` seul puis par `FastSession::submit`, avec 40 images acceptées avant une
  fenêtre de 30 images à cadence lente ; les comptes sont **exactement égaux** (1 allocation de
  512 octets dans les deux cas : croissance par doublement de `RealtimeStats::copy_ms` de
  `vq-fast`) : `vq-ffi` n'ajoute aucune allocation. File pleine : ≈ 1 petite allocation par
  image refusée (`choose_victim` de `vq-fast`) et, tant que la réserve n'est pas pleine, un
  tampon d'image alloué paresseusement par `vq-fast` (dettes § 9).
- **Ordre des verrous** : cycle de vie (pause, reprise, finalisation, destruction : sérialisés)
  → ingestion → compteurs → soumission ; le fil caméra ne tient jamais deux verrous à la fois ;
  pause, finalisation et destruction retirent le pipeline de son verrou avant de le vider (aucun
  appel caméra n'attend un arrêt ; une image soumise pendant ce retrait reçoit `E_PAUSED` ou
  `E_CLOSED`).
- **Pause et reprise (correction)** : la pause refuse les images suivantes, ARRÊTE le segment de
  pipeline en cours (images en file et états ouverts décodés), et le fil d'ingestion ingère tout
  le segment avant de mettre `vq-rx` en pause et de le rendre durable (fin du canal du segment).
  La reprise démarre un pipeline neuf (fils, files, suivi des compteurs d'états ; épinglage
  refait) dont le canal est repris par le fil d'ingestion ; les compteurs des segments sont
  cumulés (`pipeline.segments`). Ainsi le trou de compteur d'états dû à la pause n'est plus
  compté en `states_never_seen` (« temps réel NON TENU » à tort), aucun état démodulé n'est jeté
  par `vq-rx` en pause, et les images non soumises pendant la pause ne sont pas comptées comme
  perdues par la caméra. Pause et reprise sont bloquantes (vidage du pipeline) : `Dispatchers.IO`.
- **Arrêt** : `finalize`/`destroy` ferment l'entrée, vident les files (états ouverts clos et
  décodés), rejoignent les fils, puis le fil d'ingestion sort après le dernier événement. La
  destruction (correction) termine les décodages RaptorQ en cours et rend tout durable, mais ne
  publie pas le fichier (aucun SHA-256 complet) et ne confirme aucun manifeste en attente ; elle
  reste bloquante et l'application la fait sur un fil de fond (`NativeCloser`), jamais dans
  `onCleared` sur le fil principal.
- **Épinglage** : `RealtimeConfig::on_thread_start` est un `fn(&str)` sans état ; le plan est
  posé globalement le temps du démarrage, la création est sérialisée et attend les crochets de
  tous les fils (5 s au plus) ; bilan fil par fil dans `cpu.pinning`.
- **`unsafe` (correction, règle 9)** : le lot n'ajoute d'`unsafe` que dans `jni_api.rs` : vue
  sur le `ByteBuffer` direct (comme P0) et, en fin de module, les deux appels système de
  l'épinglage (`sys_pin_current_thread` : `sched_setaffinity` sur un masque de 16 mots emprunté
  pendant l'appel ; `sys_current_cpu` : `sched_getcpu`), chacun avec sa justification.
  `src/affinity.rs` est désormais du code sûr (masque vérifié, choix de la plateforme, erreurs) ;
  toute la logique d'épinglage est sûre (`session/fast/pinning.rs`). Seule autre exception :
  `sysprobe.rs` (`clock_gettime`), antérieure au lot L8 (commit 830d937).

## 5. Transport, reprise, consentement

Mêmes invariants que P0 : accord avant écriture (mode `manual` par défaut ; `first` pour les
bancs), tampon avant manifeste de 32 Mio en mémoire, preuves Merkle, SHA-256 complet à la
publication, puis relu sur disque par `nativeFastFinalize`. Une session persistée dont le
manifeste réapparaît est reprise par `vq-rx` sans confirmation ; les octets déjà prouvés sont
comptés à part (`throughput.resumed_verified_bytes`).

Verdict de `nativeFastFinalize` (correction) : `PASS` exige le SHA-256 RELU sur disque égal au
manifeste et, si `expect_sha256` est donné, égal à celui-ci (même règle que `sha_verdict` de la
CLI) ; une relecture impossible (fichier supprimé, déplacé, stockage illisible) donne `FAIL`
« fichier publié mais NON relu », jamais `PASS`. Une session reprise automatiquement est
retenue par le handle (en mode `first`, un autre manifeste en attente ne la remplace plus) ; si
elle ne passe pas les filtres, l'événement `resumed_outside_filters` le signale et le verdict
applique `expect_sha256`. État affiché : un manifeste en attente déjà écarté par ce handle
(filtres de `first`, refus de taille ou de place) ne met plus l'état en `AWAIT_CONFIRMATION` et
n'est plus rendu dans `pending_manifest` (il reste dans `foreign_manifests`), comme
`display_state` de P0 ; côté application, un fichier publié reste terminé même si l'émetteur
est passé au manifeste suivant.

Adaptation LOCALE de la CLI (`fastrealtime.rs`, `fastdecode.rs` : `RxSide`, `note_tag`,
`sha_verdict` sont `pub(crate)`, apps/cli n'est pas modifiée) dans `session/fast/ingest.rs`.
Écarts voulus : horloge du récepteur = horloge monotone de la session (comme P0) ; décodages
RaptorQ par `poll` non bloquant au lieu de `run_until_idle` après chaque état (l'instant de
complétion est donc l'image qui a clos le dernier état ingéré AVANT que la complétion soit vue,
à ≤ 50 ms près) ; consentement `manual` possible ; reprise automatique reconnue.

## 6. Tests sur PC (TEST, SIMULATION et REJEU)

`cargo test -p vq-ffi --offline -j 8 -- --test-threads=8` (cible `D:/dev/VORQALUX/.target/ffi`) :
**53 réussis, 0 échec, 1 ignoré** (préexistant) à l'étape 1 ; après correction : voir § 15
(nouveaux tests de la correction : `tests/fast_lifecycle.rs` (f) et (g), allocations comparées,
verdict, cumul des compteurs, période du relevé, reprise du numérotage, masque d'affinité). Vérification du workspace (`cargo clippy --workspace --all-targets` et
`cargo test --workspace --no-fail-fast`, cible `D:/dev/VORQALUX/.target/main`) : clippy sans
avertissement, **723 réussis, 0 échec, 17 ignorés** (référence avant ce lot : 705, 0, 17 ; + 18
= les nouveaux tests) ; `cargo clippy -p vq-ffi --target aarch64-linux-android -D warnings` :
propre (`data/ff1_L8/natif_tests_pc.txt`). Les chiffres de (d) et des allocations viennent d'un essai (TEST) ; fichiers : `tests/fast_e2e.rs`, `tests/fast_refusals.rs`, `tests/fast_alloc.rs`,
`tests/fast_common/mod.rs`. Jeux : caméra synthétique `fast-synth` de la CLI, petit format
(écran 1280 × 800, M = 8, capteur 1408 × 880 : SIMULATION, valide la chaîne logicielle, pas le
canal), ou états FF1 rendus filmés par une caméra identité.

| Cas | Test | Résultat |
|---|---|---|
| (a) bout en bout, cadence libre | `end_to_end_free_rate_rebuilds_the_file_with_the_same_sha256` | fichier de 200 Kio, `PASS`, SHA-256 relu = source ; trace JSONL lisible (`start`, `progress`, `finish`, `stop`) |
| (b) reprise | `resume_after_destruction_finishes_the_transfer` | 1 Mio (4 chunks, émission à fenêtre d'un chunk) : destruction après ≥ 1 chunk prouvé, nouvelle session en mode `manual` sur le même magasin : reprise sans confirmation, `PASS`, octets repris + optiques = taille |
| (c) refus | `bad_configs_busy_stores_bad_planes_and_stale_handles_are_refused_cleanly`, `registry_handles_are_typed_and_never_reused` | configurations invalides, magasin déjà ouvert (rapide et P0), plans de mauvaise taille ou de mauvais pas, handle périmé, inventé ou de l'autre sorte, double finalisation, appels après finalisation et après destruction : codes et erreurs propres |
| (d) non-blocage | `submit_returns_quickly_when_the_queues_are_full` | file d'une image, 1 fil de front, 120 soumissions à 500 i/s : toutes rendues en < 1 ms (pire 0,47 ms), 86 refusées et 1 retirée par la règle (1), temps total de soumission 5,5 ms contre 302 ms de front (essai de `data/ff1_L8/natif_tests_pc.txt` ; un essai antérieur : pire 0,78 ms, 6,6 ms contre 330 ms) |
| (e) équivalence | `same_states_as_the_cli_realtime_chain_and_same_blocks_as_offline` | même jeu (code 3, 200 Kio) : `empreinte_etats` égale à celle recalculée du `etats.csv` de `fast-decode --realtime` (dégradation coupée, file 4 096), mêmes blocs affichés et décodés, `empreinte_decodage` égale à celle du récepteur hors ligne `Ff1Receiver` |
| allocations | `camera_thread_allocations_of_the_fast_submit_are_measured` | § 4 : comptes de `FastSession::submit` et de `Ff1Realtime::submit` seul EXACTEMENT égaux (1 allocation de 512 o chacun sur la fenêtre de 30 images) |
| (f) pause puis reprise (correction) | `fast_lifecycle::pause_then_resume_drops_nothing_and_counts_no_lost_state` | 512 Kio : 48 images, pause immédiate, 16 images non soumises, reprise, fin du jeu (129 images) : toutes les images d'avant la pause traitées et ingérées avant `PAUSED`, `E_PAUSED` pendant la pause, 2 segments, 0 état jamais vu, `realtime_held` vrai, aucun « NON TENU », aucune perte caméra déduite, `PASS` |
| (g) relecture impossible (correction) | `fast_lifecycle::finalize_never_passes_without_rereading_the_published_file` | fichier publié (auto_finalize) puis supprimé avant `finalize` : `FAIL` « fichier publié mais NON relu » |
| fenêtre W | `fast_window_matches_the_sender_constant` | `FAST_WINDOW` = `vq_sched::MAX_FAST_WINDOW` (128) |

Banc JNI réel sur la JVM du PC (`FastJniHarness`, DLL release) : 34 contrôles, `RESULT PASS`,
dont l'identité du décodage (`research/reports/data/ff1_L8/natif_jni_pc.txt`) ; soumission de 26
images 4K à travers JNI : 97 ms au total, pire 5,3 ms (PC, copie comprise ; pas le téléphone).

## 7. Rejeu de l'extrait réel sur PC (REJEU)

Exemple `crates/ffi/examples/vq_ffi_fast_replay.rs` : lit un jeu `vqlab-capture-1` (lecteur
de la CLI), soumet chaque image comme le fil caméra (cadence des horodatages × `--speed`, ou
`--free`), finalise, imprime le bilan et écrit le JSON complet (`--out`) ; empreintes comparées
aux attendues (`--expect-decode`, `--expect-blocks`, `--expect-states`,
`--expect-blocks-decoded`, code de sortie 1 si différent). Extrait : rafale F-r3 de la séance B,
images 300..326, code 3, tenue 6 (`D:/dev/VORQALUX/work/ff1/L8b/banc/prep/extrait`, lecture
seule). PC chargé par d'autres lots.

1. Strict (file de 64, dégradation coupée, sans cadence ; debug et release) : 26 images, 17
   états, **1 003 / 1 003 blocs**, empreintes **IDENTIQUES** à `reference_pc/stages_pc.json`
   (`suivi_n2`) : `empreinte_decodage 5062269c0c5cacafef24e221531013f615e5da0b25f237fbdd87ea180ab5d752`,
   `empreinte_blocs cb677edb1eb8334316c024fb2ed8bca403c8583ad8363d6b7421696365980529`,
   `empreinte_etats e1b53c5f246ea2c8261a3eb28816729764b65dac905659ce29f19568496ad5a1`
   (`data/ff1_L8/natif_extrait_strict.{txt,json}`).
2. ×1, 12 tours (≈ 10,4 s, 312 images), réglages temps réel par défaut, trace : temps réel
   **TENU** (0 image refusée, 0 état perdu ; 22 états abandonnés aux jointures des tours, comme
   la référence), 182 états, 10 738 / 10 738 blocs ; soumission p50 0,80 ms / p95 1,57 ms ;
   front p50 34,4 / p95 77,5 ms ; démodulation p50 27,7 / p95 67,5 ms ; étalonnage p50 10,1 ms ;
   LDPC p50 20,6 / p95 29,4 ms ; retard total par état p50 71,6 / p95 92,6 ms ; ingestion p50
   0,36 ms ; fils occupés 1,95 (fronts 0,66 et 0,64, étalonnage 0,27, LDPC 0,20 et 0,19) ;
   files max 1 / 2 / 1 (`data/ff1_L8/natif_extrait_x1_12tours.{txt,json,trace.jsonl}`).
   Référence `realtime_pc.txt` (`vq_fast_bench`, 300 images) : 174 états, 10 266 blocs, front
   p50 33,2 / p95 70,3 ms, 1,79 fil.

## 8. Constats

1. Le décodage natif est le décodage du PC au bit près (trois empreintes), par l'exemple et par
   JNI : sur le téléphone, l'identité se vérifie par `empreinte_decodage` (l'empreinte des blocs
   peut différer d'une itération si la libm de bionic diffère d'un ulp, cf. `vq_fast_bench`).
2. Le surcoût de la session (ingestion, disque, instantané) est faible devant le pipeline sur
   PC : ingestion p50 0,36 ms par état ; fils occupés 1,95 contre 1,79 pour le banc nu (même
   extrait, mesures non simultanées, machine chargée : écart non attribué).
3. La mémoire et le temps CPU du processus, les fréquences des cœurs et le cœur de chaque image
   ne sont pas lus sur Windows (`null`) : ce sont des grandeurs de l'appareil (§ 10).
4. **Rejeu en boucle** : à chaque jointure, le compteur d'état recule de 16 états, à l'intérieur
   du recul toléré par défaut (16) : les états des tours suivants sont pris pour des observations
   en retard (27 états au lieu de 182, `data/ff1_L8/natif_extrait_x1_12tours_recul16.txt`).
   Correction : `back_tolerance` configurable, 4 pour un banc en boucle (l'exemple le pose
   seul pour `--loops > 1`). Un flux réel ne recule pas ainsi ; **l'application doit faire de
   même dans son banc de rejeu en boucle**.

## 9. Dettes

1. `apps/cli` : la logique de transport (`RxSide`, `note_tag`, `sha_verdict`, consommation des
   événements) est privée ; elle est dupliquée dans `crates/ffi/src/session/fast/ingest.rs`. À
   factoriser dans une crate partagée (par exemple `vq-rx::ff1`) quand `apps/cli` et `crates/rx`
   seront libres.
2. `vq-fast` (crates gelées pendant ce lot) :
   a. `Submit` ne dit pas si l'acceptation a retiré une image plus ancienne (compte seulement
      dans `evicted_predicted_covered`) : variante `AcceptedEvicted` souhaitable ;
   b. `RealtimeStats` garde jusqu'à 2²⁰ échantillons par retard et les clone à chaque
      `stats()` (copie sous le verrou des compteurs, que le fil caméra prend deux fois par
      image : CALCUL à 30 i/s et 8 images par état, ≈ 2,0 Mo copiés par relevé après 1 h,
      ≈ 18,6 Mo au plafond vers 9,7 h ; atténué dans `vq-ffi` par la période adaptative du
      relevé, § 4, sans supprimer la copie elle-même) ; le vecteur
      `copy_ms` grandit sur le fil caméra (réallocations, jusqu'à 4 Mio recopiés d'un coup vers
      2²⁰ images) ; `choose_victim` alloue par image refusée ; la réserve de tampons est allouée
      paresseusement sur le fil caméra. Souhaité : accesseur des seuls compteurs, retards en
      mémoire bornée (comme `LatencyHist` de `vq-ffi`), réserve préallouée ;
   c. `cpu_probe` et `on_thread_start` sont des `fn` sans état : l'épinglage passe par un état
      global sérialisé (§ 4).
3. Le canal des événements du pipeline est non borné : si l'ingestion (disque) prend du retard,
   la mémoire croît ; à surveiller par `process.rss_bytes` dans la tenue sur l'appareil.
4. `tools/build-android-libs.sh` attend 19 symboles : à porter à **30** (étape suivante).
5. L'instant de complétion vu par `poll` (§ 5) diffère au plus d'un état de celui de la CLI.
6. Trace ≈ 36 Mio par heure (instantané complet chaque seconde) : à alléger si les essais de
   tenue dépassent plusieurs heures.
7. Écart à la consigne (sans conséquence sur le dépôt) : j'ai employé une fois `sed -i` sur un
   fichier que je venais de créer (`FastJniHarness.java`, LF) ; la copie de sauvegarde créée a
   été supprimée ; aucun fichier existant n'a été touché ainsi.
8. (Correction) Le fil d'ingestion garde le verrou de l'ingestion pendant l'écriture d'une ligne
   de trace (≈ 10 Kio par seconde), le `fsync` de `vq-rx` et la publication (décodages restants
   et SHA-256 complet du fichier) : `nativeFastSnapshotJson` attend pendant ce temps (le fil
   caméra n'est pas concerné ; l'application interroge l'instantané sur `Dispatchers.Default`,
   jamais sur le fil principal). Sortir la publication du verrou demanderait de séparer le
   récepteur `vq-rx` de l'état de la session : dette, à mesurer (`latency_ms.ingest.max`) sur
   l'appareil avant d'y toucher.

## 10. NOT RUN et commande pour l'orchestrateur

NOT RUN (aucun appareil dans cette étape) : tout coût sur le Galaxy S24+ de la session rapide
(soumission, front, ingestion et disque, mémoire, CPU du processus, fréquences, cœur par image,
épinglage, tenue dans la durée, chauffe, énergie) ; le banc JNI sous ART ; la reconstruction d'un
fichier par l'application avec la caméra en marche (étape suivante) ; `tools/build-android-libs.sh`
(échouerait sur le compte de symboles tant qu'il attend 19).

Préparation faite (sans téléphone) : `bash crates/ffi/tools/fast-phone.sh prepare` →
`D:/dev/VORQALUX/work/ff1/L8/ffi/phone-prep` (exemple aarch64, `libvq_ffi.so` : 30 symboles
JNI, aucune importation réseau, segments LOAD ≥ 16 Kio ; banc JNI en dex ; sources `766daad1…`,
`data/ff1_L8/natif_preparation_telephone.txt`). Commande unique, téléphone branché (≈ 10 min
avec la tenue de 300 s) :

```bash
cd /d/dev/VORQALUX/VORQALUX_V3 && bash crates/ffi/tools/fast-phone.sh run --seconds 300 \
  --pin-config '{"pin_front":[7,8,9],"pin_ldpc":[4,5],"pin_calib":[6]}'
```

Elle pousse binaire, bibliothèque, dex et extrait dans `/data/local/tmp/vqff1`, lance le banc
JNI sous ART, le rejeu strict (identité), le rejeu ×1 de 12 tours, la tenue de 300 s et un
rejeu épinglé (le plan donné est un EXEMPLE à fixer d'après la topologie mesurée ; `--pin-config`
facultatif), relève en lecture seule les températures et `dumpsys battery` avant et après chaque
étape, rapatrie tout dans `D:/dev/VORQALUX/work/ff1/L8/ffi/phone-<date>`, supprime le dossier du
téléphone et masque le numéro de série. Codes : 0 tout passé et décodage identique ; 4 décodage
différent du PC ; 1 étape en échec ; 3 prérequis absent ; 5 nettoyage non vérifié.
Si le dépôt change, refaire `prepare` (le journal compare l'empreinte des sources préparées à
celle du dépôt). **Les sources ont changé à la correction** : la préparation a été refaite (§ 15).

## 11. Fichiers (partie native)

- `crates/ffi/src/session/fast/{mod,config,ingest,snapshot,stats,pinning,sysinfo}.rs` (nouveaux) ;
  `crates/ffi/src/affinity.rs` (nouveau) ; `crates/ffi/src/{lib,registry,jni_api}.rs`,
  `crates/ffi/src/session/mod.rs` (ABI 2, registre à deux sortes, 11 fonctions JNI, champ
  `profiles` de la version).
- `crates/ffi/kotlin/NativeCore.kt`, `crates/ffi/jvm/com/vorqalux/receiver/core/NativeCore.java`
  (ABI 2), `FastJniHarness.java` (nouveau).
- `crates/ffi/examples/vq_ffi_fast_replay.rs`, `crates/ffi/tools/fast-phone.sh`,
  `crates/ffi/tests/{fast_e2e,fast_refusals,fast_alloc}.rs`, `crates/ffi/tests/fast_common/`.
- `crates/ffi/Cargo.toml` (dépendance `vq-fast` ; dépendance de développement `vorqalux`,
  crate interne), `Cargo.lock` (ces deux lignes), `crates/ffi/README.md`.
- Pièces : `research/reports/data/ff1_L8/natif_*`.
- Correction après relecture : `crates/ffi/tests/fast_lifecycle.rs` (nouveau) ; pièce
  `research/reports/data/ff1_L8/correction_validation.txt` (§ 15).

## 12. Partie application (étape 2 du lot L8)

Étiquettes : celles du début, plus **MESURE** pour l'essai réel devant l'écran (NOT RUN ici).
**Rien n'a tourné sur le téléphone dans cette étape** : pas d'appareil, aucun `adb` lancé. Tout
chiffre de l'appareil est NOT RUN ; les commandes qui le produisent sont au § 12.8.

### 12.0 Résumé

- **Mode « Rapide (FF1) », expérimental** dans `com.vorqalux.receiver`, bouton de l'accueil à
  côté de « Scanner ». Le mode existant (P0) est inchangé : mêmes écrans, même magasin
  `files/receiver`, même caméra `Camera2Source` ; seules retouches de fichiers existants : un
  bouton et une entrée de navigation (`Screens.kt`, `AppViewModel.kt` : valeur `Screen.FAST`), le
  câblage du second modèle de vue dans `MainActivity.kt` (premier plan, permission, rotation,
  écran allumé), la copie ABI 2 de `NativeCore.kt` et `EXPECTED_JNI=30`.
- **Session native rapide** (`nativeFast…`) sur un magasin distinct `files/receiver-ff1` :
  consentement `manual` (dialogue « Recevoir ce fichier ? », comme P0), reprise automatique d'une
  session persistée quand son manifeste réapparaît (après fermeture de l'application ou mort du
  processus), fin à la publication du fichier puis `nativeFastFinalize` (SHA-256 RELU sur disque),
  écran de fin (nom, taille, SHA-256 relu, export SAF avec relecture).
- **Caméra 4K** reprenant la séquence de l'application du labo des séances réussies (§ 12.2) ;
  plan Y remis au natif par le tampon direct de l'`Image`, sans copie Kotlin ; image fermée dans
  un `finally` juste après la soumission (non bloquante) ; aucune attente sur le fil des images.
- **Mesures de la directive (point F)** relevées à 1 Hz (§ 12.4) : trace JSONL de l'application
  (`vq-ff1-app-1`) et état de l'appareil transmis au natif (trace native, instantané).
- **Banc embarqué** (APK de débogage seulement, absent de la publication : vérifié) : rejeu d'un
  jeu `vqlab-capture-1` à travers la même `FastSession`, avec ou sans la caméra 4K en marche, ou
  essai réel (caméra → session) ; piloté par `research/tools/ff1_rx_phone.sh` sans toucher l'écran.
- Sur PC : `tools/build-android-libs.sh` (30 symboles JNI) puis la chaîne Gradle complète
  réussissent ; **87 tests JVM, 0 échec** (31 nouveaux) ; lint 0 erreur ; politique APK : seule
  permission `CAMERA` ; script éprouvé contre un faux adb : **41 contrôles sur 41** (TEST).
- APK de débogage : `apps/android/app/build/outputs/apk/debug/app-debug.apk`, 22 302 311 octets,
  SHA-256 `e5220e909892752533111f440aec039890b0d4603bd1294583f21ee7f244a7da`.

### 12.1 Fils et chemin d'une image

```text
vq-ff1-camera   Camera2 : requêtes, résultats de capture, contrôle des verrous
vq-ff1-image    (THREAD_PRIORITY_DISPLAY) acquireNextImage en boucle
                 → nativeFastSubmitFrame(plan Y direct, rowStride, ts capteur, −1, pertes)  [n'attend jamais]
                 → Image.close() dans un finally
                       │ copie dans un tampon recyclé du pipeline natif (≈ 3,2 ms par image, TEST du 2026-12-05)
                       ▼
                pipeline natif : vq-ff1-front-K ×F, vq-ff1-etalonnage, vq-ff1-ldpc-K ×L, vq-ff1-ingest (vq-rx, disque)
vq-ff1-mesures  1 Hz : PowerManager, BatteryManager, mémoire, /proc/self/task → nativeFastSetDeviceState, ligne JSONL
interface       4 Hz : nativeFastSnapshotJson (aucune grandeur calculée côté Kotlin)
```

Fil des images (`FastCamera.onImages`) : aucune E/S, aucun appel bloquant ; seuls verrous : le
`synchronized` de quelques opérations de `FpsMeter` (cadence affichée), non disputé sauf lecture
à 1 Hz ; aucune allocation dans le code de l'application (compteurs atomiques préalloués ;
`Image.getPlanes()` du système alloue). Les images reçues avant la confirmation des verrous sont
fermées sans être soumises (`images_before_lock`). Le numéro d'image passé au natif est −1
(numérotation par la session) et les images perdues sont déduites des horodatages capteur
(`FrameGap` : `round(Δt / 33,33 ms) − 1`, même définition que `dropped_before` du labo) : le fil
n'attend jamais le `TotalCaptureResult` (le mode P0 attend jusqu'à 10 ms, `META_WAIT_MS`). Codes de
retour comptés par nom (`ACCEPTED`, `E_QUEUE_FULL`, …), durée de l'appel JNI (dernière et maximum).

### 12.2 Caméra : réglages repris du labo

Source : `research/lab/android/app/src/main/java/com/vorqalux/lab/CaptureEngine.kt` (`build`, `lockStep`,
`checkLock`, non modifié) et `research/reports/data/ff1_seanceB/F-r3/capture/stats.json` (`spec`,
`applied`, `effective_first`). Code : `camera/FastCameraPlan.kt` (choix, pur, testé) et
`camera/FastCamera.kt`.

| Réglage | Labo, séance B (F-r3) | Application, mode FF1 |
|---|---|---|
| Flux | YUV_420_888 3840 × 2160, 30 i/s, 6 images en vol | idem ; refus clair si la taille ou 30 i/s ne sont pas annoncés |
| Gabarit | `TEMPLATE_RECORD` | idem |
| Chauffe | 1 500 ms : AE auto (plage [30, 30]), AF continu vidéo, AWB auto | idem |
| Pose, ISO | AE OFF, 8 ms, ISO 110 demandés, `SENSOR_FRAME_DURATION` 33 333 333 ns | idem par défaut ; choix 4, 6, 8, 10 ms et ISO 50 à 320 ; bornés aux plages annoncées (note affichée) |
| Balance des blancs | verrouillée (`CONTROL_AWB_LOCK`) | idem |
| Mise au point | AF continu puis `AF_TRIGGER_START` (verrou) | idem ; bouton « Refaire le point » (CANCEL puis START) |
| Stabilisations, réduction de bruit, accentuation, distorsion | OFF | OFF quand annoncé, sinon défaut du gabarit et note |
| Flash, zoom | éteint, 1,0 | idem |
| Confirmation | ≥ 4 résultats conformes (pose ± 3 %, ISO ± 5 %, AF et AWB verrouillés), comptés seulement après la requête de verrouillage (`frameNumber > lockRequestFrame`), délai 3 s ; admission à partir de l'horodatage du résultat qui confirme | idem depuis la correction (`LockCheck`, `LockSettle` : les résultats des requêtes de chauffe encore en vol ne comptent pas ; les images d'horodatage antérieur au résultat qui confirme sont fermées sans être soumises) ; au-delà de 3 s : capture quand même à partir du dernier résultat reçu, avertissement affiché et tracé |
| Aperçu | TextureView ≤ 1920 × 1080, même rapport | idem, image ENTIÈRE affichée (cadrage, rien de rogné) |

Non vérifié : 30 i/s tenus en 3840 × 2160 AVEC l'aperçu actif (déjà relevé au budget de l'ADR)
et coût de la capture concurrente : c'est l'objet du banc avec caméra (§ 12.8, NOT RUN).

Erreur caméra (correction) : après `onDisconnected` (caméra prise par une autre application) ou
`onError` (dont `ERROR_CAMERA_IN_USE` à l'ouverture), trois nouveaux essais automatiques espacés
de 2, 4 et 6 s (caméra arrêtée puis relancée si la capture doit tourner), remis à zéro dès que
la capture tourne ; ensuite un message et le bouton « Relancer la caméra » (panneau de capture).
Permission refusée depuis l'écran rapide (correction) : message et bouton « Ouvrir les réglages
de l'application », comme le mode P0.

### 12.3 Écran

- Avant : réglages (pose, ISO, fils de front 2 ou 3, trace native), sessions FF1 persistées.
- Capture (paysage : aperçu à gauche, panneau à droite) : état `vq-rx`, cadence capteur ;
  fichier (nom, taille, octets prouvés par Merkle, chunks) ; débit utile instantané (5 s) et
  moyen, temps restant ; temps réel tenu ou non, états décodés et PERDUS (jamais vus, abandons
  par étage), blocs, images soumises / refusées / retirées / perdues par la caméra, écran
  accroché, occupation des files entrée / étalonnage / LDPC (moyenne / maximum / capacité),
  front p50 / p95 récents, fils occupés ; appareil : état et marge thermiques, batterie
  (niveau, température, tension, courant, source branchée `EXTRA_PLUGGED`, en charge), RSS et
  pic, Java et tas natif, cœurs CPU,
  pose et ISO réels, AF et AWB, phase de la caméra, noms des traces.
- Fin : « Fichier vérifié » (seulement si `PASS`, donc SHA-256 relu ; sinon « NON relu » en
  rouge), nom, taille, SHA-256 relu sur disque, débit moyen, états perdus,
  motif du natif ; export SAF avec relecture (fonction existante `SafExport`). Statut autre que
  `PASS` : « Fichier NON vérifié » et le motif.
- Limite : l'instantané FF1 ne porte aucune géométrie d'écran (pas de quadrilatère à dessiner,
  ni de pixels capteur par cellule) : le guide de cadrage de D6 se réduit à l'aperçu entier et au
  compte d'images accrochées (dette native, § 12.10).

### 12.4 Mesures de la directive (point F)

| Grandeur | Source | Où |
|---|---|---|
| Débit soutenu | instantané natif : `throughput.window` (5 s), `verified_bytes_per_s_avg`, `useful_kio_s_sensor` | écran ; trace native ; `receiver.*` de la trace de l'application |
| Files | `pipeline.queues` (capacité, max, moyenne), `frames.refused_queue_full`, `evicted_predicted_covered`, états perdus | idem |
| Chauffe | `PowerManager.currentThermalStatus` (API 29+), `getThermalHeadroom(10)` (API 30+ ; au plus 1 appel par seconde), température de la batterie ; `dumpsys thermalservice` avant et après chaque banc (script, lecture seule) | `thermal.*`, `battery.temperature_dc` ; `device` de l'instantané natif |
| Mémoire | RSS et pic (`/proc/self/status`, natif) ; tas Java (`Runtime`) ; tas natif (`Debug.getNativeHeapAllocatedSize`) ; PSS une seconde sur dix (`Debug.getPss`) | `memory.*` |
| Énergie | `BatteryManager` : `CURRENT_NOW`, `CURRENT_AVERAGE`, `CHARGE_COUNTER`, tension et température (`ACTION_BATTERY_CHANGED`), branchement `EXTRA_PLUGGED` ; CALCUL ∫ V·\|I\| dt (trapèzes) sur les seuls intervalles DÉBRANCHÉS, unité du courant vérifiée par le compteur de charge (correction) | `battery.*`, `energy_calc.*` ; bilan dans `rapport.json` |
| CPU | temps CPU du processus (`Process.getElapsedCpuTime`, cœurs sur 1 s) ; natif `cpu_time_ns`, `cpu_cores_1s` ; **par fil** : `/proc/self/task/<tid>/stat`, agrégé par nom (fils `vq…` et les 12 plus gourmands) ; images par cœur et fréquences (natif) | `cpu.*` |
| GPU | non sollicité (décodage FF1 entièrement sur CPU), non mesuré ; § 12.5 | `gpu.used = false` |

Fichiers : mode normal → `files/diagnostics/ff1-<date>.app.jsonl` (toujours) et
`ff1-<date>.trace.jsonl` (trace native, réglage, ≈ 36 Mio par heure) ; ils apparaissent dans
Réglages → traces (export SAF, suppression), comme ceux de P0. Banc →
`vq-bench/sorties/<id>/metriques.jsonl`, `trace.jsonl`, `rapport.json`. Aucune transmission.

**Branchement USB et énergie (correction).** Le courant lu est celui de la batterie : câble
branché, le chargeur fournit une partie ou la totalité de la consommation. « Branché » se lit
désormais dans `EXTRA_PLUGGED` (≠ 0), transmis au natif (`device.plugged`) et affiché ; plus dans
`isCharging()`, qui reste faux sur un téléphone branché dont la charge est suspendue (protection
de la batterie à 85 %) et ne servait qu'à l'avertissement. L'intégrale `energy_calc` ne compte
que les intervalles DÉBRANCHÉS aux deux bornes (sans source, |I| est le courant de décharge quel
que soit le signe du constructeur ; un courant de charge n'est jamais compté comme
consommation) ; branché, l'intervalle va dans `plugged_s`. L'unité de `CURRENT_NOW` (µA en
principe, mA sur une partie des Samsung) est vérifiée sur les mêmes intervalles : charge intégrée
Σ|I|·dt (en supposant des µA) rapportée à la baisse de `CHARGE_COUNTER` ; rapport entre 0,5 et 2
→ facteur 1 ; entre 0,0005 et 0,002 → facteur 1 000 ; sinon, ou baisse du compteur inférieure à
2 mAh, facteur `null` et énergie `null` avec son motif (`energy_calc.null_reason`). Champs :
`joules`, `mean_w`, `null_reason`, `joules_if_ua`, `current_unit_factor`, `current_unit_ratio`,
`counter_drop_uah`, `covered_unplugged_s`, `plugged_s`, `uncovered_s` ; bilan du banc :
`branchement_debut`/`fin`, `courant_facteur_unite`, `energie_calc_motif_null`… ; le résumé de
`research/tools/ff1_rx_phone.sh` imprime le branchement au début et à la fin et le facteur d'unité.
Conséquence : les bancs pilotés par adb (branchés) donnent une énergie `null` « branché pendant
toute la mesure » ; seule `bench … --sans-attente` (lancer, débrancher pendant la mesure,
rebrancher, `pull`) donne des joules.

### 12.5 GPU : ce qu'un portage demanderait (CALCUL d'ordre de grandeur, rien de réalisé)

- Part portable : les étages réguliers du front, recalage (≈ 13 ms par image sur un fil de PC) et
  échantillonnage (≈ 12 ms ; 1,12 M cellules par image, soit 33,6 M cellules/s à 30 i/s) ; la
  détection et le suivi des marqueurs (branchements, composantes) et le LDPC (lots, itérations
  variables) s'y prêtent mal. Au mieux ≈ 25 / 33 ≈ 3/4 du front, soit de l'ordre d'un cœur moyen
  du S24+ (front 44 à 49 ms par image sur ces cœurs, TEST du 2026-12-05) sur les ≈ 2,06 fils
  occupés mesurés.
- Données : 8,29 Mo de plan Y par image, ≈ 249 Mo/s à 30 i/s ; sans copie seulement en important
  le tampon de l'`ImageReader` (`HardwareBuffer`, usage GPU, `ImageReader.newInstance(…, usage)`
  API 29+) dans Vulkan (`VK_ANDROID_external_memory_android_hardware_buffer`).
- Calcul : ≈ 50 opérations par cellule (homographie, interpolation, seuils) → ≈ 1,7 GFLOP/s, très
  en deçà de la capacité d'un GPU mobile ; le coût réel serait la latence de soumission et la
  synchronisation (une file de commandes par image), non le calcul.
- Prix : un back-end Vulkan compute (Rust : liaison Vulkan nouvelle, donc dépendance ou FFI
  `unsafe` étendue, exclues ici), des noyaux en flottant dont les résultats ne seraient plus
  identiques au bit près au PC (l'empreinte `empreinte_decodage` deviendrait inutilisable comme
  preuve d'identité, sauf arithmétique entière), et une mesure d'énergie pour savoir si le GPU
  coûte moins que le cœur libéré. Le pipeline CPU tient déjà la cadence nominale au banc du
  2026-12-05 : le GPU n'est pas nécessaire au débit ; il ne se justifierait que par la chaleur ou
  l'énergie, à mesurer d'abord (§ 12.8).

### 12.6 Banc embarqué (débogage seulement)

`src/debug/` (activité `com.vorqalux.receiver.bench.BenchActivity`, déclarée par
`src/debug/AndroidManifest.xml`, protégée par `android:permission="android.permission.DUMP"` :
le shell adb la détient, aucune application tierce). La variante de publication ne compile pas
`src/debug` : `assembleRelease` ne liste que `MainActivity` et ses dex ne contiennent aucune
référence `Lcom/vorqalux/receiver/bench/` (65 dans l'APK de débogage ; TEST,
`data/ff1_L8/application_construction.txt`). L'activité garde l'écran allumé, s'affiche au-dessus
de l'écran verrouillé (la caméra exige le premier plan), lance `vq-rejeu`, écrit, puis se ferme.

| Extra | Rôle |
|---|---|
| `--es vq_rejeu NOM` | jeu `vq-bench/jeux/NOM/` du stockage externe propre (repli : stockage interne, copié par `run-as`) ; nom simple, aucun chemin |
| `--ei vq_secondes S` | durée du rejeu (0 = un passage) ; en boucle, `back_tolerance` = 4 est posé seul (§ 8.4) |
| `--ef vq_vitesse V` | 1 = horodatages capteur ; 0 = sans cadence |
| `--ez vq_camera true` | caméra 4K FF1 en marche pendant le rejeu, images fermées sans être soumises |
| `--ez vq_strict true` | file d'entrée 64, dégradation coupée (identité, mêmes réglages que `fast-phone.sh`) |
| `--ez vq_reel true` | essai réel : la caméra alimente la session ; arrêt au fichier vérifié ou après `vq_secondes` |
| `--es vq_config JSON` | fusionné dans la configuration native (épinglage, `expect_sha256`…) |
| `--es vq_id ID`, `--ez vq_empreinte`, `--ez vq_preparer true` | dossier de sortie ; empreintes ; création des dossiers seulement |

Tout autre `vq_*` est refusé (faute de frappe), comme les valeurs absurdes. Rejeu : plans Y
projetés en mémoire (`FileChannel.map`, tampons directs, repli : lecture) et préchargés avant le
départ, puis soumis par un fil de même priorité que le fil des images, aux mêmes numéros et
horodatages que `vq_ffi_fast_replay` sur PC (tour k : index + k × 26, horodatage + k × durée du
jeu) ; consentement `first`, empreintes. Les plans comptent dans la RSS (extrait : 215 654 400
octets, CALCUL). Sorties : `etat.json`, `trace.jsonl` (native), `metriques.jsonl`
(application), `rapport.json` (écrit en dernier : paramètres, jeu, configuration native,
rejeu ou essai réel (tours, codes, retard de soumission max et moyen, appel JNI max), caméra (
plan, verrous, compteurs), mesures (thermique, marge, batterie, compteur de charge, énergie
CALCUL, CPU), bilan complet de `nativeFastFinalize`). Jeux préchargeables ≤ 2 Gio.

### 12.7 Tests sur PC et en JVM (TEST)

- `tools/build-android-libs.sh` (avec `CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=8`) : 30 symboles
  JNI sur 30 pour arm64-v8a et x86_64, segments LOAD ≥ 16 Kio, aucune importation réseau ;
  arm64 : 2 750 888 octets, SHA-256 `2926404a431e4f808bcd11ea1860190fcc70a9b88f66f18a56011c4ded37c9ba`.
- `./gradlew --offline --max-workers=2 lint testDebugUnitTest assembleDebug checkDebugApkPolicy` :
  succès ; lint 0 erreur, 2 avertissements préexistants (`OldTargetApi`, `ChromeOsAbiSupport`) ;
  permissions du manifeste fusionné et de l'APK : `CAMERA` (+ la permission de signature
  d'androidx déjà admise), aucune permission réseau ; `.so` non compressées, `zipalign -P 16` OK.
- 87 tests JVM, 0 échec. Nouveaux : `FastLogicTest` (20 : configuration native et garde-fous,
  fusion de `vq_config`, état de l'appareil, codes, plan caméra contre des capacités du type
  S24+ et refus, tolérances des verrous, écarts d'horodatage, lecture de `/proc/…/stat`, CPU par
  fil, intégration d'énergie, analyse des VRAIS bilans natifs `natif_extrait_strict.json` et
  `natif_extrait_x1_12tours.json` et d'une ligne de trace, libellés, ligne de mesure) ;
  `BenchLogicTest` (11, src/testDebug : extras, refus de chemins et de valeurs absurdes,
  configuration du banc, essai réel, VRAIS `meta.json` et `frames.jsonl` de l'extrait F-r3,
  calendrier et boucles).
- Après correction : voir § 15 (tests JVM ajoutés : énergie débranchée et unité, branchement,
  `LockSettle`).
- `bash apps/android/tools/test_ff1_rx_phone.sh` : 41 contrôles sur 41 (44 après correction :
  campagne dont l'envoi échoue → téléphone nettoyé, `FAKE_FAIL_PUSH=1`) contre le faux adb
  `apps/android/tools/fake_adb_rx.sh` (`data/ff1_L8/application_script_faux_adb.txt`). Le faux adb
  du banc natif (`crates/fast/devbench/tests/fake_adb.sh`) n'était pas praticable : il ne simule
  ni `install`, ni `am start`, ni `/sdcard/Android/data`, et `crates/fast` est gelé.
- Non testé sans appareil : le code Camera2, l'activité du banc et l'interface Compose (aucun
  test instrumenté), le comportement réel de `adb push` vers `Android/data` et de la permission
  `DUMP` sur Android 17.

### 12.8 Commandes pour l'orchestrateur (téléphone branché ; NOT RUN)

Depuis `cd /d/dev/VORQALUX/VORQALUX_V3`. Sorties : `D:/dev/VORQALUX/work/ff1/L8/android/phone/<date>/`
(journal, `rapport.json`, traces, relevés, `resume.txt`) ; numéro de série masqué partout.

0. Si `crates/` a changé depuis la construction du § 15 (bibliothèque et APK reconstruites à la
   correction) : `CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=8 bash
   tools/build-android-libs.sh && (cd apps/android && ./gradlew --offline --max-workers=2
   testDebugUnitTest assembleDebug checkDebugApkPolicy)` : sans téléphone.
1. **Tout d'un coup** (≈ 12 min + envoi de 206 Mio) :
   `bash research/tools/ff1_rx_phone.sh campagne` = étapes 2 à 7 puis `clean --sorties` ; code 0 si tout est
   rapatrié et l'empreinte du rejeu strict identique au PC.
2. `bash research/tools/ff1_rx_phone.sh install`, installe l'APK de débogage (`-g` : CAMERA), crée les
   dossiers du banc.
3. `bash research/tools/ff1_rx_phone.sh push` : pousse l'extrait F-r3 (26 images 4K, 206 Mio).
4. `bash research/tools/ff1_rx_phone.sh bench 0 0 non --strict --expect-decode 5062269c0c5cacafef24e221531013f615e5da0b25f237fbdd87ea180ab5d752`
   vérifie l'**identité** du décodage dans l'application (ART, JNI réel) avec le PC : 17 états,
   1 003 blocs, empreinte identique, sinon code 4.
5. `bash research/tools/ff1_rx_phone.sh bench 120 1 non`, **sans caméra**, cadence nominale : tenue,
   états perdus, files, retards par étage, soumission JNI, RSS, CPU par fil, à comparer au banc en
   ligne de commande du 2026-12-05 (front p50 32,6 ms, 2,06 fils) : surcoût de l'application.
6. `bash research/tools/ff1_rx_phone.sh bench 120 1 oui` : **avec la caméra 4K et l'aperçu** (images
   jetées) : même mesure ; l'écart 6 − 5 est le **coût de la capture concurrente** (CPU, chauffe,
   files, cadence caméra `fps_64`, verrous confirmés).
7. `bash research/tools/ff1_rx_phone.sh bench 300 1 oui`, **5 minutes** : tenue dans la durée, montée
   thermique et marge, mémoire (fuite éventuelle du canal d'événements, § 9.3), durée du relevé
   des compteurs (`pipeline.stats_refresh_ms_max`) et pire soumission (`latency_ms.submit.max`) ;
   énergie `null` (branché).
8. Facultatif : marge, `bench 120 1.25 oui` puis `bench 120 1.5 oui` ; épinglage (plan à fixer
   d'après `cpu.frames_by_core` de 5 et 6 ; EXEMPLE) :
   `bench 120 1 oui --config '{"pin_front":[7,8,9],"pin_ldpc":[4,5],"pin_calib":[6]}'` ;
   énergie câble débranché : `bench 300 1 oui --sans-attente --id energie1`, débrancher ≈ 9 min,
   rebrancher, `pull energie1` ; **tenue longue** (relevé des compteurs de `vq-fast` dont la copie
   grandit, § 9.2b) : `bench 3600 1 oui --id tenue1h` (≈ 1 h, branché).
9. **Essai réel devant l'écran** (téléphone posé sur son support, paysage, ≈ 27 cm comme la
   séance B, écran émetteur du PC) : sur le PC, `vorqalux-tx send <fichier> --profile fast --code 3
   --hold 8 --loop --duration 600 --display 1` (réglage de F-r2 ; SHA-256 du fichier noté) ; sur le
   téléphone : `bash research/tools/ff1_rx_phone.sh reel 600 --config '{"expect_sha256":"<64 hex>"}'`.
   **MESURE** : fichier reconstruit et SHA-256 relu, débit utile, tenue, chauffe et coût réels,
   caméra et pipeline ensemble. Cadrage préalable : lancer l'application (« Rapide (FF1) ») pour
   voir l'aperçu, puis la quitter. Puis, à la main, l'essai dans l'interface (mêmes réglages) et
   une coupure : quitter pendant la réception, relancer, vérifier la reprise
   (`throughput.resumed_verified_bytes`) ; et une pause : « Pause » puis « Reprendre » (ou passage
   en arrière-plan) : `pipeline.segments` = 2, temps réel toujours « tenu », aucun état perdu dû
   à la pause. Traces de l'interface :
   `adb exec-out run-as com.vorqalux.receiver cat files/diagnostics/<trace>` (APK débogable).
10. `bash research/tools/ff1_rx_phone.sh clean --sorties` : supprime du téléphone jeux et sorties, vérifie.

Codes : 0 mesure complète (lire « temps réel TENU » ou non dans le résumé) ; 1 étape en échec ;
3 prérequis ; 4 rapport en échec ou empreinte différente ; 5 nettoyage non vérifié ou numéro de
série retrouvé ; 64 usage. `--dry-run` imprime les commandes sans rien exécuter.

### 12.9 NOT RUN

Tout ce qui demande l'appareil : installation et lancement de l'application FF1, Camera2 4K à
30 i/s avec aperçu, confirmation des verrous, coût de la capture concurrente, tenue du pipeline
dans l'application (sans et avec caméra, 5 minutes), identité du décodage sous ART, chauffe,
marge thermique, mémoire, énergie, CPU par fil, essai réel devant l'écran, reprise après
fermeture sur l'appareil, comportement de `adb push` vers `Android/data` et de la protection
`DUMP` sur Android 17. Émulateur : non lancé (aucune caméra 4K, et `adb` exclu de cette étape).

### 12.10 Dettes et réserves (application)

1. `libvq_ffi.so` est construite avec les sources de `vq-fast`, `vq-rx` et `vq-softfec` du
   moment, que d'autres lots modifient : refaire l'étape 0 du § 12.8 quand ces lots sont figés
   (bibliothèque et APK reconstruites à la correction, § 15).
2. Instantané FF1 sans géométrie d'écran ni pixels par cellule : guide de cadrage de D6 absent
   (dette native : exposer coins et échelle dans `FastSnapshot`).
3. Aucune suppression des sessions FF1 depuis l'interface (liste seulement) ; le magasin
   `files/receiver-ff1` se vide par l'effacement des données de l'application.
4. Fil des images : `FpsMeter` prend un verrou de quelques opérations (cadence affichée).
5. `android.permission.DUMP` supposée détenue par le shell : si `am start` répond « Permission
   Denial », retirer l'attribut de `src/debug/AndroidManifest.xml` et reconstruire.
6. `adb push` vers `/sdcard/Android/data/…` peut être refusé selon la version d'Android : repli
   automatique par `run-as` vers le stockage interne (éprouvé contre le faux adb seulement).
7. Le jeu rejoué occupe la mémoire (≈ 206 Mio pour l'extrait) : la RSS du banc n'est pas celle
   de l'application en réception réelle ; comparer les deltas, ou l'essai réel.
8. Énergie : branché, le courant de batterie n'est pas la consommation (énergie `null` depuis la
   correction) ; unité de `CURRENT_NOW` vérifiée par le compteur de charge seulement si celui-ci
   baisse d'au moins 2 mAh pendant les intervalles débranchés ; `getThermalHeadroom` limité à un
   appel par seconde.
9. Trace de l'application toujours écrite en mode FF1 (quelques Kio par seconde, ordre de
   grandeur non mesuré) ; trace native sur réglage (≈ 36 Mio/h).
10. Les dettes 9.4 (`EXPECTED_JNI`) et « NativeCore ABI 2 dans l'application » de l'étape 1 sont
    soldées.
11. Écart de procédure : `sed -i` employé une fois sur un fichier que je venais de créer
    (`research/reports/data/ff1_L8/application_construction.txt`, LF), sans dommage ; le fichier a été
    régénéré ensuite par un script Python.

### 12.11 Fichiers (partie application)

- Nouveaux : `apps/android/app/src/main/java/com/vorqalux/receiver/{core/FastModels.kt,
  core/FastDisplay.kt, camera/FastCameraPlan.kt, camera/FastCamera.kt, engine/FastEngine.kt,
  engine/DeviceMetrics.kt, ui/FastViewModel.kt, ui/FastScreen.kt}` ;
  `apps/android/app/src/debug/{AndroidManifest.xml, java/com/vorqalux/receiver/bench/
  {BenchActivity,BenchLogic,BenchRunner}.kt}` ; tests `src/test/…/FastLogicTest.kt`,
  `src/testDebug/…/bench/BenchLogicTest.kt` et leurs pièces (`native-fixtures/fast_*.json`,
  `bench-fixtures/extrait/{meta.json,frames.jsonl}`) ; `apps/android/tools/{fake_adb_rx.sh,
  test_ff1_rx_phone.sh}` ; `research/tools/ff1_rx_phone.sh`.
- Modifiés : `apps/android/app/src/main/java/com/vorqalux/receiver/{MainActivity.kt,
  core/NativeCore.kt (copie ABI 2), ui/AppViewModel.kt (Screen.FAST), ui/Screens.kt}`,
  `apps/android/README.md`, `tools/build-android-libs.sh` (`EXPECTED_JNI=30`). Fins de ligne
  d'origine conservées (CRLF pour les trois fichiers Kotlin qui l'étaient).
- Pièces : `research/reports/data/ff1_L8/application_construction.txt`,
  `application_script_faux_adb.txt`.

## 13. Corrections après relecture

Deux relectures adverses (partie native, partie application) ont relevé 14 constats ; aucun
n'était bloquant. Chacun a été corrigé ou, pour la part qui touche une crate gelée, atténué
localement et consigné. Les tests cités sont des TEST sur PC ; rien n'a tourné sur le
téléphone (NOT RUN).

| # | Constat | Gravité | Suite donnée |
|---|---|---|---|
| N1 | Le fil caméra peut attendre derrière la copie périodique des compteurs de `vq-fast`, qui grandit avec la durée ; `vq-ffi` tenait en plus son verrou pendant l'extraction | important | **Corrigé dans `vq-ffi`, reste une dette de `vq-fast`.** Le verrou du pipeline n'est plus tenu que pendant `Ff1Realtime::stats` (copie) ; cumul, extraction et libération de la copie hors verrou ; lectures `/proc` et `/sys` avant tout verrou. Période adaptative : ≥ 1 s, ≥ 500 × la durée du dernier relevé, ≤ 30 s (test `stats_period_grows_with_the_copy_cost`). Publiés : `stats_refresh_ms_max`, `stats_period_ms`, `latency_ms.submit.max`. Tenue d'1 h ajoutée aux commandes (§ 12.8). La copie elle-même reste sous le verrou interne de `vq-fast` que le fil caméra prend aussi (crate gelée) : dette § 9.2b (accesseur des seuls compteurs, retards bornés). Le `RwLock` proposé est impossible sans `unsafe` : `Ff1Realtime` n'est pas `Sync` (récepteur `mpsc`) |
| N2 | `nativeFastFinalize` pouvait rendre `PASS` sans avoir relu le SHA-256 | important | **Corrigé.** Fonction pure `file_verdict` : avec relecture demandée, relecture impossible → `FAIL` « fichier publié mais NON relu ». Le `PASS` « calculé par vq-rx » reste réservé au chemin interne de fermeture, jamais rendu à l'application. Tests : `pass_requires_the_reread_sha256_when_finalization_asks_for_it`, et `fast_lifecycle::finalize_never_passes_without_rereading_the_published_file` (fichier publié puis supprimé → `FAIL`). Écran de fin : « SHA-256 NON relu » en rouge si jamais absent |
| N3 | `unsafe` nouveau hors de `jni_api.rs` (`affinity.rs`), contraire à la règle 9 | important | **Corrigé.** Les deux appels système sont en fin de `jni_api.rs` (`sys_pin_current_thread`, `sys_current_cpu`, `pub(crate)`, justification SAFETY) ; `affinity.rs` est du code sûr, sans `allow(unsafe_code)` (masque testé : `mask_sets_one_bit_per_core`). Clippy Android aarch64 propre. Seule autre exception : `sysprobe.rs`, antérieure au lot |
| N4 | Après pause et reprise, le trou de compteur d'états est compté comme perte (`realtime_held` faux, « NON TENU ») ; `vq-rx` en pause jette les états encore dans le pipeline | important | **Corrigé.** Segments de pipeline : la pause arrête le segment (images en file et états ouverts décodés), tout est ingéré avant la mise en pause de `vq-rx` ; la reprise démarre un pipeline neuf, compteurs cumulés (`merge_stats`, `pipeline.segments`). Le numérotage caméra repart sans perte déduite. Une image soumise pendant le retrait reçoit `E_PAUSED`. Test (f) `pause_then_resume_drops_nothing_and_counts_no_lost_state` : 0 état jamais vu, `realtime_held` vrai, aucun « NON TENU », `PASS` |
| N5 | (a) le verdict ignorait `expect_sha256` ; (b) en mode `first`, une session reprise automatiquement pouvait être remplacée par un autre manifeste | mineur | **Corrigé.** (a) `expect_sha256` s'applique au verdict, même règle que `sha_verdict` de la CLI (test `expect_sha256_applies_to_the_final_verdict`). (b) La session rattachée sans confirmation est retenue (`confirmed`) ; si elle ne passe pas les filtres, l'événement `resumed_outside_filters` est émis |
| N6 | État `AWAIT_CONFIRMATION` affiché pour un manifeste écarté, ou après la publication | mineur | **Corrigé.** `display_state` (règle de P0) : un manifeste en attente déjà écarté ramène l'état de la session active, et n'est plus rendu dans `pending_manifest`. Kotlin : `isVerifiedComplete` reste vrai si un fichier est publié et qu'un nouveau manifeste attend. Le cas « A publié puis B en attente en mode `manual` » garde `AWAIT_CONFIRMATION`, voulu : l'utilisateur décide pour B |
| N7 | Destruction plus lourde qu'annoncé (publication, SHA-256, confirmation) ; `runBlocking` dans `onCleared` sur le fil principal | mineur | **Corrigé.** `close_flush` : décodages en cours terminés et `fsync`, sans publication ni consentement. Application : `NativeCloser`, un fil de fond ; l'ouverture suivante attend la fin de la fermeture, 30 s au plus. Documenté dans `NativeCore.kt` (les deux copies identiques) |
| N8 | Verrous tenus pendant des E/S : lectures `/proc` et `/sys` sous le verrou des compteurs ; trace, `fsync` et publication sous le verrou de l'ingestion | mineur | **Corrigé en partie.** Lectures `/proc` et `/sys` faites hors verrou (`IoReading`). Trace, `fsync` et publication restent sous le verrou de l'ingestion. Le fil caméra n'est pas concerné, et l'application lit l'instantané hors du fil principal. Dette § 9.8, à mesurer sur l'appareil (`latency_ms.ingest.max`) |
| N9 | Le test d'allocation ne séparait pas `vq-ffi` de `vq-fast` | mineur | **Corrigé.** Même séquence soumise à `Ff1Realtime::submit` seul puis à `FastSession::submit` (40 images acceptées avant la fenêtre). Égalité EXACTE exigée : 1 allocation de 512 o dans les deux cas (TEST) |
| A1 | Énergie et « en charge » trompeurs : `isCharging`, \|I\| intégré branché, unité de `CURRENT_NOW` non vérifiée | important | **Corrigé.** « Branché » vient d'`EXTRA_PLUGGED`, transmis au natif (`DeviceState.plugged`) et affiché. Intégration limitée aux intervalles débranchés aux deux bornes. Unité vérifiée par `CHARGE_COUNTER` (facteur 1, 1 000 ou `null`) ; énergie `null` avec motif sinon. Résumé du script : branchement au début et à la fin, facteur d'unité. Tests JVM `energyIsIntegratedOnlyOverUnpluggedReadIntervalsWithACheckedUnit`, `pluggedSourceIsReadFromExtraPluggedNotFromIsCharging` |
| A2 | Confirmation des verrous différente du labo : résultats de chauffe comptés, images antérieures soumises | mineur | **Corrigé.** `LockSettle` ne compte que les résultats de numéro supérieur au dernier reçu au verrouillage (labo : `checkLock`). Admission à partir de l'horodatage `SENSOR_TIMESTAMP` du résultat qui confirme ; au délai, du dernier résultat reçu. Test `lockSettleIgnoresResultsOfRequestsIssuedBeforeTheLock`. Ligne du § 12.2 corrigée |
| A3 | Une erreur caméra était définitive sans intervention | mineur | **Corrigé.** Trois nouveaux essais automatiques, espacés de 2, 4 et 6 s, puis message et bouton « Relancer la caméra ». Sans test instrumenté : NOT RUN sur l'appareil |
| A4 | Permission refusée sans retour en mode rapide | mineur | **Corrigé.** Message, et bouton « Ouvrir les réglages de l'application » (`openAppSettings`, comme P0) |
| A5 | La campagne pouvait laisser jeu partiel et `pret.json` sur le téléphone | mineur | **Corrigé.** `campagne_abort` : nettoyage `clean --sorties` après un échec d'installation ou d'envoi (sauf prérequis absent ou usage), journalisé. Faux adb : `FAKE_FAIL_PUSH=1`, trois contrôles de plus (44 sur 44) |

Écart de procédure du correcteur, sans conséquence sur le dépôt : une commande `sed -i` mal
formée, visant `/dev/null`, a été tapée une fois. `sed` l'a refusée (« not a regular file ») et
aucun fichier n'a été modifié. Toutes les modifications de fichiers existants ont été faites par
remplacement exact (outil d'édition ou script Python), en conservant les fins de ligne.

## 14. Texte proposé pour l'ADR 0012, « Précisions du lot L8 » (non inséré)

> ## Précisions du lot L8 (2026-12-05)
>
> Ajout du lot L8 : récepteur FF1 temps réel dans la bibliothèque native Android et dans
> l'application. Les décisions ci-dessus ne sont pas réécrites. Preuves :
> `research/reports/FF1_L8_android.md` (ses § 13 et 15 priment sur le reste), pièces
> `research/reports/data/ff1_L8/`. **Toute la partie native et applicative a été validée sur PC
> (TEST, REJEU, SIMULATION). Sur le téléphone, rien n'a tourné par l'application : NOT RUN.**
> Seule mesure sur l'appareil : le banc en ligne de commande du 2026-12-05.
>
> | Point de l'ADR | Précision ou contradiction | Preuve |
> |---|---|---|
> | D6 : récepteur temps réel sur l'appareil | `vq_ffi::session::fast::FastSession`, en Rust sûr, possède `Ff1Realtime` et le transport de P0 inchangé (`Ff1Ingest` → `vq_rx::Receiver` persistant, reprise, SHA-256 relu). Interface JNI ABI 2 : 11 fonctions `nativeFast…`, 30 symboles. Décodage identique au PC au bit près sur l'extrait F-r3 (trois empreintes), par Rust et par JNI depuis la JVM du PC | rapport § 0, § 1, § 7 (REJEU) |
> | D6, règle (1) : le fil caméra n'attend jamais | La soumission prend deux verrous courts. Elle n'ajoute aucune allocation à celles de `vq-fast` : égalité exacte des comptes. Le relevé des compteurs de `vq-fast` recopie ses échantillons de retards sous un verrou que le fil caméra prend aussi : `vq-ffi` borne ce coût par une période adaptative (verrou tenu ≤ 0,2 % du temps) et le publie. Dette de `vq-fast` : accesseur des seuls compteurs | rapport § 4, § 9.2b, § 13 N1 et N9 (TEST, CALCUL) |
> | Pertes du temps réel (`states_lost`) | Une pause de l'application n'est pas une perte. La pause vide et arrête le pipeline, et ingère tout avant de suspendre `vq-rx`. La reprise démarre un pipeline neuf, compteurs cumulés par segment | rapport § 4, § 13 N4 (TEST) |
> | Vérification du fichier | `PASS` exige le SHA-256 RELU sur disque égal au manifeste, et à `expect_sha256` s'il est donné ; relecture impossible : `FAIL` | rapport § 5, § 13 N2 et N5 (TEST) |
> | Règle de code natif | Aucun `unsafe` hors de `jni_api.rs`. L'épinglage par étage et la sonde du cœur appellent les deux appels système qui y sont placés | rapport § 4, § 13 N3 |
> | Capture | Séquence du labo des séances réussies : 3840 × 2160 à 30 i/s, pose 8 ms, ISO 110, AWB et AF verrouillés, traitements coupés. Verrous confirmés comme `checkLock` : résultats postérieurs au verrouillage seulement, admission à partir du résultat qui confirme | rapport § 12.2, § 13 A2 (TEST de la logique ; caméra NOT RUN) |
> | Directive du 2026-12-05, point F (budget réel sur Android) | Mesures prêtes, une fois par seconde : débit soutenu, files, chauffe, mémoire, CPU par fil, cœur par image, fréquences, durée du relevé. L'énergie est un CALCUL sur les seuls intervalles débranchés (`EXTRA_PLUGGED` = 0), unité du courant vérifiée par le compteur de charge, sinon `null` motivé. GPU non sollicité. **Aucune de ces grandeurs n'est encore mesurée dans l'application** : commandes au § 12.8 (identité, sans et avec caméra, 5 min, 1 h, énergie débranchée, essai réel) | rapport § 12.4, § 12.8, § 13 A1 |
> | PARAMÈTRES de D6 | Inchangés : 2 fils de front (3 tenus au banc du 2026-12-05), 1 étalonnage, 2 LDPC, files 3 / 4 / 4. Épinglage à fixer d'après `cpu.frames_by_core` mesuré dans l'application (plan d'exemple seulement) | rapport § 2, § 12.8 |

## 15. Validation finale après correction (TEST et REJEU sur PC ; téléphone NOT RUN)

Pièce : `research/reports/data/ff1_L8/correction_validation.txt`. Journaux complets hors dépôt :
`D:/dev/VORQALUX/work/ff1/L8/correcteur/`.

| Commande | Résultat |
|---|---|
| `cargo fmt -p vq-ffi -- --check` | propre |
| `cargo clippy -p vq-ffi --lib --offline --target aarch64-linux-android -- -D warnings` | propre (les appels système de `jni_api.rs` compilés pour Android) |
| `cargo clippy --workspace --all-targets --offline -- -D warnings` (cible `.target/main`) | propre |
| `cargo test --workspace --offline --no-fail-fast -j 8 -- --test-threads=8` (cible `.target/main`) | **731 réussis, 0 échec, 17 ignorés** (avant le lot L8 : 705 / 0 / 17 ; étape 1 : + 18 ; correction : + 8). Dont `vq-ffi` : 61 / 0 / 1, l'ignoré étant antérieur au lot |
| `CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=8 bash tools/build-android-libs.sh` | code 0. arm64-v8a : 2 762 592 octets, SHA-256 `06856872b32225b2fe1d36daedf0c3b87edb3d949754ed70d8c19fc1eb2b6181`. x86_64 : 3 166 256 octets. 30 symboles JNI sur 30, segments LOAD ≥ 16 Kio, aucune importation réseau |
| `cd apps/android && ./gradlew --offline --max-workers=2 lint testDebugUnitTest assembleDebug checkDebugApkPolicy` | BUILD SUCCESSFUL ; lint : 0 erreur, 2 avertissements antérieurs (`OldTargetApi`, `ChromeOsAbiSupport`) ; **89 tests JVM, 0 échec** (87 + 2) ; permissions `CAMERA` (+ permission de signature d'androidx déjà admise), aucune permission réseau ; `.so` non compressées ; `zipalign -P 16` OK |
| APK de débogage `apps/android/app/build/outputs/apk/debug/app-debug.apk` | 22 335 559 octets, SHA-256 `2d1631f988e058a9a7f9fb82c4b8d33c5852d73dc18fbedd65c18ac7099b4cb6` (hors dépôt suivi) |
| `bash apps/android/tools/test_ff1_rx_phone.sh` (faux adb) | 44 réussis, 0 en échec |
| `vq_ffi_fast_replay` release, extrait F-r3, réglages stricts, sans cadence (REJEU) | 17 états, 1 003 / 1 003 blocs ; `empreinte_decodage` `5062269c…`, `empreinte_blocs` `cb677edb…` et `empreinte_etats` `e1b53c5f…` **IDENTIQUES** à la référence du PC (le décodage n'a pas changé) |
| `vq_ffi_fast_replay` release, ×1, 12 tours, réglages par défaut (REJEU, PC chargé par d'autres lots) | temps réel **TENU** : 182 états, 10 738 / 10 738 blocs, 0 état perdu, 22 abandons aux jointures comme avant ; 1 segment ; relevé des compteurs 1,53 ms (max 1,53 ms), période 1 s ; soumission p95 3,0 ms, max 6,3 ms ; front p50 46,3 / p95 104,3 ms ; 2,19 fils occupés. Le front est plus lent que les 34,4 / 77,5 ms de l'étape 1 sur la même machine : machine chargée, écart non attribué, pas une mesure du téléphone |
| `FastJniHarness` sur la JVM du PC (DLL release, extrait) | 33 contrôles ok, `RESULT PASS`, `empreinte_decodage` identique. Il exerce aussi la pause, devenue bloquante, et la reprise, qui démarre un pipeline neuf, à travers le vrai JNI |
| `bash crates/ffi/tools/fast-phone.sh prepare`, puis `run --dry-run` | préparation refaite pour les sources corrigées (empreinte `e9892ce3ff541498`, égale à celle du dépôt) : binaires aarch64, 30 symboles JNI, LOAD ≥ 16 Kio, aucune importation réseau, dex du banc ; dry-run code 0, aucune commande adb exécutée |
| `bash research/tools/ff1_rx_phone.sh campagne --dry-run` | code 0, aucune commande adb exécutée |
| `git diff --stat` comparé à `git diff --ignore-cr-at-eol --stat` | identiques : aucun fichier ne change seulement par ses fins de ligne. Fins de ligne d'origine conservées : CRLF pour `MainActivity.kt`, `Screens.kt`, `AppViewModel.kt` et `crates/ffi/Cargo.toml`, LF ailleurs. Fichiers nouveaux en LF |
| Cargo.lock | seul celui du dépôt est modifié : `vorqalux` et `vq-fast` dans les dépendances de `vq-ffi`. Aucun `Cargo.lock` non suivi |

`crates/fast/labreplay/src/main.rs` apparaît modifié dans `git status` : la modification vient
d'un autre lot. Le correcteur n'a modifié aucun fichier de `crates/fast`, `softfec`, `sched`, `rx`,
`phy`, `wire` ni `content`.

### Commandes pour l'orchestrateur, téléphone branché (NOT RUN ici)

Depuis `cd /d/dev/VORQALUX/VORQALUX_V3`, dans cet ordre :

1. `bash crates/ffi/tools/fast-phone.sh run --seconds 300` : cœur natif sans caméra, environ
   10 min. Étapes : banc JNI sous ART, identité stricte, ×1 sur 12 tours, tenue de 300 s. Ajouter
   `--pin-config '{"pin_front":[7,8,9],"pin_ldpc":[4,5],"pin_calib":[6]}'` seulement comme
   EXEMPLE d'épinglage.
2. `bash research/tools/ff1_rx_phone.sh campagne` : application, environ 12 min plus l'envoi de 206 Mio.
   Étapes : installation, envoi de l'extrait, identité sous ART, 120 s sans caméra, 120 s avec
   caméra, 300 s avec caméra, nettoyage.
3. Facultatif :
   - tenue longue : `bash research/tools/ff1_rx_phone.sh bench 3600 1 oui --id tenue1h` ;
   - énergie, câble débranché : `bash research/tools/ff1_rx_phone.sh bench 300 1 oui --sans-attente --id energie1`,
     débrancher environ 9 min, rebrancher, puis `bash research/tools/ff1_rx_phone.sh pull energie1` ;
   - marge : `bench 120 1.25 oui`.
4. Essai réel (MESURE) : § 12.8, étape 9, en vérifiant aussi une pause et une reprise.
5. `bash research/tools/ff1_rx_phone.sh clean --sorties`.

Si `crates/` change avant la campagne, refaire sans téléphone `bash crates/ffi/tools/fast-phone.sh
prepare`, puis l'étape 0 du § 12.8 (bibliothèques et APK).

## 16. Contrôle de l'orchestrateur (2026-12-05, 12 h 35 à 12 h 50)

Refait par l'orchestrateur sur l'arbre livré (script `D:/dev/VORQALUX/work/wf/integ_L8.sh`,
sortie `test_L8_integ.txt`) :

- `cargo fmt` (paquets du récepteur, de `vq-ffi` et des deux applications) : propre ;
  `cargo clippy --workspace --all-targets --offline -- -D warnings` : propre.
- `cargo test --workspace --offline --no-fail-fast -j 8 -- --test-threads=8` : **731 réussis,
  0 échec, 17 ignorés**, aucun échec de lancement. **Confirmé.**
- `tools/build-android-libs.sh` : code 0 (dépendances libc, libm, libdl seulement).
- `./gradlew --offline --max-workers=2 lint testDebugUnitTest assembleDebug checkDebugApkPolicy` :
  BUILD SUCCESSFUL ; APK identique à celui du correcteur (SHA-256 2d1631f9…).
- `apps/android/tools/test_ff1_rx_phone.sh` (faux adb) : 44 réussis, 0 en échec.
- Confidentialité et fins de ligne des 68 fichiers nouveaux ou modifiés : rien à signaler.

**Une modification de l'orchestrateur après ce contrôle** : le mode rapide de l'application
démarre avec **4 fils de front** au lieu de 2 (`FastSettings.frontThreads`, choix offert 2, 3
ou 4), d'après le banc sur l'appareil (`research/reports/FF1_L8_banc_S24.md` : bridé par la chauffe,
2 fils perdent 1 à 21 états par minute, 4 fils tiennent 4 passes de 60 s sur 4). Reconstruit
ensuite : BUILD SUCCESSFUL, lint sans erreur, **89 tests JVM, 0 échec**, APK de débogage SHA-256
`6fd99e7ca29ccf914b2f53a4e193eb0b0ccf076bdeb8350bcbd5daca8d69a824` (c'est celui à installer ;
l'empreinte 2d1631f9… du § 15 est celle d'avant ce changement). Le défaut de la bibliothèque
native reste 2 ; le banc embarqué prend sa configuration de `vq_config`.

Non refait par l'orchestrateur : le rejeu `vq_ffi_fast_replay` et le banc `FastJniHarness` sur
la JVM du PC (couverts en partie par les tests `fast_e2e` du workspace). **Téléphone : NOT RUN**
(l'utilisateur a repris l'appareil à 10 h 12) ; les commandes du § 15 restent à lancer.
