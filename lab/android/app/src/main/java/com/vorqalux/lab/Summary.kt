package com.vorqalux.lab

/** Résumés statistiques déterministes pour stats.json (fonctions pures). */
object Summary {
    /** min, médiane, moyenne, max, nombre, et jusqu'à 8 valeurs distinctes les plus fréquentes. */
    fun ofLongs(v: LongArray): JsonObj? {
        if (v.isEmpty()) return null
        val s = v.sortedArray()
        val counts = v.toList().groupingBy { it }.eachCount().entries
            .sortedWith(compareByDescending<Map.Entry<Long, Int>> { it.value }.thenBy { it.key }).take(8)
        return JsonObj()
            .put("n", v.size)
            .put("min", s.first())
            .put("median", median(s))
            .put("mean", v.average())
            .put("max", s.last())
            .put("distinct", counts.size)
            .put("top", counts.map { listOf(it.key, it.value) })
    }

    fun ofDoubles(v: DoubleArray): JsonObj? {
        if (v.isEmpty()) return null
        val s = v.sortedArray()
        return JsonObj()
            .put("n", v.size)
            .put("min", s.first())
            .put("median", if (s.size % 2 == 1) s[s.size / 2] else (s[s.size / 2 - 1] + s[s.size / 2]) / 2)
            .put("mean", v.average())
            .put("max", s.last())
    }

    fun median(sorted: LongArray): Double =
        if (sorted.size % 2 == 1) sorted[sorted.size / 2].toDouble() else (sorted[sorted.size / 2 - 1] + sorted[sorted.size / 2]) / 2.0

    /**
     * Cadences d'une rafale : `recorded_fps` = images enregistrées / durée ; `sensor_fps` =
     * (images enregistrées + perdues) / durée, la durée étant l'écart entre première et dernière
     * image enregistrée. null si moins de deux images.
     */
    fun rates(frames: Long, dropped: Long, firstTs: Long?, lastTs: Long?): Pair<Double?, Double?> {
        if (frames < 2 || firstTs == null || lastTs == null || lastTs <= firstTs) return null to null
        val span = (lastTs - firstTs) / 1e9
        return (frames - 1) / span to (frames - 1 + dropped) / span
    }
}
