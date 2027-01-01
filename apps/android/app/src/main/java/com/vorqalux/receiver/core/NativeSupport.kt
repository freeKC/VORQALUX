package com.vorqalux.receiver.core

import com.vorqalux.sdk.VorqaluxException
import com.vorqalux.sdk.VqStatus
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * Texte d'une erreur tel que le cœur l'a écrit (`[CODE] …`) : [VorqaluxException] y ajoute son code
 * (« (code -12, E_IO) »), retiré ici pour que les messages montrés restent les mêmes.
 */
fun sdkText(t: Throwable): String? =
    if (t is VorqaluxException) t.message?.removeSuffix(" (code ${t.code}, ${VqStatus.name(t.code)})") else t.message

/**
 * Erreur native décodée : code stable (ex. `FILE_TOO_LARGE`) et message. Le code vient de
 * [VorqaluxException.code] pour le SDK, des crochets du message pour l'ancien pont (profil P0).
 */
data class NativeError(val code: String?, val message: String) {
    /** Libellé français destiné à l'utilisateur. */
    fun userText(): String {
        val hint = when (code) {
            "FILE_TOO_LARGE" -> "Fichier trop volumineux pour la limite configurée."
            "INSUFFICIENT_STORAGE" -> "Espace de stockage insuffisant pour ce fichier et ses données temporaires."
            "UNKNOWN_MANIFEST" -> "Manifeste inconnu (il n'est plus en attente)."
            "TAG_COLLISION" -> "Deux manifestes partagent la même étiquette : session suspendue."
            "NOT_COMPLETE" -> "Tous les chunks ne sont pas encore vérifiés."
            "FINAL_HASH_MISMATCH" -> "Le SHA-256 final ne correspond pas au manifeste : rien n'a été publié."
            "STORE_IN_USE" -> "Le magasin de sessions est déjà ouvert."
            "IO" -> "Erreur d'entrée/sortie du stockage."
            "INVALID_HANDLE", "CLOSED" -> "Session native fermée."
            "OUT_OF_MEMORY" -> "Mémoire insuffisante."
            else -> null
        }
        return if (hint != null) "$hint ($message)" else message
    }

    companion object {
        private val pattern = Regex("^\\[([A-Z_]+)]\\s*(.*)$", RegexOption.DOT_MATCHES_ALL)

        /** Décode une exception du SDK ou de l'ancien pont JNI. */
        fun from(t: Throwable): NativeError {
            val msg = sdkText(t) ?: t.javaClass.simpleName
            val m = pattern.find(msg.trim())
            val code = if (t is VorqaluxException) nameOf(t.code) else m?.groupValues?.get(1)
            return NativeError(code, m?.groupValues?.get(2) ?: msg)
        }

        /** Nom d'un code du SDK dans le vocabulaire de l'application, celui de l'ancien pont. */
        private fun nameOf(code: Int): String =
            if (code == VqStatus.E_UNKNOWN_SESSION) "UNKNOWN_MANIFEST" else VqStatus.name(code).removePrefix("E_")
    }
}

/** Libellé d'un code de retour négatif de [NativeCore.nativeProcessFrame]. */
fun processFrameCodeName(code: Int): String = when (code) {
    NativeCore.E_INVALID_HANDLE -> "E_INVALID_HANDLE"
    NativeCore.E_INVALID_ARGUMENT -> "E_INVALID_ARGUMENT"
    NativeCore.E_BUFFER_TOO_SMALL -> "E_BUFFER_TOO_SMALL"
    NativeCore.E_BUSY -> "E_BUSY"
    NativeCore.E_PAUSED -> "E_PAUSED"
    NativeCore.E_CLOSED -> "E_CLOSED"
    NativeCore.E_BACKLOG_FULL -> "E_BACKLOG_FULL"
    NativeCore.E_INTERNAL -> "E_INTERNAL"
    else -> if (code >= 0) "OK" else "E_$code"
}

/**
 * Configuration JSON passée à [NativeCore.nativeCreate] (champs de crates/ffi/src/session/config.rs).
 *
 * @param diskBudgetBytes min(plafond utilisateur, espace libre StatFs) au moment de la création.
 * @param decodeThreads 0..2 threads RaptorQ/Merkle.
 */
data class NativeConfig(
    val diskBudgetBytes: Long?,
    val decodeThreads: Int = 2,
    val demodThreads: Int = 0,
    val backlogFrames: Int = 8,
    val autoFinalize: Boolean = true,
    val maxFileSizeBytes: Long? = null,
) {
    init {
        require(decodeThreads in 0..2) { "decode_threads 0..2" }
        require(demodThreads in 0..16) { "demod_threads 0..16" }
        require(backlogFrames in 1..64) { "backlog_frames 1..64" }
        require(diskBudgetBytes == null || diskBudgetBytes >= 0) { "disk_budget_bytes ≥ 0" }
    }

    fun toJson(): String = buildJsonObject {
        // Absent = null côté natif (aucun plafond disque).
        if (diskBudgetBytes != null) put("disk_budget_bytes", diskBudgetBytes)
        put("decode_threads", decodeThreads)
        put("demod_threads", demodThreads)
        put("backlog_frames", backlogFrames)
        put("auto_finalize", autoFinalize)
        if (maxFileSizeBytes != null) put("max_file_size_bytes", maxFileSizeBytes)
    }.toString()

    companion object {
        /** Budget disque = min(plafond utilisateur, espace libre), plafond null = espace libre. */
        fun diskBudget(userCapBytes: Long?, freeBytes: Long): Long =
            if (userCapBytes == null) freeBytes.coerceAtLeast(0) else minOf(userCapBytes, freeBytes).coerceAtLeast(0)
    }
}

/**
 * Conseils de cadrage dérivés de l'instantané natif (seuils indicatifs, à calibrer sur
 * matériel : cf. research/reports/M3_android.md). Aucune valeur n'est inventée : sans mesure, pas
 * de conseil.
 */
object Advice {
    /** En dessous : écran trop petit (B lisible jusqu'à ≈ 3,4 px en simulation, M2). */
    const val MACRO_CELL_TOO_SMALL_PX = 3.0

    /** En dessous : voies fines H/V/D peu probables. */
    const val MACRO_CELL_FINE_LANES_PX = 5.0

    /** Taux de CRC de B sur 5 s en dessous duquel la lecture est jugée difficile. */
    const val LOW_CRC_RATE = 0.3

    fun of(s: Snapshot): List<String> {
        val out = mutableListOf<String>()
        val sc = s.screen
        when (s.state) {
            "LOST" -> out += "Écran perdu : recadrez l'écran émetteur en entier."
            "PAUSED" -> return listOf("Réception en pause.")
        }
        if (!sc.locked) {
            if (s.frames.processed > 0 && s.state != "LOST") {
                out += "Cadrez l'écran émetteur en entier : les 4 marqueurs d'angle doivent être visibles."
            }
            return out
        }
        val px = sc.macroCellPx
        if (px != null) {
            if (px < MACRO_CELL_TOO_SMALL_PX) {
                out += "Écran trop petit dans l'image : rapprochez-vous."
            } else if (px < MACRO_CELL_FINE_LANES_PX && s.activeLanes.all { it == "B" }) {
                out += "Rapprochez-vous pour lire les voies fines H/V/D."
            }
        }
        val mask = sc.markersMask
        if (mask != null && mask != 0x0F) {
            out += "Centrez l'écran : un marqueur d'angle est masqué ou hors champ."
        }
        val b = s.laneB
        val rate = b?.crcRate5s
        if (rate != null && b.attempts > 0 && rate < LOW_CRC_RATE) {
            out += "Lecture difficile (trop flou, reflets) : touchez l'aperçu pour refaire le point."
        }
        return out
    }

    /** Nombre de marqueurs utilisés (bits du masque). */
    fun markerCount(mask: Int?): Int? = mask?.let { Integer.bitCount(it and 0x0F) }
}
