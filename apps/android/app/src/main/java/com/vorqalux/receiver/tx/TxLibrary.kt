package com.vorqalux.receiver.tx

import com.vorqalux.sdk.Vorqalux
import com.vorqalux.sdk.VorqaluxSender

/** Bibliothèque d'émission du SDK (`libvorqalux_tx.so`), chargée une fois par processus. */
object TxLibrary {
    @Volatile private var state: Result<String>? = null

    /**
     * Charge la bibliothèque et ancre son horloge sur `System.nanoTime()`, base des instants de
     * `Choreographer`, avant toute émission ; rend son identité (JSON) ou l'erreur.
     */
    @Synchronized
    fun load(): Result<String> {
        state?.let { return it }
        val r = runCatching {
            VorqaluxSender.setClockAnchor(System.nanoTime())
            Vorqalux.senderInfoJson()
        }
        state = r
        return r
    }
}
