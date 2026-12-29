package com.vorqalux.sdk.internal

/**
 * Écriture d'un objet JSON de nombres et de booléens pour la bibliothèque native : une valeur `null`
 * est omise. Écrite ici pour n'imposer aucune dépendance aux applications ; pendant de [JsonStrings].
 */
internal class JsonObjectText {
    private val out = StringBuilder("{")

    private fun raw(key: String, value: Any?) = apply {
        if (value != null) {
            if (out.length > 1) out.append(',')
            out.append('"').append(key).append("\":").append(value)
        }
    }

    fun put(key: String, value: Long?) = raw(key, value)

    fun put(key: String, value: Int?) = raw(key, value)

    fun put(key: String, value: Boolean?) = raw(key, value)

    /** Une valeur non finie est omise : JSON n'a ni infini ni NaN. */
    fun put(key: String, value: Double?) = raw(key, value?.takeIf { it.isFinite() })

    override fun toString(): String = "$out}"
}
