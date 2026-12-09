package com.vorqalux.receiver.camera.multi

import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicLongArray
import kotlin.math.sqrt

/*
 * Puits d'images multicapteur et accumulateurs de statistiques, logique PURE (tests JVM).
 * Aucune allocation par image dans ce fichier : tableaux primitifs préalloués, compteurs atomiques.
 */

/** Description d'une source, remise au puits à chaque (re)configuration. */
data class SourceDescriptor(
    val source: Int,
    val generation: Int,
    /** Identifiant physique Camera2 (null : flux logique, mode natif). */
    val physicalId: String?,
    val width: Int,
    val height: Int,
    val format: StreamFormat,
    val focalMm: Float?,
    /** SENSOR_ORIENTATION (degrés) : rotation à appliquer pour redresser l'image ; rien n'est tourné ici. */
    val sensorOrientation: Int?,
    /** SENSOR_INFO_TIMESTAMP_SOURCE : base des horodatages. */
    val timestampSource: Int?,
    val useCase: Long?,
)

/**
 * Destinataire des plans Y de TOUTES les sources (contrat à brancher sur le cœur natif).
 *
 * [onFrame] est appelé sur le fil des images de la source [source] (un fil par source) :
 * - [yPlane] est le tampon DIRECT du plan Y de l'Image, valide seulement pendant l'appel (l'image
 *   est fermée juste après le retour) ; position 0, limite = taille du plan ;
 * - l'octet du pixel (x, y) est à `y * rowStride + x * pixelStride` ; la zone utile est
 *   [cropLeft, cropTop, cropRight, cropBottom[ (Image.getCropRect, en général l'image entière) ;
 * - [timestampNs] : horodatage de l'IMAGE (Image.getTimestamp, base
 *   [SourceDescriptor.timestampSource]) ; sur le S24+ c'est celui du résultat LOGIQUE, le même
 *   pour tous les capteurs (mesuré le 2026-12-09) : base de la numérotation des captures ;
 * - [sensorTimestampNs] : SENSOR_TIMESTAMP PHYSIQUE de ce capteur (début d'exposition de sa
 *   première ligne) : EXACT si le résultat physique de cette capture est déjà là, sinon ESTIMÉ =
 *   [timestampNs] + (physique − logique) du résultat précédent du même capteur et de la même
 *   génération (écart stable à quelques dizaines de µs près dans une session, mesuré) ; −1 si
 *   inconnu (aucun résultat encore) ; égal à [timestampNs] pour le capteur actif ou en mode natif ;
 * - [exposureNs], [iso], [skewNs] : valeurs EFFECTIVES du
 *   résultat physique de la même capture, ou −1 si ce résultat n'est pas disponible au moment de
 *   l'image (absent, ou TARDIF : arrivé après l'image, compté à part ; l'image n'est jamais
 *   retenue pour l'attendre) ;
 * - [captureNumber] : numéro d'image Camera2 (CaptureResult.getFrameNumber) du résultat associé
 *   s'il est disponible sans attente, sinon −1 ; [generation] : génération de la session de
 *   capture qui a produit l'image (celle annoncée par [onSourcesConfigured]) ;
 * - ne doit JAMAIS attendre : copier ou refuser. Rend [ACCEPTED] (0) si l'image est prise, tout
 *   autre code sinon (l'image est alors comptée comme abandonnée par le puits).
 *
 * Le puits appartient à l'appelant : il survit aux redémarrages de la caméra ; chaque nouvelle
 * génération est annoncée par [onSourcesConfigured].
 */
fun interface SensorFrameSink {
    fun onFrame(
        source: Int,
        yPlane: ByteBuffer,
        width: Int,
        height: Int,
        rowStride: Int,
        pixelStride: Int,
        timestampNs: Long,
        sensorTimestampNs: Long,
        exposureNs: Long,
        iso: Int,
        skewNs: Long,
        captureNumber: Long,
        generation: Int,
    ): Int

    /** Nouvelle génération de capture (fil de contrôle). */
    fun onSourcesConfigured(generation: Int, sources: List<SourceDescriptor>) {}

    /** Zone utile d'une source (relue périodiquement sur l'image ; fil des images). */
    fun onCrop(source: Int, cropLeft: Int, cropTop: Int, cropRight: Int, cropBottom: Int) {}

    companion object {
        const val ACCEPTED = 0
        const val REFUSED_BUSY = 1
    }
}

/**
 * Anneau borné des métadonnées physiques récentes d'UNE source. Clé d'association : l'horodatage
 * de l'IMAGE, qui (mesuré sur le S24+ le 2026-12-09) est celui du résultat LOGIQUE de la requête,
 * identique pour les trois capteurs, alors que chaque résultat physique porte son propre
 * SENSOR_TIMESTAMP (décalé de plusieurs ms). Chaque entrée garde donc les deux : [put] reçoit la
 * clé (horodatage logique) et l'horodatage physique ; [resolve] accepte l'un ou l'autre (un autre
 * appareil peut horodater l'image avec l'horodatage physique). Écrit par le fil caméra, lu par le
 * fil des images SANS attente : si le résultat de cette image n'est pas encore là, les valeurs du
 * résultat précédent du même capteur sont rendues et signalées ([PREVIOUS]). Tableaux primitifs.
 */
class MetaRing(private val capacity: Int = 16) {
    private val key = LongArray(capacity) { Long.MIN_VALUE }
    private val phys = LongArray(capacity) { Long.MIN_VALUE }
    private val exposure = LongArray(capacity)
    private val iso = IntArray(capacity)
    private val skew = LongArray(capacity)
    private val frame = LongArray(capacity)
    private var head = 0

    @Synchronized
    fun put(keyTs: Long, physicalTs: Long, exposureNs: Long, isoValue: Int, skewNs: Long, frameNumber: Long = -1L) {
        key[head] = keyTs
        phys[head] = physicalTs
        frame[head] = frameNumber
        exposure[head] = exposureNs
        iso[head] = isoValue
        skew[head] = skewNs
        head = (head + 1) % capacity
    }

    /** Compatibilité : clé = horodatage physique. */
    fun put(timestampNs: Long, exposureNs: Long, isoValue: Int, skewNs: Long) = put(timestampNs, timestampNs, exposureNs, isoValue, skewNs, -1L)

    /**
     * Métadonnées de l'image d'horodatage [imageTs] dans [out] (6 cases : pose, ISO, skew, numéro
     * d'image, horodatage physique, clé = horodatage logique) : [EXACT] si le résultat de cette capture est là ; sinon
     * [PREVIOUS] avec le résultat le plus récent ANTÉRIEUR à l'image ; [NONE] sinon.
     */
    @Synchronized
    fun resolve(imageTs: Long, out: LongArray): Int {
        var prev = -1
        for (k in 1..capacity) {
            val i = (head - k + capacity) % capacity
            if (key[i] == Long.MIN_VALUE) break
            if (key[i] == imageTs || phys[i] == imageTs) {
                copy(i, out)
                return EXACT
            }
            if (prev < 0 && key[i] < imageTs) prev = i
        }
        if (prev >= 0) {
            copy(prev, out)
            return PREVIOUS
        }
        return NONE
    }

    /** Ancienne forme : vrai seulement pour une correspondance exacte. */
    fun find(timestampNs: Long, out: LongArray): Boolean = resolve(timestampNs, out) == EXACT

    private fun copy(i: Int, out: LongArray) {
        out[0] = exposure[i]
        out[1] = iso[i].toLong()
        out[2] = skew[i]
        if (out.size > 3) out[3] = frame[i]
        if (out.size > 4) out[4] = phys[i]
        if (out.size > 5) out[5] = key[i]
    }

    @Synchronized
    fun clear() {
        key.fill(Long.MIN_VALUE)
        phys.fill(Long.MIN_VALUE)
        head = 0
    }

    companion object {
        const val NONE = 0
        const val PREVIOUS = 1
        const val EXACT = 2

        /**
         * SENSOR_TIMESTAMP physique de l'image [imageTs] d'après [resolve] ([out] de 6 cases) : exact
         * ([EXACT]), estimé avec l'écart physique − clé du résultat précédent ([PREVIOUS]), −1 sinon.
         */
        fun physicalTimestamp(kind: Int, imageTs: Long, out: LongArray): Long = when (kind) {
            EXACT -> out[4]
            PREVIOUS -> imageTs + (out[4] - out[5])
            else -> -1L
        }
    }
}

/** Compteurs par source (indices 0..[n]-1), cumulés sur toute l'acquisition (redémarrages compris). */
class SourceCounters(val n: Int = CaptureWatchdog.MAX_SOURCES) {
    val received = AtomicLongArray(n)
    val delivered = AtomicLongArray(n)
    val refused = AtomicLongArray(n)
    val injected = AtomicLongArray(n)
    val metaExact = AtomicLongArray(n)
    /** Métadonnées non disponibles AU MOMENT de l'image (absentes OU arrivées après l'image). */
    val metaMissing = AtomicLongArray(n)
    /** Résultats physiques arrivés APRÈS leur image (horodatage déjà vu côté images) : « tardifs ». */
    val metaLate = AtomicLongArray(n)
    /** Résultats physiques dont SENSOR_TIMESTAMP est identique à celui du résultat logique de la requête. */
    val tsEqualLogical = AtomicLongArray(n)
    /** Images remises avec les métadonnées du résultat PRÉCÉDENT du même capteur (le leur n'était pas encore là). */
    val metaPrevious = AtomicLongArray(n)
    /**
     * Écart SENSOR_TIMESTAMP physique − horodatage de l'image, mesuré quand le résultat physique
     * arrive pour une image déjà reçue (cumuls en ns et nombre ; dernière valeur).
     */
    val imageGapSumNs = AtomicLongArray(n)
    val imageGapN = AtomicLongArray(n)
    val imageGapLastNs = AtomicLongArray(n)
    val buffersLost = AtomicLongArray(n)
    val physResultMissing = AtomicLongArray(n)
    /** Images remises avec l'horodatage physique EXACT (résultat de la capture déjà là). */
    val physTsExact = AtomicLongArray(n)
    /** Images remises avec l'horodatage physique ESTIMÉ (écart du résultat précédent du même capteur). */
    val physTsEstimated = AtomicLongArray(n)
    val readerErrors = AtomicLongArray(n)
    val privateFrames = AtomicLongArray(n)

    /** Dernières métadonnées physiques vues (fil caméra) : −1 = inconnu. */
    val lastExposureNs = AtomicLongArray(n).also { a -> for (i in 0 until n) a.set(i, -1) }
    val lastIso = AtomicLongArray(n).also { a -> for (i in 0 until n) a.set(i, -1) }
    val lastSkewNs = AtomicLongArray(n).also { a -> for (i in 0 until n) a.set(i, -1) }
    val lastAfState = AtomicLongArray(n).also { a -> for (i in 0 until n) a.set(i, -1) }
    val lastFrameDurationNs = AtomicLongArray(n).also { a -> for (i in 0 until n) a.set(i, -1) }
}

/**
 * Synchronisation entre capteurs mesurée sur les résultats d'une MÊME requête (un
 * TotalCaptureResult logique porte le résultat de chaque capteur physique) : décalage des débuts
 * d'exposition `ts[s] − ts[réf]`, différence de pose, période et trous par source. Fenêtre courante
 * (remise à zéro par [snapshot]) et cumul depuis [resetAll] (stabilité du décalage). Écrit par le
 * fil caméra, lu par le fil des statistiques ; tableaux préalloués.
 */
class SyncAccumulator(private val n: Int = CaptureWatchdog.MAX_SOURCES) {
    private val wN = LongArray(n)
    private val wSum = DoubleArray(n)
    private val wSq = DoubleArray(n)
    private val wMin = LongArray(n)
    private val wMax = LongArray(n)
    private val wExpDiff = DoubleArray(n)
    private val wExpN = LongArray(n)
    private val cN = LongArray(n)
    private val cMean = DoubleArray(n)
    private val cM2 = DoubleArray(n)
    private val prevWindowMean = DoubleArray(n) { Double.NaN }
    private val lastTs = LongArray(n) { Long.MIN_VALUE }
    private val pN = LongArray(n)
    private val pSum = DoubleArray(n)
    private val pMax = LongArray(n)
    private var results = 0L
    private var partial = 0L

    init {
        resetWindow()
    }

    /**
     * Un résultat logique : [ts] et [exp] indexés par source, [present] masque des sources dont le
     * résultat physique est présent, [expected] masque des sources attendues, [ref] source de
     * référence.
     */
    @Synchronized
    fun add(ts: LongArray, exp: LongArray, present: Int, expected: Int, ref: Int) {
        results++
        if (present and expected != expected) partial++
        for (s in 0 until n) {
            if (present and (1 shl s) == 0) continue
            val prev = lastTs[s]
            if (prev != Long.MIN_VALUE && ts[s] > prev) {
                val d = ts[s] - prev
                pN[s]++
                pSum[s] += d.toDouble()
                if (d > pMax[s]) pMax[s] = d
            }
            lastTs[s] = ts[s]
        }
        if (present and (1 shl ref) == 0) return
        for (s in 0 until n) {
            if (s == ref || present and (1 shl s) == 0) continue
            val d = ts[s] - ts[ref]
            wN[s]++
            wSum[s] += d.toDouble()
            wSq[s] += d.toDouble() * d
            if (d < wMin[s]) wMin[s] = d
            if (d > wMax[s]) wMax[s] = d
            if (exp[s] >= 0 && exp[ref] >= 0) {
                wExpDiff[s] += (exp[s] - exp[ref]).toDouble()
                wExpN[s]++
            }
            cN[s]++
            val delta = d - cMean[s]
            cMean[s] += delta / cN[s]
            cM2[s] += delta * (d - cMean[s])
        }
    }

    /** Statistiques de la fenêtre écoulée (puis remise à zéro de la fenêtre). */
    @Synchronized
    fun snapshot(ref: Int, sources: List<Int>): SyncWindow {
        val pairs = sources.filter { it != ref }.map { s ->
            val n0 = wN[s]
            val mean = if (n0 > 0) wSum[s] / n0 else Double.NaN
            val sd = if (n0 > 1) sqrt(((wSq[s] - wSum[s] * wSum[s] / n0) / (n0 - 1)).coerceAtLeast(0.0)) else Double.NaN
            val drift = if (n0 > 0 && !prevWindowMean[s].isNaN()) mean - prevWindowMean[s] else Double.NaN
            if (n0 > 0) prevWindowMean[s] = mean
            SyncPair(
                ref = ref,
                source = s,
                n = n0,
                meanNs = mean,
                sdNs = sd,
                minNs = if (n0 > 0) wMin[s] else null,
                maxNs = if (n0 > 0) wMax[s] else null,
                driftNs = drift,
                cumulativeN = cN[s],
                cumulativeMeanNs = if (cN[s] > 0) cMean[s] else Double.NaN,
                cumulativeSdNs = if (cN[s] > 1) sqrt(cM2[s] / (cN[s] - 1)) else Double.NaN,
                exposureDiffNs = if (wExpN[s] > 0) wExpDiff[s] / wExpN[s] else Double.NaN,
            )
        }
        val periods = sources.map { s ->
            SourcePeriod(s, pN[s], if (pN[s] > 0) pSum[s] / pN[s] else Double.NaN, if (pN[s] > 0) pMax[s] else null)
        }
        val out = SyncWindow(results, partial, pairs, periods)
        resetWindow()
        return out
    }

    @Synchronized
    private fun resetWindow() {
        wN.fill(0)
        wSum.fill(0.0)
        wSq.fill(0.0)
        wMin.fill(Long.MAX_VALUE)
        wMax.fill(Long.MIN_VALUE)
        wExpDiff.fill(0.0)
        wExpN.fill(0)
        pN.fill(0)
        pSum.fill(0.0)
        pMax.fill(0)
        results = 0
        partial = 0
    }

    /** Nouvelle génération : cumul, horodatages précédents et fenêtre remis à zéro. */
    @Synchronized
    fun resetAll() {
        resetWindow()
        cN.fill(0)
        cMean.fill(0.0)
        cM2.fill(0.0)
        prevWindowMean.fill(Double.NaN)
        lastTs.fill(Long.MIN_VALUE)
    }
}

/**
 * Horodatages capteur des dernières images d'UNE source (Image.getTimestamp), écrits par le fil
 * des images : seconde mesure de la synchronisation, indépendante des métadonnées physiques (qui
 * peuvent manquer). Tableau préalloué.
 */
class TimestampRing(private val capacity: Int = 64) {
    private val ts = LongArray(capacity)
    private var head = 0
    private var count = 0

    @Synchronized
    fun add(timestampNs: Long) {
        ts[head] = timestampNs
        head = (head + 1) % capacity
        if (count < capacity) count++
    }

    /** Copie les horodatages présents, du plus ancien au plus récent, dans [out] ; rend leur nombre. */
    @Synchronized
    fun copyTo(out: LongArray): Int {
        val n = minOf(count, out.size)
        for (k in 0 until n) out[k] = ts[(head - n + k + capacity) % capacity]
        return n
    }

    /** Horodatage présent parmi les images récentes (résultat physique arrivé après son image). */
    @Synchronized
    fun contains(timestampNs: Long): Boolean {
        for (k in 1..count) if (ts[(head - k + capacity) % capacity] == timestampNs) return true
        return false
    }

    @Synchronized
    fun clear() {
        head = 0
        count = 0
    }
}

/** Statistiques simples d'une série de décalages (ns). */
data class OffsetStats(val n: Int, val meanNs: Double, val sdNs: Double, val minNs: Long?, val maxNs: Long?)

object ImageSync {
    /**
     * Décalages `autre − réf` en appariant chaque horodatage de [ref] (trié) au plus proche de
     * [other] (trié), retenus seulement si |écart| ≤ [maxAbsNs]. Avec une demi-période pour
     * [maxAbsNs], deux flux de même cadence s'apparient toujours : le décalage est alors connu
     * MODULO la période (ambiguïté de ± une demi-période), contrairement au décalage tiré des
     * résultats physiques d'une même requête ([SyncAccumulator]), qui ne l'est pas. Sa stabilité
     * dans le temps reste mesurée sans aucune métadonnée.
     */
    fun offsets(ref: LongArray, nRef: Int, other: LongArray, nOther: Int, maxAbsNs: Long): OffsetStats {
        var j = 0
        var n = 0
        var sum = 0.0
        var sq = 0.0
        var lo = Long.MAX_VALUE
        var hi = Long.MIN_VALUE
        for (i in 0 until nRef) {
            val t = ref[i]
            while (j + 1 < nOther && kotlin.math.abs(other[j + 1] - t) <= kotlin.math.abs(other[j] - t)) j++
            if (nOther == 0) break
            val d = other[j] - t
            if (kotlin.math.abs(d) > maxAbsNs) continue
            n++
            sum += d.toDouble()
            sq += d.toDouble() * d
            if (d < lo) lo = d
            if (d > hi) hi = d
        }
        if (n == 0) return OffsetStats(0, Double.NaN, Double.NaN, null, null)
        val mean = sum / n
        val sd = if (n > 1) sqrt(((sq - sum * sum / n) / (n - 1)).coerceAtLeast(0.0)) else Double.NaN
        return OffsetStats(n, mean, sd, lo, hi)
    }
}

data class SyncPair(
    val ref: Int,
    val source: Int,
    val n: Long,
    val meanNs: Double,
    val sdNs: Double,
    val minNs: Long?,
    val maxNs: Long?,
    /** Variation de la moyenne depuis la fenêtre précédente. */
    val driftNs: Double,
    val cumulativeN: Long,
    val cumulativeMeanNs: Double,
    val cumulativeSdNs: Double,
    /** Pose de la source moins pose de la référence (moyenne de la fenêtre). */
    val exposureDiffNs: Double,
)

data class SourcePeriod(val source: Int, val n: Long, val meanNs: Double, val maxNs: Long?)

data class SyncWindow(val results: Long, val partialResults: Long, val pairs: List<SyncPair>, val periods: List<SourcePeriod>)

/**
 * Puits par défaut de ce lot : STATISTIQUES SEULES. Lit une grille de 16 × 16 pixels du plan Y
 * (pas de ligne, pas de pixel et zone utile respectés) pour prouver la lecture directe et donner
 * une luminance moyenne par source ; n'accumule ni ne copie aucune image. [refuse] (injection de
 * panne « puits lent ») fait refuser les images sans les lire.
 */
class StatsFrameSink(private val n: Int = CaptureWatchdog.MAX_SOURCES) : SensorFrameSink {
    val accepted = AtomicLongArray(n)
    private val lumaSum = AtomicLongArray(n)
    private val lumaN = AtomicLongArray(n)
    private val crop = Array(n) { intArrayOf(0, 0, -1, -1) }
    @Volatile var generation = 0
        private set
    @Volatile var configurations = 0
        private set

    /** Injection « puits lent » : toutes les images refusées tant que vrai. */
    @Volatile var refuse: Boolean = false

    override fun onSourcesConfigured(generation: Int, sources: List<SourceDescriptor>) {
        this.generation = generation
        configurations++
        for (d in sources) {
            if (d.source in 0 until n) synchronized(crop[d.source]) { crop[d.source][0] = 0; crop[d.source][1] = 0; crop[d.source][2] = -1; crop[d.source][3] = -1 }
        }
    }

    override fun onCrop(source: Int, cropLeft: Int, cropTop: Int, cropRight: Int, cropBottom: Int) {
        if (source !in 0 until n) return
        synchronized(crop[source]) {
            crop[source][0] = cropLeft
            crop[source][1] = cropTop
            crop[source][2] = cropRight
            crop[source][3] = cropBottom
        }
    }

    override fun onFrame(
        source: Int,
        yPlane: ByteBuffer,
        width: Int,
        height: Int,
        rowStride: Int,
        pixelStride: Int,
        timestampNs: Long,
        sensorTimestampNs: Long,
        exposureNs: Long,
        iso: Int,
        skewNs: Long,
        captureNumber: Long,
        generation: Int,
    ): Int {
        if (refuse) return SensorFrameSink.REFUSED_BUSY
        if (source !in 0 until n) return SensorFrameSink.REFUSED_BUSY
        var l = 0
        var t = 0
        var r = width
        var b = height
        synchronized(crop[source]) {
            val c = crop[source]
            if (c[2] > c[0] && c[3] > c[1]) {
                l = c[0].coerceIn(0, width - 1)
                t = c[1].coerceIn(0, height - 1)
                r = c[2].coerceIn(l + 1, width)
                b = c[3].coerceIn(t + 1, height)
            }
        }
        val mean = sampleMean(yPlane, l, t, r, b, rowStride, pixelStride)
        if (mean >= 0) {
            lumaSum.addAndGet(source, mean.toLong())
            lumaN.incrementAndGet(source)
        }
        accepted.incrementAndGet(source)
        return SensorFrameSink.ACCEPTED
    }

    /** Luminance moyenne (0..255) des images acceptées depuis le dernier appel ; null si aucune. */
    fun takeMeanLuma(source: Int): Double? {
        val k = lumaN.getAndSet(source, 0)
        val s = lumaSum.getAndSet(source, 0)
        return if (k > 0) s.toDouble() / k else null
    }

    companion object {
        const val GRID = 16

        /** Moyenne d'une grille GRID × GRID dans [l, r[ × [t, b[ ; −1 si le tampon est trop court. */
        fun sampleMean(y: ByteBuffer, l: Int, t: Int, r: Int, b: Int, rowStride: Int, pixelStride: Int): Int {
            if (r <= l || b <= t || pixelStride <= 0 || rowStride <= 0) return -1
            var sum = 0L
            var cnt = 0
            val lim = y.limit()
            for (j in 0 until GRID) {
                val yy = t + ((2 * j + 1) * (b - t)) / (2 * GRID)
                for (i in 0 until GRID) {
                    val xx = l + ((2 * i + 1) * (r - l)) / (2 * GRID)
                    val off = yy.toLong() * rowStride + xx.toLong() * pixelStride
                    if (off >= lim) return -1
                    sum += y.get(off.toInt()).toInt() and 0xff
                    cnt++
                }
            }
            return (sum / cnt).toInt()
        }
    }
}
