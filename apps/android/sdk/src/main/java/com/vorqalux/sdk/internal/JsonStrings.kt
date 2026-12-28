package com.vorqalux.sdk.internal

/**
 * Lecture stricte d'une réponse JSON courte de la bibliothèque native : seuls les champs de premier
 * niveau dont la valeur est une chaîne sont rendus ; les autres valeurs (nombres, objets, tableaux)
 * sont relues puis laissées de côté. Écrite ici pour n'imposer aucune dépendance aux applications.
 */
internal class JsonStrings private constructor(private val s: String) {
    private var i = 0

    private class Malformed : Exception()

    private fun peek(): Char = if (i < s.length) s[i] else throw Malformed()

    private fun expect(c: Char) {
        if (peek() != c) throw Malformed()
        i++
    }

    private fun blanks() {
        while (i < s.length && s[i] in " \t\r\n") i++
    }

    private fun string(): String {
        expect('"')
        val out = StringBuilder()
        while (true) {
            val c = peek()
            i++
            when {
                c == '"' -> return out.toString()
                c < ' ' -> throw Malformed()
                c != '\\' -> out.append(c)
                else -> {
                    val e = peek()
                    i++
                    out.append(
                        when (e) {
                            '"', '\\', '/' -> e
                            'b' -> '\b'
                            'f' -> '\u000C'
                            'n' -> '\n'
                            'r' -> '\r'
                            't' -> '\t'
                            'u' -> unit()
                            else -> throw Malformed()
                        },
                    )
                }
            }
        }
    }

    /** Quatre chiffres hexadécimaux : une unité UTF-16 (les paires de substitution se suivent). */
    private fun unit(): Char {
        var v = 0
        repeat(4) {
            val d = Character.digit(peek(), 16)
            if (d < 0 || s[i] > 'f') throw Malformed()
            v = v * 16 + d
            i++
        }
        return v.toChar()
    }

    /** Objet dont le curseur est sur l'accolade ; chaque valeur est passée à [keep] si c'est une chaîne. */
    private fun obj(depth: Int, keep: (String, String) -> Unit) {
        expect('{')
        blanks()
        if (peek() == '}') {
            i++
            return
        }
        while (true) {
            blanks()
            val key = string()
            blanks()
            expect(':')
            blanks()
            if (peek() == '"') keep(key, string()) else skip(depth)
            blanks()
            if (peek() == ',') i++ else return expect('}')
        }
    }

    private fun array(depth: Int) {
        expect('[')
        blanks()
        if (peek() == ']') {
            i++
            return
        }
        while (true) {
            blanks()
            if (peek() == '"') string() else skip(depth)
            blanks()
            if (peek() == ',') i++ else return expect(']')
        }
    }

    /** Valeur qui n'est pas une chaîne. */
    private fun skip(depth: Int) {
        if (depth >= MAX_DEPTH) throw Malformed()
        when (peek()) {
            '{' -> obj(depth + 1) { _, _ -> }
            '[' -> array(depth + 1)
            else -> {
                val start = i
                while (i < s.length && (s[i].isLetterOrDigit() || s[i] in "+-.")) i++
                if (!SCALAR.matches(s.substring(start, i))) throw Malformed()
            }
        }
    }

    companion object {
        private const val MAX_DEPTH = 16
        private val SCALAR = Regex("true|false|null|-?(0|[1-9][0-9]*)(\\.[0-9]+)?([eE][+-]?[0-9]+)?")

        /** Champs de premier niveau de l'objet [json] qui sont des chaînes ; `null` s'il est illisible. */
        fun of(json: String): Map<String, String>? {
            val reader = JsonStrings(json)
            val out = HashMap<String, String>()
            return try {
                reader.blanks()
                reader.obj(0) { k, v -> out[k] = v }
                reader.blanks()
                if (reader.i == json.length) out else null
            } catch (_: Malformed) {
                null
            }
        }
    }
}
