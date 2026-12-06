package com.vorqalux.lab

import java.util.Locale

/**
 * Écriture JSON minimale et déterministe (aucune dépendance : org.json n'existe pas dans les tests
 * JVM). L'ordre des clés est celui d'insertion. Les nombres flottants non finis deviennent null.
 */
object Json {
    fun quote(s: String): String {
        val sb = StringBuilder(s.length + 2)
        sb.append('"')
        for (c in s) {
            when (c) {
                '"' -> sb.append("\\\"")
                '\\' -> sb.append("\\\\")
                '\n' -> sb.append("\\n")
                '\r' -> sb.append("\\r")
                '\t' -> sb.append("\\t")
                '\b' -> sb.append("\\b")
                '\u000C' -> sb.append("\\f")
                else -> if (c < ' ') sb.append(String.format(Locale.ROOT, "\\u%04x", c.code)) else sb.append(c)
            }
        }
        sb.append('"')
        return sb.toString()
    }

    /** Représentation JSON d'une valeur Kotlin simple. */
    fun value(v: Any?): String = when (v) {
        null -> "null"
        is Boolean -> v.toString()
        is Int, is Long, is Short, is Byte -> v.toString()
        is Double -> number(v)
        is Float -> number(v.toDouble())
        is String -> quote(v)
        is JsonObj -> v.toString()
        is Map<*, *> -> {
            val o = JsonObj()
            for ((k, x) in v) o.put(k.toString(), x)
            o.toString()
        }
        is Iterable<*> -> v.joinToString(",", "[", "]") { value(it) }
        is IntArray -> v.joinToString(",", "[", "]")
        is LongArray -> v.joinToString(",", "[", "]")
        is Array<*> -> v.joinToString(",", "[", "]") { value(it) }
        else -> quote(v.toString())
    }

    /** Nombre flottant : entier exact sans décimales, sinon au plus 6 décimales significatives. */
    fun number(d: Double): String {
        if (d.isNaN() || d.isInfinite()) return "null"
        if (d == Math.rint(d) && kotlin.math.abs(d) < 1e15) return d.toLong().toString()
        var s = String.format(Locale.ROOT, "%.6f", d)
        s = s.trimEnd('0').trimEnd('.')
        return if (s == "-0") "0" else s
    }
}

/** Objet JSON construit par insertions successives (ordre conservé). */
class JsonObj {
    private val entries = ArrayList<Pair<String, Any?>>()

    fun put(key: String, v: Any?): JsonObj {
        entries += key to v
        return this
    }

    override fun toString(): String {
        val sb = StringBuilder()
        sb.append('{')
        entries.forEachIndexed { i, (k, v) ->
            if (i > 0) sb.append(',')
            sb.append(Json.quote(k)).append(':').append(Json.value(v))
        }
        sb.append('}')
        return sb.toString()
    }
}
