package com.vorqalux.receiver.tx

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.longOrNull
import java.util.Locale

/**
 * Lecture des JSON natifs de l'émission (préparation, démarrage, bilan) pour l'affichage
 * (fonctions pures, testées en JVM). Aucune valeur n'est inventée : une valeur absente reste
 * null et s'affiche « - ».
 */
object TxReport {
    private val json = Json { ignoreUnknownKeys = true }

    /** Objet JSON, ou null si le texte n'en est pas un. */
    fun parse(text: String): JsonObject? = runCatching { json.parseToJsonElement(text) as? JsonObject }.getOrNull()

    private fun JsonObject.path(vararg keys: String): JsonElement? {
        var cur: JsonElement? = this
        for (k in keys) cur = (cur as? JsonObject)?.get(k)
        return cur?.takeUnless { it is JsonNull }
    }

    fun long(o: JsonObject, vararg keys: String): Long? = (o.path(*keys) as? JsonPrimitive)?.longOrNull
    fun double(o: JsonObject, vararg keys: String): Double? = (o.path(*keys) as? JsonPrimitive)?.doubleOrNull
    fun bool(o: JsonObject, vararg keys: String): Boolean? = (o.path(*keys) as? JsonPrimitive)?.booleanOrNull
    fun string(o: JsonObject, vararg keys: String): String? = (o.path(*keys) as? JsonPrimitive)?.takeIf { it.isString }?.content
    fun strings(o: JsonObject, vararg keys: String): List<String> =
        (o.path(*keys) as? JsonArray)?.mapNotNull { (it as? JsonPrimitive)?.takeIf { p -> p.isString }?.content } ?: emptyList()

    /** Lignes clé : valeur d'un bilan d'émission (`nativeFinish`). */
    fun reportLines(o: JsonObject): List<Pair<String, String>> {
        val n = { v: Number? -> v?.toString() ?: "-" }
        val pct = { v: Double? -> v?.let { String.format(Locale.FRANCE, "%.2f %%", it * 100) } ?: "-" }
        val num = { v: Double?, d: Int -> v?.let { String.format(Locale.FRANCE, "%.${d}f", it) } ?: "-" }
        return listOf(
            "Arrêt" to (string(o, "stopped_by") ?: "-"),
            "Fichier" to (string(o, "emission", "file_name") ?: "-"),
            "Écran" to (string(o, "display") ?: "-"),
            "Cadence mesurée" to (double(o, "refresh_hz")?.let { TxCadence.formatHz(it) } ?: "-"),
            "Tenue" to "${n(long(o, "hold"))} rafraîchissements (${double(o, "state_ms_effective")?.let { TxCadence.formatMs(it) } ?: "-"})",
            "États montrés" to n(long(o, "states_shown")),
            "Présentations" to n(long(o, "presents", "presents")),
            "États prolongés" to "${n(long(o, "presents", "states_prolonged"))} (${pct(double(o, "presents", "prolonged_ratio"))})",
            "Présentations faute d'état prêt" to n(long(o, "presents", "underflow_presents")),
            "Rafraîchissements manqués (estimation)" to n(long(o, "presents", "missed_refreshes_est")),
            "États par seconde" to num(double(o, "presents", "states_per_s"), 2),
            "Préparation d'un état p99" to (double(o, "presents", "prep_ms", "p99")?.let { TxCadence.formatMs(it) } ?: "-"),
            "Journal" to (string(o, "txlog", "path") ?: "aucun"),
        )
    }

    /** Résumé d'une ligne du démarrage (`nativeStart`). */
    fun startLine(o: JsonObject): String {
        val w = long(o, "frame_width")
        val h = long(o, "frame_height")
        val hz = double(o, "refresh_hz")?.let { TxCadence.formatHz(it) } ?: "-"
        val ms = double(o, "state_ms_effective")?.let { TxCadence.formatMs(it) } ?: "-"
        return "trame ${w ?: "-"}×${h ?: "-"}, M = ${long(o, "module") ?: "-"}, $hz, tenue ${long(o, "hold") ?: "-"} ($ms par état)"
    }
}
