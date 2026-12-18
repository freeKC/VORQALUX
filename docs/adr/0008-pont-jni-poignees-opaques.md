# ADR 0008 : Pont JNI `vq-ffi`, poignées opaques, aucune panique traversante, thread caméra non bloquant

Date : 2026-12-02 ; Statut : accepté

## Contexte

Le récepteur Android (Kotlin, Compose, Camera2) appelle le cœur Rust par JNI. DOSSIER §14 exige
une API C/JNI versionnée et validée, « pas de panique à travers FFI », un seul thread propriétaire
de l'état persistant, des jobs FEC sans partage mutable non borné, des erreurs typées. DOSSIER
§10.1 exige `acquireLatestImage`, `maxImages` 3–4, `close()` en `finally`, une file de 1–2
images, « jamais accumulation », et de ne jamais garder une `Image` après `close`. Le thread de
rappel caméra ne doit pas attendre le disque (fsync) ni le décodage RaptorQ.

## Décision

Crate `crates/ffi` (cdylib + rlib), deux couches :

1. **`session` : cœur en Rust pur**, sans JNI ni `unsafe`, testable sur PC
   (`crates/ffi/src/session/mod.rs`). Une `NativeSession` possède :
   - le démodulateur (`vq_phy::Demodulator`), appelé **sur le thread caméra** sous `try_lock` :
     un appel concurrent reçoit `E_BUSY` au lieu d'attendre ;
   - une file **bornée** `sync_channel::<Batch>(backlog_frames)` (1..64) de lots de paquets de
     taille fixe ; dépôt par `try_send` ; file pleine → `E_BACKLOG_FULL`, lot abandonné et
     **compté** (`frames_backlog_dropped`, `packets_backlog_dropped`) ;
   - un thread **`vq-rx-ingest`** propriétaire du `vq_rx::Receiver` : ingestion, commits, fsync
     par lots, finalisation automatique, fenêtre de débit, trace JSONL ;
   - les threads de décodage RaptorQ + Merkle de `vq-rx` (`decode_threads` 0..2) et, en option,
     un pool rayon dédié à la démodulation (`demod_threads`, 0 par défaut).
   Le thread caméra ne fait **aucune E/S disque** et ne conserve pas le tampon de l'image après
   le retour de l'appel.
2. **`jni_api` : seule couche `unsafe`** (avec `sysprobe.rs` pour `clock_gettime`) :
   17 fonctions `Java_com_vorqalux_receiver_core_NativeCore_*` (`#[unsafe(no_mangle)]`). Chaque
   appel passe par `EnvUnowned::with_env` (`catch_unwind`) avec deux politiques d'erreur :
   `ThrowJava` (exception Java dont le message commence par un code stable entre crochets,
   ex. `[INVALID_HANDLE]`) et `ReturnCode` pour `nativeProcessFrame` (codes négatifs
   `E_INVALID_HANDLE -1` … `E_INTERNAL -8`, jamais d'exception à chaque image). Le cœur
   rattrape aussi les paniques du démodulateur et du récepteur.
3. **Poignées opaques** (`crates/ffi/src/registry.rs`) : un handle est un entier ≥ 1 jamais
   réutilisé dans la vie du processus, résolu dans une table protégée par un `Mutex` ; chaque
   appel obtient un `Arc<NativeSession>` : une destruction concurrente ferme la session sans
   libérer la mémoire sous un appel en cours. Un handle inventé, périmé ou corrompu donne une
   erreur propre, jamais un accès mémoire.
4. **Version d'interface** : `ABI_VERSION = 1`, exposée par `nativeVersion()` (JSON) et comparée
   par Kotlin au chargement. Configuration JSON à champs connus (tout champ inconnu est refusé).
5. Le tampon Y est lu par une vue en lecture seule sur le `ByteBuffer` direct pendant l'appel
   seulement ; `rowStride`, `pixelStride`, rotation et horodatage capteur sont transmis tels quels.

## Alternatives examinées

| Option | Raison du rejet |
|---|---|
| Pointeur brut (`jlong` = adresse de `Box<NativeSession>`) | Un handle périmé ou corrompu provoque un accès mémoire invalide ; une destruction concurrente libère sous un appel en cours. |
| Démodulation sur le thread de réception (thread caméra = simple copie) | Copie de chaque plan Y et file d'images ; contraire à « ne pas garder Image après close » et coûteux. Non mesuré. |
| File bloquante (`send`) vers le récepteur | Un fsync ou un décodage lent bloquerait le rappel Camera2 et accumulerait des images. |
| Démodulation parallèle par défaut | Mesurée **2 à 4 fois plus lente** que la démodulation séquentielle sur l'Exynos 2400 du Galaxy S24+ (`research/reports/M3_ffi_arm.md` §5.3, rejeu de PNG, pas de caméra) ; d'où `demod_threads = 0`. |
| UniFFI / génération automatique de liaisons | NON ÉVALUÉ dans le dépôt. |

## Écarts au DOSSIER

- « Aucune allocation sur le chemin nominal » (en-tête de `session/mod.rs`) n'est vrai que pour
  `vq-ffi` : le démodulateur `vq-phy` alloue environ 73 fois (~100 Kio) par image 1280×720
  (`crates/ffi/tests/alloc_per_frame.rs`, `research/reports/M3_ffi_arm.md` §3). L'objectif DOSSIER
  §14 « éviter copies et allocations par cellule » est tenu (pas par cellule), pas « zéro
  allocation par image ».
- Les limites (`disk_budget_bytes`, etc.) sont figées à la création du handle (`vq-rx` n'expose
  pas de mutateur).
- La compilation du fichier de référence `crates/ffi/kotlin/NativeCore.kt` hors Gradle : NOT RUN
  (`research/reports/M3_ffi_arm.md` §7) ; l'application Android compile sa propre copie.
- File entre thread caméra et `vq-rx-ingest` : `backlog_frames` = 8 lots par défaut (1..64,
  `crates/ffi/src/session/config.rs` l. 13 et 50 ; 8 aussi côté Kotlin,
  `apps/android/app/src/main/java/com/vorqalux/receiver/core/NativeSupport.kt` l. 61), contre
  une file de 1–2 images au DOSSIER §10.1. Les `Image` Camera2 elles-mêmes ne sont pas mises en
  file (fermées après l'appel ; `acquireLatestImage` et `maxImages` côté Kotlin) ; la file ne
  porte que des lots de paquets démodulés de taille fixe, et tout dépassement est abandonné et
  compté (`E_BACKLOG_FULL`). Valeur non calibrée.

## Preuves

- `crates/ffi/tests/session_e2e.rs` (10 tests : transfert complet avec stride rembourré sur canal
  simulé, rotation 90°, tampons et géométries invalides, pause, refus, reprise après destruction,
  liste et suppression, trace JSONL, trames concurrentes abandonnées sans blocage, état LOST) ;
  `crates/ffi/tests/alloc_per_frame.rs`.
- Banc JNI réel sur JVM PC et sous ART sur le Galaxy S24+ (`research/reports/M3_ffi_arm.md` §3 et
  §5.4 : 29/29 contrôles, SHA-256 recalculé en Java) ; non réexécuté pour cet ADR. Ces
  résultats portent sur `libvq_ffi.so` arm64 `c5c2efeb…f256` ; la bibliothèque livrée
  (`crates/ffi/jniLibs/arm64-v8a/` et APK 0.1.0, SHA-256
  `1e408a0f3bfcf50989da50214b4fa936ea9d8b376fdbf1a90e702779a5bd2452`, recalculé par
  `sha256sum` et `unzip -p … | sha256sum`) a été reconstruite depuis et n'a pas été repassée au
  banc JNI/ART : NOT RUN pour ce binaire. Elle a en revanche servi en usage réel pendant les deux
  transferts physiques (`research/reports/M3_physique_essai1.md`, `M3_physique_essai2.md`).
- Absence d'importations réseau dans `libvq_ffi.so` : voir `docs/SBOM.md`.

## Conséquences

- Un échec de démodulation, une panique ou un handle invalide ne fait jamais planter le
  processus Android ; le Kotlin doit en revanche tester chaque code de retour.
- Sous charge, des images valides peuvent être abandonnées (`E_BUSY`, `E_BACKLOG_FULL`) : elles
  sont comptées et visibles dans l'instantané, conformément à DOSSIER §10.1 (« dropper vieilles
  images »).
- **Point ouvert constaté le 2026-12-02** : le test
  `full_transfer_padded_stride_typical_channel_exact_sha` a échoué une fois sur cinq
  exécutions (assertion « tous les paquets valides ont été ingérés » : 25 092 contre 25 164, soit
  72 paquets, une image B+H+V+D) pendant `cargo test --locked --workspace --exclude vorqalux-tx`
  (17 h 14), a réussi dans l'exécution complète suivante
  (`cargo test --locked --workspace --exclude vorqalux-tx --no-fail-fast`, 17 h 17, 0 échec),
  puis trois fois de suite isolément
  (`cargo test --locked -p vq-ffi --test session_e2e full_transfer_padded_stride`). Cause non
  établie (lot abandonné sous charge ou instantané pris avant l'ingestion du dernier lot) ; à
  instruire. **Cause établie le 2026-12-18** (IND-I2-22) : instantané pris à l'état COMPLETE
  alors que le lot de la dernière image démodulée attendait encore dans la file d'ingestion
  (`backlog_batches` = 1, aucune image abandonnée) ; ce lot est ingéré ensuite et l'égalité
  revient au repos (I6 de `docs/TRACE_FUNNEL.md`). Défaut de l'essai, pas du produit : l'essai
  attend désormais la file vidée.
