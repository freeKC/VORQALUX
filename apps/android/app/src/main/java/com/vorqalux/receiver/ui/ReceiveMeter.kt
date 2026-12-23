package com.vorqalux.receiver.ui

import com.vorqalux.receiver.core.FastSnapshot
import com.vorqalux.receiver.core.VqFormat
import kotlin.math.ceil

/**
 * Progression EN TEMPS RÉEL de la réception rapide (fonctions pures et compteur à états, testés
 * en JVM : ReceiveMeterTest).
 *
 * Constat du 2026-12-13 (trace de l'application, fichier de 25,5 Mo en 98 chunks) : l'émission
 * répartit les symboles sur tous les chunks de la fenêtre du carrousel ; un chunk n'est vérifié
 * qu'une fois tous ses symboles reçus, donc les octets VÉRIFIÉS restent à 0 pendant des minutes
 * puis sautent à 100 %. La progression montrée combine les deux : max(octets vérifiés ÷ taille,
 * min(0,99, symboles utiles collectés ÷ symboles nécessaires)), plafonnée à 99 % (100 % seulement
 * à « Fichier reçu ») et jamais en recul.
 *
 * Cœur 2.5 et suivants : `progress.symbols_useful` ÷ `progress.symbols_needed` de l'instantané,
 * EXACTS (Σ min(symboles complets du chunk, K), K par chunk vérifié, reprise comprise ; C·K) :
 * fraction = max(vérifié ÷ taille, min(0,99, utiles ÷ nécessaires)). Cœur plus ancien (champs
 * absents) : ESTIMATION ci-dessous.
 *
 * Symboles utiles collectés : `ingest.symbols_stored + ingest.symbols_buffered` de l'instantané
 * (symboles NOUVEAUX, rangés dans la session ou gardés avant le manifeste ; ni doublons, ni
 * symboles de chunks déjà vérifiés). Symboles nécessaires : C·K exactement d'après le format
 * ([VqFormat]). Session REPRISE (les compteurs du handle repartent de 0) : la part déjà vérifiée
 * au rattachement (`throughput.resumed_verified_bytes`, r) est acquise, et il reste
 * (C − ⌈r·taille ÷ 262 144⌉)·K symboles ; fraction = r + (1 − r)·collectés ÷ reste. LIMITES
 * (ESTIMATION) : les symboles d'un chunk repris NON vérifié, déjà sur disque, ne sont pas
 * comptés ; un chunk peut recevoir un peu plus que K symboles avant d'être décodé.
 *
 * Signal : présent tant que des symboles sont REMIS (`ingest.symbols`, nouveaux ou non) : quand
 * l'émetteur repasse une fenêtre du carrousel déjà vérifiée, rien de nouveau n'arrive mais le
 * signal est bon.
 */
data class MeterSample(
    val manifestId: String?,
    val fileSize: Long?,
    val chunkCount: Long?,
    val verifiedBytes: Long?,
    /** Symboles utiles collectés (cumul du handle). */
    val newSymbols: Long,
    val blocksShown: Long,
    val blocksDecoded: Long,
    /** Tous les symboles remis (nouveaux, doublons, chunks déjà vérifiés ; cumul du handle). */
    val allSymbols: Long = newSymbols,
    /** Octets déjà vérifiés au rattachement d'une session reprise (0 sinon). */
    val resumedBytes: Long = 0,
    /** `progress.symbols_needed` du cœur (ABI 2.5), null s'il manque. */
    val exactNeeded: Long? = null,
    /** `progress.symbols_useful` du cœur (ABI 2.5), null s'il manque. */
    val exactUseful: Long? = null,
) {
    /** Symboles exacts (utiles, nécessaires) si le cœur les publie, sinon null. */
    val exact: Pair<Long, Long>?
        get() = if (exactNeeded != null && exactNeeded > 0 && exactUseful != null) exactUseful to exactNeeded else null

    companion object {
        fun of(s: FastSnapshot): MeterSample {
            val m = s.manifest ?: s.pendingManifest
            return MeterSample(
                manifestId = m?.manifestId,
                fileSize = m?.fileSize ?: s.progress?.fileSize,
                chunkCount = m?.chunkCount ?: s.progress?.chunkCount,
                verifiedBytes = s.progress?.verifiedBytes,
                newSymbols = s.ingest.symbolsStored + s.ingest.symbolsBuffered,
                blocksShown = s.blocks.shown,
                blocksDecoded = s.blocks.decoded,
                allSymbols = s.ingest.symbols,
                resumedBytes = s.throughput.resumedVerifiedBytes ?: 0,
                exactNeeded = s.progress?.symbolsNeeded,
                exactUseful = s.progress?.symbolsUseful,
            )
        }
    }
}

/** Signal en langage courant pendant la réception. */
enum class RxSignal {
    OK,

    /** Aucun symbole remis (nouveau ou non) depuis plus de [ReceiveMeter.LOST_MS]. */
    LOST,

    /** Moins de la moitié des blocs montrés décodés sur la fenêtre récente. */
    FAR,
}

data class MeterView(
    /** Fraction montrée, 0..0,99. */
    val fraction: Double,
    /** Pourcentage entier montré, 0..99. */
    val percent: Int,
    /** Secondes restantes estimées ; null tant que le rythme n'est pas stable. */
    val remainingS: Long?,
    val signal: RxSignal,
    val collected: Long,
    val needed: Long?,
)

object ReceiveProgress {
    const val CAP = 0.99

    /** Symboles nécessaires pour [chunkCount] chunks (ou d'après [fileSize]) ; null si inconnu. */
    fun needed(chunkCount: Long?, fileSize: Long?): Long? = when {
        chunkCount != null && chunkCount > 0 -> VqFormat.neededSymbols(chunkCount)
        fileSize != null && fileSize >= 0 -> VqFormat.neededSymbolsForSize(fileSize)
        else -> null
    }

    /**
     * max(vérifié ÷ taille, r + (1 − r)·min(0,99, collectés ÷ nécessaires)), plafonné à 0,99 ;
     * r : part vérifiée au rattachement d'une session reprise, [needed] : symboles qui restaient
     * alors ([remainingNeeded]).
     */
    fun fraction(verifiedBytes: Long?, fileSize: Long?, collected: Long, needed: Long?, resumedBytes: Long = 0): Double {
        val v = if (verifiedBytes != null && fileSize != null && fileSize > 0) verifiedBytes.toDouble() / fileSize else 0.0
        val r = if (fileSize != null && fileSize > 0) (resumedBytes.toDouble() / fileSize).coerceIn(0.0, 1.0) else 0.0
        val s = if (needed != null && needed > 0) minOf(CAP, collected.coerceAtLeast(0).toDouble() / needed) else 0.0
        return maxOf(v, r + (1 - r) * s).coerceIn(0.0, CAP)
    }

    /** Symboles qui restaient à collecter au rattachement : (C − chunks repris)·K. */
    fun remainingNeeded(chunkCount: Long?, fileSize: Long?, resumedBytes: Long): Long? {
        val total = needed(chunkCount, fileSize) ?: return null
        if (resumedBytes <= 0) return total
        val c = chunkCount?.takeIf { it > 0 } ?: VqFormat.chunkCount(fileSize ?: 0)
        val k = VqFormat.symbolsPerChunk(c)
        val resumedChunks = ((resumedBytes + VqFormat.CHUNK_SIZE - 1) / VqFormat.CHUNK_SIZE).coerceAtMost(c)
        return (c - resumedChunks) * k
    }

    /** Pourcentage entier (troncature : jamais d'arrondi vers le haut). */
    fun percent(fraction: Double): Int = (fraction * 100.0).toInt().coerceIn(0, 99)
}

/**
 * Compteur à états, nourri à chaque instantané (4 Hz) : progression monotone par fichier, rythme
 * des symboles nouveaux sur une fenêtre glissante, signal. [reset] à chaque nouvelle session.
 */
class ReceiveMeter {
    private var manifestId: String? = null
    private var best = 0.0
    private val symbolSamples = ArrayDeque<Pair<Long, Long>>()
    private val blockSamples = ArrayDeque<Triple<Long, Long, Long>>()
    private var lastAll = -1L
    private var lastAllAtMs = 0L

    @Synchronized
    fun reset() {
        manifestId = null
        best = 0.0
        symbolSamples.clear()
        blockSamples.clear()
        lastAll = -1L
        lastAllAtMs = 0L
    }

    @Synchronized
    fun update(nowMs: Long, s: MeterSample): MeterView {
        if (s.manifestId != manifestId) {
            // Autre fichier (ou premier) : progression repartie de zéro, rythme oublié.
            manifestId = s.manifestId
            best = 0.0
            symbolSamples.clear()
            blockSamples.clear()
            lastAll = s.allSymbols
            lastAllAtMs = nowMs
        }
        if (s.allSymbols != lastAll) {
            lastAll = s.allSymbols
            lastAllAtMs = nowMs
        }
        // Symboles exacts du cœur (reprise comprise) s'il les publie, sinon estimation.
        val exact = s.exact
        val needed = exact?.second ?: ReceiveProgress.remainingNeeded(s.chunkCount, s.fileSize, s.resumedBytes)
        val collected = exact?.first ?: s.newSymbols
        val f = if (exact != null) {
            ReceiveProgress.fraction(s.verifiedBytes, s.fileSize, collected, needed)
        } else {
            ReceiveProgress.fraction(s.verifiedBytes, s.fileSize, collected, needed, s.resumedBytes)
        }
        if (s.manifestId != null && f > best) best = f

        symbolSamples.addLast(nowMs to collected)
        while (symbolSamples.size > 2 && nowMs - symbolSamples.first().first > RATE_WINDOW_MS) symbolSamples.removeFirst()
        blockSamples.addLast(Triple(nowMs, s.blocksShown, s.blocksDecoded))
        while (blockSamples.size > 2 && nowMs - blockSamples.first().first > BLOCK_WINDOW_MS) blockSamples.removeFirst()

        val complete = needed != null && collected >= needed
        val remaining = if (s.manifestId == null || needed == null || complete) null else remainingSeconds(needed - collected)
        // Symboles réunis ne veut pas dire fichier reçu : si le bourrage connu n'a pas suffi, le cœur
        // continue de recevoir à 99 % (ADR 0022). Seuls les octets prouvés arrêtent la surveillance du
        // signal ; sans les comptes exacts, l'estimation garde sa règle.
        val received = if (exact == null) complete else s.verifiedBytes != null && s.fileSize != null && s.verifiedBytes >= s.fileSize
        val signal = when {
            s.manifestId == null || received -> RxSignal.OK
            nowMs - lastAllAtMs > LOST_MS -> RxSignal.LOST
            far() -> RxSignal.FAR
            else -> RxSignal.OK
        }
        return MeterView(best, ReceiveProgress.percent(best), remaining, signal, collected, needed)
    }

    /** Secondes restantes au rythme récent, si ce rythme est stable ; sinon null. */
    private fun remainingSeconds(remainingSymbols: Long): Long? {
        val rate = stableRate() ?: return null
        return ceil(remainingSymbols / rate).toLong()
    }

    /**
     * Rythme (symboles nouveaux par seconde) sur la fenêtre, s'il est STABLE : fenêtre d'au
     * moins [MIN_SPAN_MS], rythmes des deux moitiés tous deux positifs et dans un rapport d'au
     * plus [STABLE_RATIO].
     */
    private fun stableRate(): Double? {
        if (symbolSamples.size < 3) return null
        val first = symbolSamples.first()
        val last = symbolSamples.last()
        val span = last.first - first.first
        if (span < MIN_SPAN_MS) return null
        val midT = first.first + span / 2
        val mid = symbolSamples.minByOrNull { kotlin.math.abs(it.first - midT) } ?: return null
        val d1 = mid.first - first.first
        val d2 = last.first - mid.first
        if (d1 <= 0 || d2 <= 0) return null
        val r1 = (mid.second - first.second) * 1000.0 / d1
        val r2 = (last.second - mid.second) * 1000.0 / d2
        if (r1 <= 0 || r2 <= 0) return null
        if (maxOf(r1, r2) / minOf(r1, r2) > STABLE_RATIO) return null
        return (last.second - first.second) * 1000.0 / span
    }

    private fun far(): Boolean {
        if (blockSamples.size < 2) return false
        val a = blockSamples.first()
        val b = blockSamples.last()
        val shown = b.second - a.second
        val decoded = b.third - a.third
        return shown >= FAR_MIN_BLOCKS && decoded * 2 < shown
    }

    companion object {
        /** Fenêtre du rythme des symboles (ms). */
        const val RATE_WINDOW_MS = 8_000L

        /** Fenêtre minimale avant d'annoncer un temps restant (ms). */
        const val MIN_SPAN_MS = 5_000L

        /** Écart maximal entre les rythmes des deux moitiés de la fenêtre. */
        const val STABLE_RATIO = 2.0

        /** Sans symbole nouveau au-delà : « Signal perdu » (ms). */
        const val LOST_MS = 3_000L

        /** Fenêtre des blocs montrés et décodés (ms). */
        const val BLOCK_WINDOW_MS = 5_000L

        /** Blocs montrés au minimum sur la fenêtre pour juger « Rapprochez-vous ». */
        const val FAR_MIN_BLOCKS = 20L
    }
}
