package com.vorqalux.receiver.tx

import android.content.Context
import androidx.core.content.edit
import com.vorqalux.receiver.core.VqFormat
import kotlin.math.ceil

/**
 * Démarrage « zéro appui » du parcours simple (DÉCISION DU PROPRIÉTAIRE du 2026-12-13) :
 * l'avertissement de scintillement est validé UNE SEULE FOIS par appareil (« J'ai compris »,
 * mémorisé, révocable dans « À propos ») ; ensuite, dès que le fichier est prêt, un compte à
 * rebours visible de 2 s (« L'écran va scintiller », « Annuler ») puis l'émission démarre seule.
 * Garde-fou : le compte à rebours ne tourne que si l'activité est au premier plan, avec le focus
 * de la fenêtre, écran allumé et déverrouillé ; sinon il est interrompu et un appui sur
 * « Démarrer » est demandé. L'écran technique (Outils experts) garde l'avertissement à chaque
 * émission. Fonctions pures et compte à rebours testés en JVM (AutoStartTest).
 */
object ZeroTap {
    /** Ce que montre le parcours simple quand le fichier est prêt. */
    enum class Step {
        /** Avertissement jamais validé sur cet appareil : écran de sécurité, « J'ai compris ». */
        SAFETY_SCREEN,

        /** Compte à rebours puis démarrage seul. */
        COUNTDOWN,

        /** Compte à rebours interrompu (arrière-plan, focus, écran) : « Démarrer » à la main. */
        MANUAL,
    }

    fun step(consent: Boolean, autoInterrupted: Boolean): Step = when {
        !consent -> Step.SAFETY_SCREEN
        autoInterrupted -> Step.MANUAL
        else -> Step.COUNTDOWN
    }

    /** Conditions du compte à rebours : premier plan, focus, écran allumé, déverrouillé. */
    fun gateOpen(resumed: Boolean, hasFocus: Boolean, interactive: Boolean, keyguardLocked: Boolean): Boolean =
        resumed && hasFocus && interactive && !keyguardLocked
}

/** Compte à rebours (horloge fournie par l'appelant, ms). */
class Countdown(private val durationMs: Long = DURATION_MS) {
    sealed interface State {
        data object Idle : State
        data class Running(val secondsLeft: Int) : State
        data object Done : State
        data object Cancelled : State
    }

    private var startMs = -1L
    var state: State = State.Idle
        private set

    val running: Boolean get() = state is State.Running

    fun start(nowMs: Long): State {
        startMs = nowMs
        state = State.Running(secondsLeft(nowMs))
        return state
    }

    /** Avance ; [gateOpen] faux : annulé (jamais de démarrage sans les conditions). */
    fun tick(nowMs: Long, gateOpen: Boolean): State {
        if (state !is State.Running) return state
        state = when {
            !gateOpen -> State.Cancelled
            nowMs - startMs >= durationMs -> State.Done
            else -> State.Running(secondsLeft(nowMs))
        }
        return state
    }

    fun cancel() {
        if (state is State.Running) state = State.Cancelled
    }

    fun reset() {
        state = State.Idle
        startMs = -1L
    }

    private fun secondsLeft(nowMs: Long): Int = ceil((durationMs - (nowMs - startMs)).coerceAtLeast(0) / 1000.0).toInt().coerceAtLeast(1)

    companion object {
        const val DURATION_MS = 2_000L
    }
}

/** Accord donné à l'avertissement de scintillement (préférences privées propres à l'émission). */
class TxConsentStore(context: Context) {
    private val prefs = context.applicationContext.getSharedPreferences("vq_tx_consent", Context.MODE_PRIVATE)

    fun given(): Boolean = prefs.getBoolean(KEY, false)

    fun give() = prefs.edit { putBoolean(KEY, true) }

    fun withdraw() = prefs.edit { remove(KEY) }

    private companion object {
        const val KEY = "avertissement_scintillement_valide"
    }
}

/**
 * Durée estimée de l'émission, un MINIMUM : symboles nécessaires au fichier (C·K de 256 octets,
 * [VqFormat]) au débit NET calculé de la trame (`net_kio_s` de l'objet `fit` rendu par la règle).
 * L'émetteur ne sait rien de la réception : la réception réelle prend au moins ce temps.
 */
object SendEstimate {
    fun seconds(fileSize: Long?, netKioS: Double?): Long? {
        if (fileSize == null || fileSize < 0 || netKioS == null || !netKioS.isFinite() || netKioS <= 0) return null
        val bytes = VqFormat.neededSymbolsForSize(fileSize) * VqFormat.SYMBOL_SIZE
        return ceil(bytes / (netKioS * 1024.0)).toLong().coerceAtLeast(1)
    }
}
