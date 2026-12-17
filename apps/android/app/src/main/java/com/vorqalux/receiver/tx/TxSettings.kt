package com.vorqalux.receiver.tx

import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * Réglages de l'émission (mode avancé), envoyés en JSON à `TxNative.nativeStart` (champs de
 * `crates/ffi-tx/src/settings.rs`, `EmitSettings`). Les défauts partent de l'émission de
 * référence de l'émetteur Windows pour une webcam :
 * `send FICHIER --profile fast --program "c2:3x4,c2:2x3,c4:3x4,c8:0x5" --hold 6 --module 20 --loop`,
 * avec un seul changement : le type robuste c8:0 y est remplacé par c6:0, à parts égales
 * ([DEFAULT_PROGRAM]) ; la tenue est exprimée en TEMPS (50 ms = 6 rafraîchissements à 120 Hz, 3
 * à 60 Hz). Le cœur natif a les mêmes défauts ; l'application envoie toujours tous les champs.
 *
 * @param program programme de types (vide : session à un type, [code] et [cell]).
 * @param module module DEMANDÉ en pixels physiques ; null : 20. La règle partagée de la façade le
 *   garde s'il tient dans la zone d'émission, sinon le réduit (et au besoin retire des types) :
 *   la trame prévue est montrée avant le démarrage.
 * @param stateMs durée d'un état (ms).
 * @param looped carrousel continu jusqu'à l'arrêt (sinon un seul tour, refusé avec un programme mêlé).
 * @param marginPx marge supplémentaire autour de la trame (pixels physiques), en plus de celles
 *   qu'imposent l'encoche et les coins arrondis.
 * @param allowScaled émettre même si la surface n'est pas à la résolution native de l'écran
 *   (pixels NON exacts : déconseillé, essais seulement).
 * @param fullScreen plein écran SANS habillage (mode avancé : barres du système masquées, pas de
 *   barre d'application, arrêt par appui) ; défaut : sous l'habillage (barre avec « Arrêter »).
 * @param portrait émission en portrait (trame plus haute que large) ; défaut : paysage.
 */
data class TxSettings(
    val program: String = DEFAULT_PROGRAM,
    val code: Int = 1,
    val cell: Int = 2,
    val module: Int? = null,
    val stateMs: Double = REFERENCE_STATE_MS,
    val looped: Boolean = true,
    val epsilon: Double = 0.10,
    val renderThreads: Int = 4,
    val initialCounter: Long? = null,
    val marginPx: Int = 8,
    val allowScaled: Boolean = false,
    val fullScreen: Boolean = false,
    val portrait: Boolean = false,
) {
    /** JSON des réglages natifs (les champs propres à l'application, marge, mise à l'échelle, surface et orientation, n'y sont pas). */
    fun toNativeJson(): JsonObject = buildJsonObject {
        val p = program.trim()
        if (p.isEmpty()) {
            put("program", JsonNull)
            put("code", code)
            put("cell", cell)
        } else {
            put("program", p)
        }
        if (module == null) put("module", JsonNull) else put("module", module)
        put("state_ms", stateMs)
        put("epsilon", epsilon)
        put("looped", looped)
        put("render_threads", renderThreads)
        if (initialCounter == null) put("initial_counter", JsonNull) else put("initial_counter", initialCounter)
    }

    /** Refus explicites avant l'appel natif (le cœur refait tous les contrôles) ; null si rien à redire. */
    fun problem(): String? = when {
        program.isNotBlank() && !PROGRAM_PATTERN.matches(program.trim()) ->
            "programme « $program » : forme attendue c2:3x4,c8:0x12 (cellule:code x nombre)"
        program.isBlank() && code !in 0..3 -> "code $code hors de 0 à 3"
        program.isBlank() && cell !in CELLS -> "cellule $cell px non admise (${CELLS.joinToString(", ")})"
        module != null && module !in 6..64 -> "module $module hors de 6 à 64"
        !(stateMs.isFinite() && stateMs > 0 && stateMs <= 2000) -> "durée d'état $stateMs ms hors de ]0, 2000]"
        !(epsilon.isFinite() && epsilon in 0.0..1.0) -> "ε = $epsilon hors de [0, 1]"
        renderThreads !in 1..32 -> "fils de rendu $renderThreads hors de 1 à 32"
        initialCounter != null && initialCounter !in 0L..0xFFFF_FFFFL -> "compteur initial hors de 0 à 4294967295"
        marginPx !in 0..400 -> "marge $marginPx px hors de 0 à 400"
        else -> null
    }

    /** Résumé d'une ligne (écran d'envoi). */
    fun summary(): String {
        val prog = program.ifBlank { "un type c$cell, code $code" }
        val m = module?.let { "M demandé = $it" } ?: "M demandé = 20"
        val surface = if (fullScreen) "plein écran sans habillage" else "sous l'habillage"
        val orientation = if (portrait) "portrait" else "paysage"
        return "$prog · ${TxCadence.formatMs(stateMs)} par état · $m" + (if (looped) " · en boucle" else " · un tour") +
            " · $surface · $orientation"
    }

    companion object {
        /**
         * Programme de types de l'émission de référence (séance G-C). N'est plus le défaut de
         * l'application ([DEFAULT_PROGRAM]) ; gardé pour les essais qui rejouent la référence.
         */
        const val REFERENCE_PROGRAM = "c2:3x4,c2:2x3,c4:3x4,c8:0x5"

        /**
         * Programme émis par défaut (parcours simple, partage, défauts des outils experts) : celui
         * de la référence où le type robuste c8:0 est remplacé par c6:0, à parts égales ; types
         * rapides inchangés. Décision du propriétaire du 2026-12-13 au soir, d'après la séance du
         * même jour (`research/reports/SEANCE_webcam_2026-12-13.md`) : une webcam de portable ne lit,
         * dans la référence, que c8:0 (2 symboles par état), alors qu'elle lit c6:0 (8 symboles
         * par état en plein écran, 96 % des blocs décodés). Même valeur que `DEFAULT_PROGRAM` de
         * `crates/ffi-tx/src/settings.rs`.
         */
        const val DEFAULT_PROGRAM = "c2:3x4,c2:2x3,c4:3x4,c6:0x5"

        /** Tenue 6 à 120 Hz. */
        const val REFERENCE_STATE_MS = 50.0

        /** Cellules admises (px). */
        val CELLS = listOf(2, 3, 4, 6, 8, 12)

        private val PROGRAM_PATTERN = Regex("""^c\d{1,2}:\dx\d{1,2}(,c\d{1,2}:\dx\d{1,2})*$""")
    }
}
