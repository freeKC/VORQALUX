package com.vorqalux.receiver.core

import java.nio.ByteBuffer

/**
 * Pont JNI vers le cœur natif VORQALUX (`libvq_ffi.so`, crate Rust `vq-ffi`).
 *
 * Fichier de RÉFÉRENCE du contrat JNI : à copier tel quel dans l'application
 * (`app/src/main/java/com/vorqalux/receiver/core/NativeCore.kt`). Les noms de paquet, de classe
 * et de méthodes, l'ordre et les types des paramètres sont figés par les symboles exportés
 * `Java_com_vorqalux_receiver_core_NativeCore_<méthode>` : toute modification casse l'édition
 * de liens au premier appel (`UnsatisfiedLinkError`). Version de l'interface : [ABI_VERSION],
 * à comparer au champ `abi` de [nativeVersion]. ABI 2 : profil rapide FF1 (fonctions
 * `nativeFast…`). ABI 2.1 : sources multiples EXPÉRIMENTALES de la session rapide
 * ([nativeFastSubmitFrameSource], [nativeFastDeclareSource], [nativeFastStopSource], champs
 * `sources` et `fusion` de [nativeFastSnapshotJson]) ; 33 symboles JNI au total. ABI 2.2
 * ([ABI_MINOR]) : veille des sources sans bandeau ([FAST_SKIPPED_STANDBY]), mesures par source
 * (temps visé, gels, retards, types), jamais vus séparés ; aucune fonction nouvelle. ABI 2.3 :
 * champ `ruler_purity` de la configuration de [nativeFastCreate] (RECHERCHE) ; aucune fonction
 * nouvelle, [ABI_MINOR] reste 2 (l'application n'envoie pas ce champ). ABI 2.4 : défaut de
 * `ruler_purity` passé de 0.95 à 0.70 (décision du 2026-12-12) ; aucune fonction nouvelle.
 * ABI 2.5 : champs `symbols_needed` et `symbols_useful` dans l'objet `progress` des
 * instantanés ([nativeSnapshotJson], [nativeFastSnapshotJson]) ; aucune fonction nouvelle,
 * [ABI_MINOR] reste 2 (champs lus s'ils sont présents, estimation sinon). ABI 2.6 :
 * [nativeClassifyDelivered] (texte ou lien reçu, ADR 0019), sans poignée ; 34 symboles JNI au
 * total ; [ABI_MINOR] reste 2 : l'application s'en passe si la fonction manque
 * (`UnsatisfiedLinkError` rattrapée, le fichier reçu est montré comme un fichier). ABI 2.7 :
 * aucune fonction ni aucun champ nouveau, des valeurs changent : `symbols_needed` et
 * `symbols_useful` ne comptent plus le bourrage connu du dernier chunk (ADR 0022), un petit
 * fichier peut finir avant 1024 symboles reçus, et `host` de [nativeClassifyDelivered] est
 * garanti en minuscules ASCII ; [ABI_MINOR] reste 2 : l'application lit les deux sens.
 *
 * ## Règles générales
 *
 * - Aucune méthode ne peut faire planter le processus par une panique Rust : toute panique est
 *   rattrapée côté natif. Les erreurs deviennent des exceptions Java (sauf [nativeProcessFrame],
 *   qui rend un code) dont le message commence par un code stable entre crochets, par exemple
 *   `[FILE_TOO_LARGE] fichier de … octets au-delà de la limite …` :
 *   - `IllegalArgumentException` : `[INVALID_ARGUMENT]`, `[INVALID_CONFIG]` ;
 *   - `IllegalStateException` : `[INVALID_HANDLE]`, `[CLOSED]`, `[STORE_IN_USE]`,
 *     `[UNKNOWN_MANIFEST]`, `[NO_ACTIVE_SESSION]`, `[TAG_COLLISION]`, `[FILE_TOO_LARGE]`,
 *     `[INSUFFICIENT_STORAGE]`, `[NOT_COMPLETE]`, `[FINAL_HASH_MISMATCH]`, `[OUT_OF_MEMORY]`,
 *     `[CORRUPT]`, `[SUSPENDED]`, `[INVALID_STATE]` ;
 *   - `java.io.IOException` : `[IO]` ;
 *   - `RuntimeException` : `[INTERNAL]` (panique rattrapée), `[JNI]`.
 * - Un handle est un identifiant opaque (> 0), jamais un pointeur : un handle détruit ou
 *   inventé produit `[INVALID_HANDLE]` (ou [E_INVALID_HANDLE]), jamais un crash.
 * - Toutes les méthodes sont sûres entre threads. [nativeProcessFrame] est faite pour un thread
 *   caméra dédié (ImageReader) ; [nativeSnapshotJson] pour un minuteur d'interface à 4–10 Hz ;
 *   [nativeFinalize], [nativeCreate], [nativeDestroy], [nativePause], [nativeFlush] et
 *   [nativeListSessionsJson] peuvent faire des E/S disque : les appeler depuis
 *   `Dispatchers.IO`, jamais depuis le thread principal.
 * - Aucun réseau : la bibliothèque n'ouvre aucun socket et n'envoie rien. L'émetteur ne
 *   connaît jamais la progression du récepteur.
 * - Toute valeur inconnue dans les JSON est `null`, jamais 0 ni une estimation.
 */
object NativeCore {

    init {
        System.loadLibrary("vq_ffi")
    }

    /** Version de l'interface native attendue par ce fichier (champ `abi` des JSON). */
    const val ABI_VERSION: Int = 2

    /**
     * Version mineure minimale attendue (champ `abi_minor` de [nativeVersion] ; absent = 0) :
     * nouvelles fonctions et nouveaux champs JSON sans rupture. Les fonctions des sources
     * multiples exigent `abi_minor >= 1` ; une bibliothèque plus ancienne lève
     * `UnsatisfiedLinkError` à leur premier appel. Reste 2 avec une bibliothèque 2.3 ou 2.4 :
     * le minimum vaut pour ce que l'application emploie, et elle n'envoie pas `ruler_purity`
     * (ABI 2.3) ; vérifier `abi_minor >= 3` avant d'envoyer ce champ (une bibliothèque 2.2 le
     * refuse : champ inconnu). Sans ce champ, le seuil est le défaut de la bibliothèque : 0.70
     * à partir de 2.4, 0.95 avant.
     */
    const val ABI_MINOR: Int = 2

    // ------------------------------------------------------------------ codes de nativeProcessFrame

    /** Handle inconnu ou détruit. */
    const val E_INVALID_HANDLE: Int = -1
    /** Dimensions, strides, rotation invalides, ou tampon nul / non direct. */
    const val E_INVALID_ARGUMENT: Int = -2
    /** Tampon plus court que `(height−1)·rowStride + (width−1)·pixelStride + 1` octets. */
    const val E_BUFFER_TOO_SMALL: Int = -3
    /** Une autre image est en cours de démodulation : celle-ci est abandonnée (comptée). */
    const val E_BUSY: Int = -4
    /** Réception en pause : image ignorée sans démodulation (comptée). */
    const val E_PAUSED: Int = -5
    /** Session fermée ([nativeDestroy] en cours ou fait). */
    const val E_CLOSED: Int = -6
    /** File d'ingestion pleine : image démodulée, ses paquets abandonnés (comptés). */
    const val E_BACKLOG_FULL: Int = -7
    /** Erreur interne rattrapée (démodulateur réinitialisé) ; l'image suivante peut réussir. */
    const val E_INTERNAL: Int = -8

    // ------------------------------------------------------------------ statut thermique

    /** Valeurs acceptées par [nativeSetThermalStatus] : `PowerManager.THERMAL_STATUS_*` (0..6). */
    const val THERMAL_UNKNOWN: Int = -1

    // ------------------------------------------------------------------ version

    /**
     * Version de la bibliothèque, en JSON :
     * `{"abi":2,"abi_minor":7,"crate_name":"vq-ffi","version":"0.4.0","git_commit":null,
     *   "target_arch":"aarch64","target_os":"android","build_profile":"release",
     *   "profile":"P0","packet_format":"V1","profiles":["P0","FF1"]}`.
     * Vérifier `abi == ABI_VERSION` au démarrage, et `abi_minor >= ABI_MINOR` avant d'employer
     * les sources multiples.
     */
    @JvmStatic external fun nativeVersion(): String

    // ------------------------------------------------------------------ cycle de vie

    /**
     * Ouvre le magasin du récepteur et démarre le cœur natif (thread de réception
     * `vq-rx-ingest`, threads de décodage RaptorQ/Merkle).
     *
     * @param storeDir répertoire privé de l'application (ex. `filesDir/receiver`), créé si
     *   absent. Contient `sessions/<manifest_id>/{manifest.bin, file.part, commits.log,
     *   symbols/…, final/<nom assaini>}`. Un seul handle à la fois par magasin, sinon
     *   `IllegalStateException [STORE_IN_USE]`.
     * @param configJson configuration JSON ; chaîne vide ou `"{}"` = défauts. Champ inconnu =
     *   `IllegalArgumentException`. Champs :
     *   - `max_file_size_bytes` (défaut 100 Gio) : taille de fichier maximale acceptée ;
     *   - `disk_budget_bytes` (défaut null) : plafond disque (prendre min(réglage utilisateur,
     *     espace libre `StatFs` au moment de la création)) ; [nativeConfirm] refuse si
     *     taille + temporaires le dépasse (`[INSUFFICIENT_STORAGE]`) ;
     *   - `temp_cap_bytes` (défaut null = 1,5·taille + 64 Mio) : plafond des temporaires ;
     *   - `decode_threads` 0..2 (défaut 2) : threads de décodage RaptorQ/Merkle ;
     *   - `demod_threads` 0..16 (défaut 0) : 0 = démodulation sur le thread appelant ;
     *     N ≥ 1 = tuiles réparties sur un pool dédié de N threads ;
     *   - `backlog_frames` 1..64 (défaut 8) : images en attente d'ingestion au plus ;
     *   - `auto_finalize` (défaut true) : SHA-256 final et publication lancés en arrière-plan
     *     dès que tous les chunks sont vérifiés ;
     *   - `reverify_on_open` (défaut false) : revérifie les chunks VERIFIED à la reprise ;
     *   - `fsync_interval_ms` (défaut null = 1000) ;
     *   - `trace_packets` (défaut true) : pendant une trace seulement ([nativeStartTrace]),
     *     ligne `packets` par seconde (paquets distincts et recaptures par voie) ; false la
     *     désactive.
     *   Ces limites sont figées pour la vie du handle (recréer le handle pour les changer).
     * @return handle opaque (> 0) à passer aux autres méthodes, puis à [nativeDestroy].
     */
    @JvmStatic external fun nativeCreate(storeDir: String, configJson: String): Long

    /**
     * Ferme le handle : ingère ce qui est déjà démodulé, rend tout durable (fsync), ferme la
     * trace, libère le magasin. Bloquant (quelques ms à quelques centaines de ms). Idempotent ;
     * un handle inconnu est ignoré. Après l'appel, toute utilisation du handle échoue
     * proprement. Une session interrompue est reprise plus tard par un nouveau handle sur le
     * même magasin ([nativeResumeSession] ou réapparition du manifeste à l'écran).
     */
    @JvmStatic external fun nativeDestroy(handle: Long)

    // ------------------------------------------------------------------ images

    /**
     * Démodule le plan Y d'une image caméra et remet ses paquets valides (RS + CRC) au
     * récepteur, sans jamais bloquer sur le disque.
     *
     * Contrat mémoire : [yPlane] doit être un `ByteBuffer` DIRECT (`Image.planes[0].buffer`).
     * Le natif lit l'adresse de base (la `position()` est ignorée) sur `capacity()` octets,
     * pendant l'appel uniquement, et ne garde AUCUNE référence après le retour : fermer
     * l'`Image` (`image.close()` dans un `finally`) seulement APRÈS le retour de cette méthode.
     * Aucune allocation native par image sur le chemin nominal.
     *
     * Concurrence : appels simultanés autorisés, mais une seule image est démodulée à la fois ;
     * une image arrivant pendant une démodulation est abandonnée ([E_BUSY]). Utiliser
     * `acquireLatestImage()` et une file de 1–2 images au plus.
     *
     * @param width largeur du plan Y (pixels), 1..16384.
     * @param height hauteur du plan Y, 1..16384.
     * @param rowStride `planes[0].rowStride` (≥ ligne utile).
     * @param pixelStride `planes[0].pixelStride` (1 en YUV_420_888 pour Y).
     * @param rotationDeg rotation horaire à appliquer au plan pour l'afficher droit : 0, 90,
     *   180 ou 270 (orientation capteur combinée à celle de l'appareil). Sert uniquement au
     *   quadrilatère `quad_display` ; le décodage est indépendant de l'orientation.
     * @param timestampNs `Image.timestamp` (horloge capteur), négatif = inconnu.
     * @param exposureNs `CaptureResult.SENSOR_EXPOSURE_TIME`, -1 si inconnu.
     * @param iso `CaptureResult.SENSOR_SENSITIVITY`, -1 si inconnu.
     * @param frameDurationNs `CaptureResult.SENSOR_FRAME_DURATION`, -1 si inconnu.
     * @param readoutSkewNs `CaptureResult.SENSOR_ROLLING_SHUTTER_SKEW`, -1 si inconnu.
     * @return nombre de paquets valides remis (0..72), ou un code négatif `E_*`.
     */
    @JvmStatic external fun nativeProcessFrame(
        handle: Long,
        yPlane: ByteBuffer,
        width: Int,
        height: Int,
        rowStride: Int,
        pixelStride: Int,
        rotationDeg: Int,
        timestampNs: Long,
        exposureNs: Long,
        iso: Int,
        frameDurationNs: Long,
        readoutSkewNs: Long,
    ): Int

    // ------------------------------------------------------------------ état

    /**
     * État complet pour l'interface, en JSON (à interroger à 4–10 Hz, pas à chaque image).
     * Uniquement des mesures réelles ; indisponible = `null`. Champs :
     *
     * - `abi` ; `state` : état affiché, parmi `SEARCHING`, `MANIFEST_PENDING`,
     *   `AWAIT_CONFIRMATION`, `RECEIVING`, `FINAL_VERIFY`, `COMPLETE`, `PAUSED`, `LOW_STORAGE`,
     *   `ERROR`, et `LOST` (session RECEIVING, images arrivant, écran non verrouillé depuis
     *   ≥ 2 s) ; `rx_state` : état brut du récepteur ; `paused` ;
     * - `error` (cause d'un état ERROR), `background_error` (dernier échec d'une opération de
     *   fond : poll, finalisation automatique, trace), `last_rejection` (dernier manifeste
     *   refusé et pourquoi), `last_frame_error` (dernier plan Y refusé) ;
     * - `pending_manifest` / `manifest` (session active) : `{manifest_id, safe_name,
     *   file_size, chunk_count, file_sha256, resumable, required_disk_bytes, rejected}` ;
     *   afficher `safe_name` (assaini, jamais un chemin) et `file_size`, puis demander l'accord
     *   ([nativeConfirm] / [nativeReject]) ;
     * - `progress` : `{verified_bytes, file_size, fraction, chunk_count, symbols_needed,
     *   symbols_useful}` ou null sans session ; `verified_bytes` et `fraction` ne comptent QUE
     *   des octets prouvés (Merkle) ; `symbols_needed` = K par chunk, moins le bourrage connu du
     *   dernier (1 pour un fichier vide), et `symbols_useful` = Σ min(symboles complets du chunk,
     *   besoin du chunk), reprise comprise (ABI 2.5, absents avant ; C·K jusqu'à la 2.6) ; leur
     *   égalité ne veut pas dire fichier reçu (`state` à `COMPLETE` le dit) ;
     * - `chunks` : `{missing, partial, decoding, verified, quarantined}` ;
     * - `chunk_map` : `{chunks_per_cell, cells (≤ 512), worst, verified}` où `worst` est une
     *   chaîne d'un caractère par cellule : `M` manquant (gris), `P` partiel (ambre),
     *   `D` décodage, `V` vérifié (vert), `Q` quarantaine (rouge) ; `verified[i]` = chunks
     *   vérifiés de la cellule i ;
     * - `lanes[4]` (B, H, V, D) : `{lane, packets_valid, packets_valid_per_s_5s,
     *   rs_crc_failures, attempts, crc_rate_5s, crc_rate_cumulative, snr, contrast,
     *   tiles_active_last, active, rs_corrected_bytes, erasures, rx:{packets, fragments_new,
     *   fragments_duplicate, fragments_for_verified, fragment_conflicts, symbols_new,
     *   symbols_duplicate, symbol_conflicts, manifest_packets, other}}` ;
     *   `active_lanes` : voies détectées actives dans la dernière image verrouillée ;
     * - `throughput` : `{window_ms (5000), verified_bytes_per_s_5s, verified_bytes_per_s_avg,
     *   optical_verified_bytes, resumed_verified_bytes, new_symbols_per_s_5s,
     *   new_fragment_bytes_per_s_5s}` : le débit instantané est en dents de scie (commits par
     *   chunk de 256 Kio) ; le moyen = octets vérifiés pendant ce handle / temps actif ;
     * - `time` : `{since_create_ms, wall_ms, active_ms, session_active_ms}` (actif = depuis la
     *   première image, pauses exclues) ;
     * - `screen` : `{locked, last_lock_age_ms, quad, quad_display, image_width, image_height,
     *   rotation_deg, macro_cell_px, residual_rms_px, markers_mask, tracked,
     *   display_quadrant_deg, screen_angle_deg, tiles_with_packets, time_to_lock_ms,
     *   last_relock_ms, lock_acquisitions}` ; `quad` = 4 coins `[x, y]` (haut-gauche,
     *   haut-droit, bas-droit, bas-gauche de l'écran émetteur) en pixels du plan Y fourni ;
     *   `quad_display` = les mêmes après rotation `rotation_deg` (repère de l'aperçu affiché,
     *   dimensions échangées à 90/270°) ; `macro_cell_px` = taille projetée d'une
     *   macro-cellule (pixels capteur), à utiliser pour guider « rapprochez / centrez » ;
     * - `frames` : `{processed, locked, no_screen, invalid, busy_dropped, backlog_dropped,
     *   packets_backlog_dropped, paused_ignored, demod_panics, backlog_batches,
     *   timestamp_gap_frames, timestamp_regressions, fps_processing_5s,
     *   fps_capture_sensor_5s, proc_ms_avg, proc_ms_max, proc_ms_avg_5s, last_width,
     *   last_height, last_rotation_deg, last_exposure_ns, last_iso, last_frame_duration_ns,
     *   last_readout_skew_ns}` (`proc_ms_*` = durée mesurée de la démodulation native) ;
     * - `storage` : `{temp_disk_bytes, temp_disk_cap, prebuffer_symbols}` ;
     * - `counters` : `{packets_valid, fragments_new, fragments_duplicate, symbols_new,
     *   symbols_duplicate, fragment_conflicts, symbol_conflicts, quarantines,
     *   rs_crc_failures}` et `rx_counters` : tous les compteurs du récepteur vq-rx ;
     * - `final_file` : `{path, size, sha256, safe_name}` après SHA-256 complet, sinon null ;
     * - `process` : `{rss_bytes, cpu_time_ns, thermal_status, trace_active}` ;
     * - `tiles[18]` : cumul par tuile sur les images verrouillées, `{tile, frames_visible,
     *   valid[4], rs_fail[4], low_snr[4]}` (tableaux indexés B, H, V, D) : paquets à CRC
     *   valide ; `rs_fail` = voie active, SNR ≥ seuil de décodage, aucun paquet valide (RS + CRC
     *   tenté et en échec ; pour H, V, D la somme sur les tuiles égale `lanes[].rs_crc_failures`) ;
     *   `low_snr` = voie active sous le seuil, aucun paquet (non tenté pour H, V, D ; pour B le
     *   repli par bandes de lignes a pu tenter RS) ; `tiles_overflow` : tuiles au-delà de 18 ;
     * - `frame_dump` : null si [nativeStartFrameDump] n'a jamais été appelé, sinon l'état de
     *   l'enregistrement en cours ou le bilan du dernier : `{active, dir_name, every_n,
     *   max_frames, max_bytes, seen, queued, written, bytes_written, dropped_full, skipped_cap,
     *   write_failures, limit_reached, error}` ;
     * - `funnel` : entonnoir cumulé de la capture aux octets prouvés par Merkle
     *   (docs/TRACE_FUNNEL.md §2, `funnel_version` 1) : `phy_*` (images vues, démodulées,
     *   accrochées, tentatives RS, paquets valides, échecs, SNR insuffisant, octets corrigés,
     *   paquets abandonnés), paquets remis (`packets_accepted`, `packets_manifest`,
     *   `packets_data`…), fragments (`fragments_new`, `fragments_duplicate`…), symboles
     *   (`symbols_completed`, `symbols_new`, `symbols_duplicate`…), décodage, octets vérifiés
     *   (`bytes_verified`, `bytes_verified_optical`, `bytes_verified_resumed`) ; même objet que
     *   le champ `funnel` de la trace ;
     * - `funnel_rates` : `{window_ms (5000), geometry, instant, average, average_basis,
     *   average_since_ms, average_until_ms}` où `instant` (fenêtre glissante, null avant 0,5 s
     *   d'historique) et `average` (session active, temps actif : de `average_since_ms`, relevé
     *   pris au rattachement de la session ou au premier accrochage s'il est postérieur, jusqu'à
     *   `average_until_ms`, relevé pris quand tous ses chunks sont prouvés, ou jusqu'à
     *   l'instantané si ce champ est null ; `average_basis` vaut
     *   `temps_actif_depuis_rattachement_session` ou, sans session rattachée,
     *   `temps_actif_depuis_premier_accrochage` ; null avant le premier accrochage) portent les
     *   débits du contrat (§4) : `seconds`, `brut_recu_correct_octet_s`, `corrige_octet_s`,
     *   `nouveaux_octet_s`, `doublons_octet_s`, `inutiles_octet_s`, `symboles_nouveaux_par_s`,
     *   `symboles_doublons_par_s`, `symboles_inutiles_par_s`, `utile_final_octet_s` et les
     *   rendements `rendement_*` ; chaque débit est null quand une entrée manque.
     */
    @JvmStatic external fun nativeSnapshotJson(handle: Long): String

    // ------------------------------------------------------------------ décisions de l'utilisateur

    /**
     * Accord de l'utilisateur pour le manifeste en attente (`pending_manifest.manifest_id`,
     * 64 chiffres hexadécimaux) : crée la session sur disque. Aucune écriture massive n'a lieu
     * avant. Si une session persistée de même identifiant existe, elle est reprise. Annule un
     * refus antérieur. Erreurs : `[FILE_TOO_LARGE]`, `[INSUFFICIENT_STORAGE]`,
     * `[UNKNOWN_MANIFEST]`, `[TAG_COLLISION]`, `[IO]`.
     */
    @JvmStatic external fun nativeConfirm(handle: Long, manifestIdHex: String)

    /**
     * Refus local du manifeste : il n'est plus proposé pendant la vie du handle (`state`
     * revient à l'état de la session active ou à `SEARCHING`), rien n'est écrit. Rien n'est
     * envoyé à l'émetteur. `[UNKNOWN_MANIFEST]` si ce manifeste n'est ni en attente ni
     * persisté.
     */
    @JvmStatic external fun nativeReject(handle: Long, manifestIdHex: String)

    /**
     * Reprise explicite d'une session listée par [nativeListSessionsJson] (écran
     * « Reprendre »), sans attendre que son manifeste réapparaisse à l'écran. Les chunks
     * vérifiés sont conservés ; seuls les paquets de ce manifeste y seront rattachés.
     */
    @JvmStatic external fun nativeResumeSession(handle: Long, manifestIdHex: String)

    /**
     * Pause : les images suivantes sont ignorées sans démodulation ([E_PAUSED]) et les tampons
     * sont rendus durables. Le temps actif cesse de courir. Relâcher aussi la caméra côté
     * application. Idempotent.
     */
    @JvmStatic external fun nativePause(handle: Long)

    /** Reprise après [nativePause]. Idempotent. */
    @JvmStatic external fun nativeResume(handle: Long)

    /** Rend durable tout ce qui est tamponné (à appeler dans `onStop`). */
    @JvmStatic external fun nativeFlush(handle: Long)

    /**
     * Finalisation : termine les décodages, calcule le SHA-256 de la TOTALITÉ du fichier
     * reconstruit, le compare au manifeste et publie `final/<nom assaini>` dans le répertoire
     * de session. BLOQUANT (lecture complète du fichier) : appeler depuis `Dispatchers.IO`.
     * Idempotent (avec `auto_finalize`, le fichier est souvent déjà publié : `state ==
     * COMPLETE`). Rend un JSON `{path, size, sha256, safe_name, manifest_id}` : uniquement
     * après SHA-256 complet et égal au manifeste. Erreurs : `[NOT_COMPLETE]`,
     * `[FINAL_HASH_MISMATCH]` (rien n'est publié), `[NO_ACTIVE_SESSION]`, `[IO]`.
     * L'export vers l'emplacement choisi par l'utilisateur (SAF) reste à la charge de
     * l'application ; ne supprimer la session qu'après copie vérifiée.
     */
    @JvmStatic external fun nativeFinalize(handle: Long): String

    /**
     * Statut thermique courant (`PowerManager.currentThermalStatus`, 0..6 ; -1 inconnu),
     * reporté dans l'instantané et la trace. Le natif ne lit aucun capteur lui-même.
     */
    @JvmStatic external fun nativeSetThermalStatus(handle: Long, status: Int)

    // ------------------------------------------------------------------ diagnostic local

    /**
     * Démarre un journal de diagnostic local JSONL dans [path] (fichier créé ou remplacé, par
     * ex. dans `filesDir/diagnostics/`), au format de BENCHMARK.md / QUALIFICATION_V3.md :
     * une ligne par événement (`start`, `lock`, `progress` chaque seconde [une ligne globale
     * et une par voie], `tiles` chaque seconde [champ `tiles`, mêmes compteurs cumulés par
     * tuile que l'instantané], `pause`, `resume`, `complete`, `fail`), `source = "materiel"`,
     * champs inconnus `null`. Chaque ligne porte la pose `exposure_ns`, l'ISO `iso` et la durée
     * d'image `frame_duration_ns` de la dernière image démodulée (null avant la première). Ni contenu de fichier ni chemin journalisés. Rien n'est envoyé : c'est
     * à l'utilisateur d'exporter le fichier s'il le souhaite. Remplace une trace en cours.
     * Champ `funnel` (entonnoir cumulé, docs/TRACE_FUNNEL.md) sur les lignes `progress` sans
     * voie et les lignes `complete`/`fail`, null ailleurs. Ligne `packets` chaque seconde
     * (config `trace_packets`, active par défaut) : champ `packets` = `{window_start_ns,
     * window_end_ns, ids_per_lane, lanes[4]:{lane, data, data_distinct, data_first_seen,
     * data_recaptures, data_untracked, manifest, idle, refused_or_paused}}`, identités (bloc,
     * ESI, fragment) de la seconde et de la précédente seulement, au plus 4 096 par voie et par
     * seconde (256 Kio) ; `data_first_seen` = distinctes absentes de la seconde précédente.
     */
    @JvmStatic external fun nativeStartTrace(handle: Long, path: String)

    /** Écrit une dernière ligne `progress` et ferme la trace. Sans effet si aucune trace. */
    @JvmStatic external fun nativeStopTrace(handle: Long)

    /**
     * Enregistreur d'images caméra (diagnostic OPT-IN, désactivé par défaut, purement local).
     * Une image démodulée sur [everyN] (1..100000) est écrite dans [dir] (créé si absent) en
     * PGM binaire `P5` 8 bits (`frame_000000.pgm`…, plan Y sans le remplissage de fin de
     * ligne), avec une ligne par image dans `frames.jsonl` : `{index, file, frame_seq,
     * session_ms, width, height, rotation_deg, sensor_timestamp_ns, exposure_ns, iso,
     * frame_duration_ns, readout_skew_ns, demod:{status, markers_found, markers_mask,
     * packets_valid[4], tiles_attempted[4], tiles_active[4], macro_cell_px, proc_ms}}`.
     * Au plus [maxFrames] images (1..10000) et [maxBytes] octets (PGM + JSONL ; budget fixé par
     * l'application selon le cumul des enregistrements et l'espace libre, ramené à 1 Gio au
     * plus, 0 ou négatif refusé) : au-delà, plus rien n'est retenu (`frame_dump.limit_reached`). [nativeProcessFrame] ne fait que copier le plan et le
     * déposer sans attente dans une file bornée (3 images) vers un thread d'écriture : si la
     * file est pleine, l'image n'est pas enregistrée (`frame_dump.dropped_full`), la réception
     * n'est jamais ralentie par le disque. Les images montrent l'écran émetteur : rien n'est
     * envoyé, l'utilisateur les rapatrie ou les supprime. Remplace un enregistrement en cours.
     * Erreurs : `[INVALID_ARGUMENT]`, `[IO]`, `[CLOSED]`. Appeler depuis `Dispatchers.IO`.
     */
    @JvmStatic external fun nativeStartFrameDump(handle: Long, dir: String, everyN: Int, maxFrames: Int, maxBytes: Long)

    /**
     * Arrête l'enregistrement d'images : les images déjà confiées au thread d'écriture sont
     * écrites (au plus 4), puis le bilan reste lisible dans `frame_dump`. Sans effet si aucun
     * enregistrement n'est en cours ; [nativeDestroy] l'arrête aussi.
     */
    @JvmStatic external fun nativeStopFrameDump(handle: Long)

    // ------------------------------------------------------------------ sessions persistées

    /**
     * Sessions persistées du magasin, en JSON, sans ouvrir de handle (lecture seule) :
     * `{"abi":2,"store_open":false,"sessions":[{manifest_id, safe_name, file_size,
     * chunk_count, verified_chunks, verified_bytes, finalized, final_path,
     * last_modified_unix_ms, disk_bytes, journal_unreadable}]}`. Magasin absent = liste vide.
     */
    @JvmStatic external fun nativeListSessionsJson(storeDir: String): String

    /**
     * Supprime une session persistée (données temporaires, fichier partiel et fichier final
     * publié). Refusé (`[STORE_IN_USE]`) si un handle a ouvert ce magasin : détruire le handle
     * d'abord. @return `true` si la session existait.
     */
    @JvmStatic external fun nativeDeleteSession(storeDir: String, manifestIdHex: String): Boolean

    // ------------------------------------------------------------------ contenu livré (ABI 2.6)

    /**
     * Reconnaissance d'un fichier reçu, complet et vérifié (ADR 0019) : fichier ordinaire, petit
     * texte ou lien. Règle unique du cœur (`vorqalux_rx::delivered::classify_delivered`), jamais
     * recopiée en Kotlin. Sans poignée, sans fichier, sans réseau ; rapide (au plus 64 Kio
     * examinés) : appelable depuis le fil principal pour une adresse, depuis `Dispatchers.IO`
     * après la lecture d'un fichier.
     *
     * @param name nom assaini du fichier livré (`final_file.safe_name`).
     * @param bytes début du fichier : au moins 65 537 octets, ou le fichier entier s'il est plus
     *   court (seuls les 65 537 premiers octets sont lus ; au-delà de 64 Kio, la réponse est
     *   `file`).
     * @return JSON d'une ligne, schéma `vorqalux-delivered-1` :
     *   `{"schema":"vorqalux-delivered-1","kind":"file"}`,
     *   `{"schema":…,"kind":"text","text":…,"display":…}` (`text` : texte reçu, à copier ou
     *   partager tel quel ; `display` : rendu à MONTRER, caractères de contrôle, invisibles et
     *   de sens d'écriture remplacés par U+FFFD) ou `{"schema":…,"kind":"link","url":…,"host":…}`
     *   (`url` : seule adresse à montrer puis à ouvrir, `host` : à montrer seul sur sa ligne).
     *   Tolérer des champs en plus ; un `kind` inconnu vaut `file`. Avant d'ouvrir un lien,
     *   rappeler la fonction sur l'adresse (nom `*.txt`, octets UTF-8 de l'adresse) dans le
     *   gestionnaire du geste et n'ouvrir que l'`url` rendue.
     * Erreurs : `IllegalArgumentException [INVALID_ARGUMENT]` si [name] ou [bytes] est nul.
     */
    @JvmStatic external fun nativeClassifyDelivered(name: String, bytes: ByteArray): String

    // ================================================================== profil rapide FF1 (ABI 2)
    //
    // Session rapide (lot L8, ADR 0012 D6) : récepteur temps réel FF1 (pipeline natif à fils
    // `vq-ff1-front-K`, `vq-ff1-etalonnage`, `vq-ff1-ldpc-K`, files bornées, dégradation graduée)
    // et MÊME transport que P0 (vq-rx persistant, reprise, SHA-256 final). Handles distincts des
    // handles P0 (même numérotation ; un handle de l'autre sorte = `[INVALID_HANDLE]` ou
    // [E_INVALID_HANDLE]). Un magasin n'est ouvert que par un handle à la fois, P0 et rapide
    // confondus ; [nativeListSessionsJson] et [nativeDeleteSession] servent aux deux profils.

    /** [nativeFastSubmitFrame] : image copiée et mise en file. */
    const val FAST_ACCEPTED: Int = 0

    /**
     * [nativeFastSubmitFrame] : file d'entrée pleine, image refusée sans attendre (règle (1) de
     * D6 ; comptée dans `frames.refused_queue_full`). Une image ACCEPTÉE peut aussi avoir fait
     * retirer de la file une image plus ancienne prédite couverte (`pipeline.counters.
     * evicted_predicted_covered`).
     */
    const val E_QUEUE_FULL: Int = -9

    /**
     * [nativeFastSubmitFrameSource] : source inconnue (jamais déclarée par
     * [nativeFastDeclareSource]) ou arrêtée ([nativeFastStopSource]) ; image ignorée, comptée
     * dans `frames.refused_unknown_source`.
     */
    const val E_UNKNOWN_SOURCE: Int = -10

    /**
     * [nativeFastSubmitFrame] et [nativeFastSubmitFrameSource] (ABI 2.2) : image IGNORÉE sans
     * copie, la source est en veille (`standby_after_frames` images TRAITÉES consécutives sans
     * bandeau ; une image sur `standby_every` est encore analysée, plein régime dès qu'une image
     * analysée porte un bandeau). Pas une erreur : fermer l'`Image` comme d'habitude ; comptée
     * dans `frames.skipped_standby`.
     */
    const val FAST_SKIPPED_STANDBY: Int = 1

    /**
     * Ouvre le magasin et démarre la session rapide : pipeline temps réel FF1, fil d'ingestion
     * `vq-ff1-ingest` (récepteur vq-rx, disque), fils de décodage RaptorQ/Merkle. Bloquant
     * (ouverture du magasin, création des fils) : `Dispatchers.IO`.
     *
     * @param storeDir comme [nativeCreate] (même format de magasin, sessions communes).
     * @param configJson JSON, vide ou `"{}"` = défauts ; champ inconnu = `[INVALID_ARGUMENT]` :
     *   - pipeline : `front_threads` 1..8 (2), `ldpc_threads` 1..8 (2) (l'étalonnage a 1 fil),
     *     `input_queue` 1..4096 (3), `calib_queue` 1..64 (4), `ldpc_queue` 1..64 (4),
     *     `degrade` (true : règles (2) à (4) de D6), `skip_covered_backlog` (2),
     *     `ldpc_cap_backlog` (2), `ldpc_capped_iterations` (20), `register_every` 1..64 (2 :
     *     recalage amorti), `tracking` (true : suivi des marqueurs), `back_tolerance` 1..65535
     *     (16 ; 4 pour un banc qui rejoue un extrait EN BOUCLE), `experimental_codes` (false) ;
     *   - épinglage (Android 64 bits) : `pin_front`, `pin_calib`, `pin_ldpc` (listes de cœurs ou
     *     null), `pin_mode` `"per_thread"` (le fil K prend `liste[K mod n]`) ou `"set"` (chaque
     *     fil sur toute la liste) ; bilan fil par fil dans `cpu.pinning` ; `cpu_probe` (true :
     *     cœur relevé au début et à la fin de la démodulation de chaque image, `sched_getcpu`) ;
     *   - consentement : `accept` `"manual"` (défaut : le manifeste attend [nativeFastConfirm],
     *     comme P0) ou `"first"` (premier manifeste valide qui passe les filtres `expect_sha256`
     *     (64 hex) et `tag` (16 hex) ; les autres sont listés dans `foreign_manifests`) ; une
     *     session persistée reconnue est reprise sans confirmation ;
     *   - transport (comme [nativeCreate]) : `max_file_size_bytes`, `disk_budget_bytes`,
     *     `temp_cap_bytes`, `decode_threads` 0..2 (2), `reverify_on_open`, `fsync_interval_ms`,
     *     `auto_finalize` (true) ;
     *   - diagnostic : `fingerprint` (false) : empreintes SHA-256 du décodage (définitions de
     *     `vq_fast_bench stages` : identité du calcul entre PC et téléphone) ;
     *   - sources multiples (EXPÉRIMENTAL, ABI 2.1) : `max_pipeline_threads` 3..64 ou null
     *     (null : max(16, fils de la source 0) ; toute configuration valide avant l'ABI 2.1 le
     *     reste) : fils de pipeline au plus, toutes sources confondues (une source compte front +
     *     1 + LDPC) ; `fusion_symbol_window` 1024..262144 (65536, ≈ 7 Mio) et
     *     `fusion_state_window` 64..65536 (4096) : tables bornées du collecteur commun ;
     *     veille (ABI 2.2) : `standby_after_frames` 0..100000 (60 ; 0 = jamais) : images
     *     TRAITÉES (finalisées par le front de la source) consécutives sans bandeau avant la
     *     veille, jamais une durée (pause, caméra muette ou redémarrée, retard d'ingestion
     *     n'y entrent pas) ; `standby_after_ms` : 0 seulement (veille coupée, ancien nom) ;
     *     `standby_every` 2..1000 (10) ; `standby_exempt` (liste d'indices de source, `[]`) :
     *     sources jamais en veille (la source de visée) ; si aucune source en marche n'est
     *     exempte, la première déclarée encore en marche l'est ; `standby_single_source` (false :
     *     la veille n'agit qu'à partir de deux sources en marche ; une session à une source est
     *     inchangée ; true, essais seulement : sans exemption implicite). La source 0 est créée
     *     ici avec les réglages du pipeline ci-dessus ;
     *   - RECHERCHE (ABI 2.3, exiger `abi_minor >= 3`) : `ruler_purity` 0.50..1.00 (0.70
     *     depuis ABI 2.4, 0.95 avant) : pureté minimale des règles latérales d'une rangée propre
     *     du front FF1, seuil commun à toutes les sources de la session ; 0.95 redonne le
     *     décodage d'avant ABI 2.4 ; valeur effective dans `config.ruler_purity` de
     *     l'instantané, de la trace et du bilan.
     * @return handle opaque (> 0), à détruire par [nativeFastDestroy].
     */
    @JvmStatic external fun nativeFastCreate(storeDir: String, configJson: String): Long

    /**
     * Ferme la session rapide : arrêt du pipeline (les images en file sont traitées, les états
     * ouverts clos et décodés), ingestion de tout, décodages RaptorQ en cours terminés, données
     * rendues durables (fsync), trace fermée, magasin libéré. Ni publication ni SHA-256 complet,
     * ni confirmation d'un manifeste en attente. BLOQUANT (vidage du pipeline et décodages en
     * cours) : jamais sur le fil principal ni dans `runBlocking` depuis `onCleared` ; fil de
     * fond ou `Dispatchers.IO`. Idempotent ; handle inconnu (ou P0) ignoré. Une session
     * interrompue est reprise par un nouveau handle sur le même magasin dès que son manifeste
     * réapparaît (aucune confirmation demandée).
     */
    @JvmStatic external fun nativeFastDestroy(handle: Long)

    /**
     * Soumet le plan Y d'une image au pipeline temps réel. N'attend JAMAIS le traitement :
     * validation, verrou court, copie du plan dans un tampon recyclé du pipeline (mesurée :
     * `pipeline.latency_ms.submit`), puis retour. Aucune E/S disque, aucune allocation par
     * image en régime établi.
     *
     * Contrat mémoire identique à [nativeProcessFrame] : [yPlane] DIRECT
     * (`Image.planes[0].buffer`), lu depuis son adresse de base sur `capacity()` octets pendant
     * l'appel seulement ; fermer l'`Image` APRÈS le retour.
     *
     * @param width largeur 2..16384 ; @param height hauteur 2..16384.
     * @param rowStride `planes[0].rowStride` (≥ largeur) ; le tampon doit contenir au moins
     *   `(height − 1)·rowStride + width` octets, sinon [E_BUFFER_TOO_SMALL].
     * @param pixelStride doit valoir 1 (plan Y de `YUV_420_888`), sinon [E_INVALID_ARGUMENT].
     * @param timestampNs `Image.timestamp` (horloge capteur), négatif = inconnu.
     * @param frameNumber `CaptureResult.getFrameNumber()` (ou rang de l'image d'un jeu
     *   rejoué) ; négatif = numérotation par la session. Un saut de numéro compte comme des
     *   images perdues par la caméra.
     * @param droppedBefore images perdues avant celle-ci si l'application les connaît ;
     *   négatif = déduit du saut de [frameNumber].
     * @return [FAST_ACCEPTED], ou [E_QUEUE_FULL], [E_INVALID_ARGUMENT], [E_BUFFER_TOO_SMALL],
     *   [E_PAUSED], [E_CLOSED] (finalisée), [E_INVALID_HANDLE], [E_INTERNAL]. Jamais d'exception.
     */
    @JvmStatic external fun nativeFastSubmitFrame(
        handle: Long,
        yPlane: ByteBuffer,
        width: Int,
        height: Int,
        rowStride: Int,
        pixelStride: Int,
        timestampNs: Long,
        frameNumber: Long,
        droppedBefore: Int,
    ): Int

    /**
     * Instantané JSON de la session rapide (4–10 Hz ; ≈ 8 à 11 Kio). Uniquement des grandeurs
     * relevées ; inconnu = `null`. Les compteurs du pipeline sont relus au plus une fois par
     * seconde (`pipeline.stats_age_ms`), le reste est à jour à l'appel. Champs :
     *
     * - `abi` (2), `profile` (`"FF1"`), `state` (état vq-rx : `SEARCHING`, `MANIFEST_PENDING`,
     *   `AWAIT_CONFIRMATION`, `RECEIVING`, `FINAL_VERIFY`, `COMPLETE`, `PAUSED`, `LOW_STORAGE`,
     *   `ERROR`), `paused`, `finished` (finalisation faite, quelle qu'en soit l'issue : ne dit
     *   pas que le fichier est reçu), `accept` ; `error`,
     *   `background_error`, `last_rejection`, `refusal` ;
     * - `time` : `{since_create_ms, active_ms, first_frame_ms, attach_ms, complete_ms}` ;
     * - `frames` (fil appelant et front) : `{submitted, accepted, refused_queue_full,
     *   refused_invalid, refused_buffer_too_small, refused_paused, refused_closed,
     *   internal_errors, camera_dropped, processed, locked, with_banner, last_width,
     *   last_height, last_timestamp_ns, last_error}` ;
     * - `states` : `{decoded, mire, abandoned_before_calibration, abandoned_before_ldpc,
     *   ldpc_capped}` ; `blocks` : `{shown, decoded, lost_not_converged, lost_crc, lost_erased,
     *   rejected_header, per_state, loss_decoded_states, loss_with_lost_states}` ;
     * - `ingest` : compteurs FF1 → vq-rx (`states`, `blocks`, `padding`, `refused_*`,
     *   `manifests`, `symbols`, `symbols_stored`, `symbols_buffered`, `symbols_duplicate`, …) ;
     * - `manifest` / `pending_manifest` : `{manifest_id, tag, safe_name, file_size, chunk_count,
     *   file_sha256, resumable}` (afficher `safe_name`, confirmer par [nativeFastConfirm] en mode
     *   `manual`) ; `foreign_manifests` : `[{manifest_id, tag, file_sha256, file_size, reason}]` ;
     * - `progress` : `{verified_bytes, file_size, fraction, chunk_count, missing, partial,
     *   decoding, verified, quarantined, symbols_needed, symbols_useful}` (octets PROUVÉS par
     *   Merkle ; symboles : même sens que dans l'instantané P0, ABI 2.5, absents avant) ou null ;
     * - `throughput` : `{window_ms (5000), window:{span_ms, fps_submitted, fps_processed,
     *   fps_sensor, states_per_s, blocks_per_s, verified_bytes_per_s, new_symbols_per_s},
     *   optical_verified_bytes, resumed_verified_bytes, verified_bytes_per_s_avg,
     *   seconds_useful_to_complete, useful_kio_s_sensor}` ;
     * - `final_file` : `{path, size, sha256, safe_name, manifest_id, manifest_sha256,
     *   sha256_reread}` (publié après SHA-256 complet ; `sha256_reread` après
     *   [nativeFastFinalize]) ; `events` : `[{kind, t_ms, detail}]` (32 derniers :
     *   `manifest_confirmed`, `manifest_refused`, `session_attached`, `complete`, `final_file`,
     *   `final_error`, `pipeline_panic`, `ingest_error`, `finished`) ;
     * - `pipeline` : `{running, threads_config [F, 1, L], counters:{submitted, accepted,
     *   refused_queue_full, evicted_predicted_covered, lost_consecutive, refused_invalid,
     *   refused_stopped, frames_processed, observations_skipped_covered, frames_all_skipped,
     *   states_closed, states_output, states_undecodable, abandoned_epoch,
     *   abandoned_before_calibration, abandoned_before_ldpc, ldpc_capped_states, forced_closes,
     *   states_never_seen, states_lost, worker_panicked, wall_s} (cumul des segments),
     *   segments (1 + reprises après pause), realtime_held,
     *   queues:{input, calib, ldpc : {capacity, max, mean}}, threads:[{name, busy_s,
     *   busy_fraction, busy_fraction_1s}], busy_threads, busy_threads_1s, tracking:{tracked,
     *   full_not_locked, full_control, full_lost, full_incoherent, tracked_three},
     *   stats_age_ms, stats_refresh_ms, stats_refresh_ms_max, stats_period_ms (relevé à 1 Hz,
     *   espacé jusqu'à 30 s si la copie des compteurs devient coûteuse),
     *   latency_ms:{submit, input_wait, front,
     *   front_order_wait, analysis, demod, calib_wait, calib, ldpc_wait, ldpc, state_total,
     *   ingest}}` ; chaque retard (ms) = `{n, mean, max, p50, p95 (cumulés, histogramme
     *   logarithmique ±1 %), recent_n, recent_p50, recent_p95, recent_max (1 024 derniers,
     *   exacts)}` ;
     * - `frames.refused_unknown_source` (ABI 2.1) : images refusées par [E_UNKNOWN_SOURCE] ;
     * - `cpu` : `{probe, frames_by_core:[{core, frames}], frames_core_changed,
     *   frames_without_core, pin_plan, pinning:[{name, cpus, error, observed_cpu}],
     *   topology:[{cpu, capacity, max_khz}], cur_khz:[…]}` ;
     * - `process` : `{rss_bytes, rss_peak_bytes, threads, cpu_time_ns, cpu_cores_1s,
     *   cpu_cores_avg}` (`/proc/self/status`, `CLOCK_PROCESS_CPUTIME_ID`) ;
     * - `device` : dernier [nativeFastSetDeviceState] + `thermal_status_name`, `age_ms` ;
     * - `storage` : `{temp_disk_bytes, temp_disk_cap, prebuffer_symbols}` ; `rx_counters` :
     *   compteurs bruts de vq-rx ; `fingerprint` : `{states, blocks_shown, blocks_decoded,
     *   decode_sha256, blocks_sha256, states_sha256}` ou null ; `trace` : `{active, lines,
     *   run_id}` ; `config` : réglages effectifs ;
     * - ABI 2.1, sources multiples (EXPÉRIMENTAL, schéma instable) : les sections ci-dessus sont
     *   le CUMUL de toutes les sources (identiques à la source 0 quand elle est seule) ;
     *   `sources` : `[{index, running, stopped, declarations, info, threads_config [F, 1, L],
     *   input_queue, segments, frames:{… comme frames …}, observation:{last:{generation,
     *   capture_number, timestamp_ns, exposure_ns, iso, rolling_shutter_skew_ns, focus_state,
     *   quality}, first_timestamp_ns, frames_with_timestamp, fps_sensor_avg}, states:{…},
     *   blocks:{…}, pipeline:{counters:{…}, realtime_held, queues:{…}}, submit_ms:{…}}]` ;
     *   `fusion` (collecteur commun) : `{sources:[{source, declared, active, ended, info, states,
     *   states_mire, states_repeated, states_exclusive, states_shared, states_other_emission,
     *   blocks, blocks_accepted, blocks_padding, blocks_refused, refused:{mire, no_tag, code,
     *   length, kind, esi, chunk}, manifests, symbols, symbols_new, symbols_stored,
     *   symbols_buffered, symbols_other_emission, symbols_dup_self, symbols_dup_other,
     *   symbols_dup_unattributed, symbols_for_verified, symbols_receiver_conflict, symbols_other,
     *   contradictions}], emission_tag, states_distinct, states_common, states_single,
     *   states_other_emission, overlap_states [[…]], overlap_symbols [[…]] (matrices indexées
     *   comme `fusion.sources`, diagonale = vus par la source), contradictions,
     *   contradictions_recent:[{tag, chunk, esi, source_a, source_b}], states_overflow,
     *   symbol_window:{capacity, len, evicted}, state_window:{…}}` ; chaque symbole remis tombe
     *   dans UNE colonne `symbols_*` ; `symbols_new` (= `symbols_stored`) = contribution marginale
     *   certaine : écrit pour la première fois dans la session ACTIVE ; `symbols_buffered` = tampon
     *   avant manifeste sans session active (potentiel, jamais compté nouveau) ;
     *   `symbols_other_emission` = autre étiquette que la session active (jamais nouveau) ; états
     *   et recouvrements décrits pour l'émission `emission_tag` (session active, sinon manifeste en
     *   attente), les autres émissions à part ; cumul des premières vues dans des tables bornées
     *   (une revisite après sortie de table est recomptée, voir `*_window.evicted`) ;
     *   `contradictions` = symboles distincts vus avec deux charges (une fois chacun ; source_a et
     *   source_b sont impliquées, aucune n'est désignée fautive) ; `config` : `max_pipeline_threads`, `fusion_symbol_window`,
     *   `fusion_state_window`. Nouveaux événements : `source_declared`, `source_stopped`,
     *   `source_ended`, `fusion_contradiction` ;
     * - ABI 2.2 : `frames.skipped_standby` ; `pipeline.counters` (global et par source) :
     *   `states_never_seen_no_banner` (compteurs sautés pendant une absence de bandeau LISIBLE :
     *   au moins 3 images sans bandeau lisible entre deux images à bandeau, aucune image retenue
     *   par la veille entre elles ; écran hors du champ ou bandeau illisible),
     *   `states_never_seen_standby` (au moins une image retenue par la veille entre deux images
     *   à bandeau), `states_never_seen_between` (le reste ; somme des trois =
     *   `states_never_seen`, inchangé), `type_skipped`, `type_excluded` ;
     *   `pipeline.latency_ms.front_lock_wait` et `finalize` (attente du verrou du front et
     *   finalisation, hors `front`) ; `throughput.aimed_s_union` (UNION des sources : secondes
     *   calendaires depuis le rattachement où au moins une source a ingéré une image à
     *   bandeau ; PAS comparable d'une configuration à l'autre, aucun débit n'en est tiré) ; par
     *   source : `standby:{enabled, exempt, exempt_implicit, active, entries, frames_skipped,
     *   standby_ms, frames_without_banner, wakeups, wake_frames_skipped,
     *   wake_frames_skipped_max, last_banner_age_ms}` (coût d'un réveil : images ignorées après
     *   l'image analysée qui a vu revenir le bandeau), `aimed_s` (secondes calendaires où CETTE
     *   source a ingéré une image à bandeau ; sous-compté en veille), `stalls:{count, max_ms,
     *   total_ms, open_ms}` (gel mesuré au front : au moins une seconde sans image finalisée
     *   alors que du travail attendait ; pause, caméra muette, veille, évictions, retard
     *   d'ingestion exclus ; `open_ms` : gel en cours), `latency_ms:{input_wait,
     *   front_lock_wait, front, analysis, demod, finalize, calib, ldpc, state_total}`,
     *   `types:[{type, states, blocks_shown, blocks_decoded}]` ; `fusion.sources[]` :
     *   `symbols_exclusive`, `symbols_shared` ; `fusion` : `symbols_distinct`, `symbols_common` ;
     *   `config` : `standby_after_frames`, `standby_every`, `standby_exempt`,
     *   `standby_single_source`.
     */
    @JvmStatic external fun nativeFastSnapshotJson(handle: Long): String

    /**
     * Accord de l'utilisateur pour le manifeste en attente (`pending_manifest.manifest_id`) :
     * crée la session sur disque (ou reprend la session persistée de même identifiant).
     * Erreurs : `[INVALID_ARGUMENT]`, `[UNKNOWN_MANIFEST]`, `[FILE_TOO_LARGE]`,
     * `[INSUFFICIENT_STORAGE]`, `[TAG_COLLISION]`, `[IO]`.
     */
    @JvmStatic external fun nativeFastConfirm(handle: Long, manifestIdHex: String)

    /**
     * Pause : images suivantes refusées ([E_PAUSED]) sans traitement ; le pipeline en cours
     * est arrêté (images en file et états ouverts décodés), tout est ingéré, puis le récepteur
     * est mis en pause et rendu durable. BLOQUANT (vidage du pipeline, quelques centaines de ms
     * sur le téléphone, NOT RUN) : `Dispatchers.IO`. Idempotent. `[INVALID_STATE]` après
     * [nativeFastFinalize].
     */
    @JvmStatic external fun nativeFastPause(handle: Long)

    /**
     * Reprise après [nativeFastPause] : pipeline NEUF (le trou de compteur d'états dû à la pause
     * n'est pas compté comme une perte du temps réel ; `pipeline.segments` + 1). Idempotent.
     * `[INVALID_STATE]` après la finalisation.
     */
    @JvmStatic external fun nativeFastResume(handle: Long)

    /**
     * Finalisation : arrêt DÉFINITIF du pipeline (images suivantes : [E_CLOSED]), ingestion de
     * tout ce qui reste, décodages terminés ; si tous les chunks sont prouvés : SHA-256 complet,
     * publication de `final/<nom assaini>` et SHA-256 RELU sur disque. BLOQUANT :
     * `Dispatchers.IO`. Rend `{abi, status, reason, final_file, snapshot}` où `status` vaut
     * `PASS` (SHA-256 RELU sur disque égal au manifeste, et à `expect_sha256` s'il est donné ;
     * jamais PASS sans relecture : relecture impossible = `FAIL`), `FAIL`, `INCOMPLETE`,
     * `REFUSED`, `SUSPENDED` ou
     * `NOTHING_RECEIVED`, et `reason` dit aussi si le temps réel a tenu. Une seconde
     * finalisation est refusée (`[INVALID_STATE]`) ; l'instantané reste lisible jusqu'à
     * [nativeFastDestroy].
     */
    @JvmStatic external fun nativeFastFinalize(handle: Long): String

    /**
     * État de l'appareil relevé par l'application (le natif ne lit aucun capteur), reporté dans
     * l'instantané (`device`) et chaque ligne de trace. JSON, champs facultatifs, champ inconnu
     * refusé : `thermal_status` (`PowerManager.currentThermalStatus`, 0..6 ; négatif = inconnu),
     * `thermal_headroom` (`getThermalHeadroom`), `battery_current_ua` (`BATTERY_PROPERTY_
     * CURRENT_NOW`, signe propre à l'appareil), `battery_voltage_mv`, `battery_temperature_dc`
     * (dixièmes de °C), `battery_level_pct`, `charging` (`isCharging` : la batterie se charge
     * réellement), `plugged` (`EXTRA_PLUGGED` : 0 = aucun câble ; branché, le courant de batterie
     * ne mesure pas la consommation). À appeler à 1 Hz pendant une mesure.
     */
    @JvmStatic external fun nativeFastSetDeviceState(handle: Long, deviceJson: String)

    /**
     * Trace JSONL locale ([path] créé ou remplacé) : une ligne par seconde (`progress`) portant
     * TOUT l'instantané à plat (mêmes champs que [nativeFastSnapshotJson], `config` et
     * topologie seulement sur `start`), plus `run_id`, `monotonic_ns`, `source = "materiel"`,
     * `event` (`start`, `progress`, `pause`, `resume`, `finish`, `stop`) et `reason`. De 11
     * à 23 Kio par ligne pour une ou deux sources (de 40 à 80 Mio par heure), sans borne. Aucun contenu de fichier. Remplace une trace en cours.
     */
    @JvmStatic external fun nativeFastStartTrace(handle: Long, path: String)

    /** Ligne `stop` et fermeture de la trace. Sans effet si aucune trace. */
    @JvmStatic external fun nativeFastStopTrace(handle: Long)

    // ================================================================== sources multiples (ABI 2.1)
    //
    // EXPÉRIMENTAL, contrat instable (directive du 2026-12-09, étapes MS1 et MS3). 1 à 8 sources
    // optiques (indices 0 à 7 ; caméras physiques d'un même appareil, de résolutions et cadences
    // différentes) alimentent UNE session rapide : un pipeline par source, un collecteur commun,
    // un seul récepteur vq-rx persistant (union des blocs décodés, aucune fusion de LLR, aucune
    // synchronisation matérielle requise, émission inchangée). La source 0 est créée par
    // [nativeFastCreate] et alimentée par [nativeFastSubmitFrame] ou
    // [nativeFastSubmitFrameSource] avec `sourceIndex = 0`. Pause, reprise, finalisation et
    // destruction valent pour toutes les sources. Exiger `abi_minor >= ABI_MINOR`.

    /**
     * Déclare la source [sourceIndex] (0..7) et sa description statique ; pour une source
     * nouvelle ou arrêtée, démarre son pipeline. BLOQUANT (création de fils) : `Dispatchers.IO`.
     * Pendant une pause, le pipeline démarre à la reprise.
     *
     * @param sourceJson JSON, vide = défauts ; champ inconnu = `[INVALID_ARGUMENT]` :
     *   `{"front_threads": 1..8, "ldpc_threads": 1..8, "input_queue": 1..4096,
     *   "standby_exempt": bool, "info": {…}}` (réglages du pipeline, défauts : ceux de
     *   [nativeFastCreate] ; une source en marche ne change pas de réglages : `[INVALID_STATE]`,
     *   l'arrêter d'abord ; `standby_exempt` : exemption de veille de cette source, modifiable
     *   en marche, absent = inchangée, à la création : `standby_exempt` de [nativeFastCreate]) ;
     *   `info`, tout facultatif
     *   et transporté sans logique : `label` (64 caractères, libre, JAMAIS un identifiant matériel
     *   ni un numéro de série), `generation` (session de capture), `width`, `height`,
     *   `pixel_format`, `orientation_deg` (0, 90, 180, 270), `crop` `{x, y, width, height}`,
     *   `focal_length_mm`, `intrinsics` `{fx, fy, cx, cy, skew}`, `extrinsics` `{rotation:
     *   [x, y, z, w], translation: [x, y, z]}`, `distortion` (16 coefficients au plus),
     *   `timestamp_base`, `sync` (textes libres de 32 caractères).
     * Erreurs : `[INVALID_ARGUMENT]` (indice, JSON, budget de fils `max_pipeline_threads`
     * dépassé), `[INVALID_STATE]` (source en marche, session finalisée), `[CLOSED]`.
     */
    @JvmStatic external fun nativeFastDeclareSource(handle: Long, sourceIndex: Int, sourceJson: String)

    /**
     * Soumet le plan Y d'une image de la source [sourceIndex] : même contrat que
     * [nativeFastSubmitFrame] (ByteBuffer DIRECT lu pendant l'appel seulement, fermer l'`Image`
     * APRÈS le retour, jamais d'attente du traitement, verrous de CETTE source seulement, aucune
     * allocation par image).
     *
     * @param timestampNs `Image.timestamp` (horloge capteur), négatif = inconnu.
     * @param exposureNs `SENSOR_EXPOSURE_TIME`, négatif = inconnu.
     * @param iso `SENSOR_SENSITIVITY`, négatif = inconnu.
     * @param rollingShutterSkewNs `SENSOR_ROLLING_SHUTTER_SKEW`, négatif = inconnu.
     *   Ces métadonnées sont journalisées (`sources[].observation.last`), sans logique.
     * @param captureNumber numéro d'image de la caméra (`CaptureResult.getFrameNumber()` ou
     *   compteur de l'application), négatif = inconnu (numérotation par la session) ; un saut
     *   de numéro compte des images perdues par la caméra (`sources[].frames.camera_dropped`).
     * @param generation génération de la session de capture (incrémentée à chaque réouverture
     *   de la caméra), négatif = inconnue ; un changement fait repartir la numérotation de la
     *   source sans perte inventée.
     * @return [FAST_ACCEPTED], [FAST_SKIPPED_STANDBY], ou [E_UNKNOWN_SOURCE], [E_QUEUE_FULL], [E_INVALID_ARGUMENT],
     *   [E_BUFFER_TOO_SMALL], [E_PAUSED], [E_CLOSED], [E_INVALID_HANDLE], [E_INTERNAL]. Jamais
     *   d'exception.
     */
    @JvmStatic external fun nativeFastSubmitFrameSource(
        handle: Long,
        sourceIndex: Int,
        yPlane: ByteBuffer,
        width: Int,
        height: Int,
        rowStride: Int,
        pixelStride: Int,
        timestampNs: Long,
        exposureNs: Long,
        iso: Int,
        rollingShutterSkewNs: Long,
        captureNumber: Long,
        generation: Int,
    ): Int

    /**
     * Arrête la source [sourceIndex] (capteur perdu, repli vers moins de sources) : ses images
     * suivantes sont refusées ([E_UNKNOWN_SOURCE]), son pipeline est vidé et tout ce qu'il a
     * démodulé est ingéré ; RIEN de la progression acquise n'est perdu, les autres sources
     * continuent. BLOQUANT : `Dispatchers.IO`. Idempotent ; [nativeFastDeclareSource] la
     * redémarre. Erreurs : `[INVALID_ARGUMENT]` (source inconnue), `[INVALID_STATE]`
     * (finalisée), `[CLOSED]`.
     */
    @JvmStatic external fun nativeFastStopSource(handle: Long, sourceIndex: Int)
}
