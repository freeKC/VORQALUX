package com.vorqalux.receiver.tx

import com.vorqalux.receiver.engine.StreamCopy
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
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

    /**
     * Fichier préparé, sous les noms de champs qu'affichent les écrans. Le nom annoncé par le manifeste
     * n'y est pas : le SDK ne le donne qu'au démarrage (`startJson`), les écrans montrent celui du fichier copié.
     */
    fun prepared(fileSize: Long, chunkCount: Int, fileSha256: ByteArray): JsonObject = buildJsonObject {
        put("file_size", fileSize)
        put("file_sha256", StreamCopy.hex(fileSha256))
        put("chunk_count", chunkCount)
    }

    /** Lignes clé : valeur d'un bilan d'émission (`finishJson`). */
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

    /** Résumé d'une ligne du démarrage (`startJson`). */
    fun startLine(o: JsonObject): String {
        val w = long(o, "frame_width")
        val h = long(o, "frame_height")
        val hz = double(o, "refresh_hz")?.let { TxCadence.formatHz(it) } ?: "-"
        val ms = double(o, "state_ms_effective")?.let { TxCadence.formatMs(it) } ?: "-"
        val zone = "zone ${long(o, "zone_width") ?: "-"}×${long(o, "zone_height") ?: "-"}, "
        val origin = " en (${long(o, "origin_x") ?: "-"}, ${long(o, "origin_y") ?: "-"})"
        val program = string(o, "fit", "program")?.let { ", $it" } ?: ""
        return zone + "trame ${w ?: "-"}×${h ?: "-"}$origin, M = ${long(o, "module") ?: "-"}$program, $hz, " +
            "tenue ${long(o, "hold") ?: "-"} ($ms par état)"
    }

    /** Objet `fit` (trame décidée par la règle partagée) d'une réponse native, ou null. */
    fun fit(o: JsonObject): JsonObject? = o["fit"] as? JsonObject

    /** Refus motivé d'une prévisualisation (`ok` faux), ou null si une trame est possible. */
    fun previewRefusal(o: JsonObject): String? = if (bool(o, "ok") == false) string(o, "error") ?: "refus sans motif" else null

    private fun fr(v: Double?, d: Int): String = v?.let { String.format(Locale.FRANCE, "%.${d}f", it) } ?: "-"

    /** Lignes clé : valeur d'une trame décidée par la règle (objet `fit`) ; valeurs CALCULÉES. */
    fun fitLines(f: JsonObject): List<Pair<String, String>> {
        val single = bool(f, "single_type") == true
        return listOf(
            "Zone" to "${long(f, "zone_width") ?: "-"} × ${long(f, "zone_height") ?: "-"} px",
            "Trame émise" to "${long(f, "frame_width") ?: "-"} × ${long(f, "frame_height") ?: "-"} px, origine " +
                "(${long(f, "origin_x") ?: "-"}, ${long(f, "origin_y") ?: "-"})",
            "Module" to "M = ${long(f, "module") ?: "-"} (demandé ${long(f, "module_requested") ?: "-"})",
            (if (single) "Type unique" else "Programme émis") to (string(f, "program") ?: "-"),
            "États par seconde" to "${fr(double(f, "states_per_s"), 2)} (tenue ${long(f, "hold") ?: "-"} à " +
                "${double(f, "refresh_hz")?.let { TxCadence.formatHz(it) } ?: "-"})",
            "Débit brut calculé" to "${fr(double(f, "raw_kio_s"), 1)} Kio/s",
            "Débit NET D5 calculé" to "${fr(double(f, "net_kio_s"), 1)} Kio/s",
        )
    }

    /** Une ligne par type de la trame (blocs, symboles, cadence, débit brut ; CALCUL). */
    fun fitTypes(f: JsonObject): List<String> =
        (f["types"] as? JsonArray)?.mapNotNull { it as? JsonObject }?.map { t ->
            "${string(t, "kind") ?: "-"} ×${long(t, "count") ?: "-"} : B = ${long(t, "blocks") ?: "-"}, " +
                "S = ${long(t, "data_symbols") ?: "-"}, ${fr(double(t, "states_per_s"), 2)} états/s, " +
                "brut ${fr(double(t, "raw_kio_s"), 1)} Kio/s"
        } ?: emptyList()

    /** Replis de la règle (vide : réglages demandés gardés). */
    fun fallbacks(f: JsonObject): List<String> = strings(f, "fallbacks")

    /** Résumé court pour la barre d'application pendant l'émission. */
    fun fitShort(f: JsonObject): String =
        "${long(f, "frame_width") ?: "-"}×${long(f, "frame_height") ?: "-"}\nM = ${long(f, "module") ?: "-"}\n" +
            "${fr(double(f, "states_per_s"), 1)} ét./s"
}
