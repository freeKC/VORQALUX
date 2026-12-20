package com.vorqalux.receiver.camera

/**
 * Décisions du sondage à 4 Hz sur la caméra rapide (classe pure, testée en JVM) : câblage du
 * gardien du point ([FocusKeeper]) et du chien de garde ([FrameWatchdog]) sur l'état publié par
 * la caméra ([FastCameraStatus]) et l'instantané natif. `FastViewModel` ne fait qu'exécuter la
 * [Decision] rendue (fil du sondage seulement).
 *
 * - Signal : états décodés PLUS symboles remis. Les états sont comptés par le cœur avant la
 *   fusion et sans attendre l'accord de l'utilisateur, les symboles seulement après : le point
 *   peut être figé pendant la question « Recevoir ce fichier ? ».
 * - Le point n'est piloté qu'en capture (caméra en `RUNNING`, écran en capture).
 * - Mode de secours (sans pose manuelle) : la reprise du point est ignorée, la nouvelle mesure
 *   d'[AeRemeter] relâche déjà exposition, balance des blancs et point.
 * - Chien de garde : ouverture et configuration avec délai de grâce, requête répétée posée
 *   (chauffe, verrouillage, capture) sans image depuis 2 s ; numéro de démarrage rendu avec la
 *   décision, pour qu'une relance mise en file ne tue pas un démarrage plus récent.
 */
class CameraSupervisor(
    private val keeper: FocusKeeper = FocusKeeper(),
    private val watchdog: FrameWatchdog = FrameWatchdog(),
) {
    data class Decision(val focus: FocusKeeper.Action, val watchdog: FrameWatchdog.Action, val startSeq: Int)

    /**
     * [cameraRunning] : `FastCamera.isRunning` ; [capturing] : écran en capture ; [images] :
     * images reçues depuis le démarrage.
     */
    fun poll(
        nowMs: Long,
        cs: FastCameraStatus,
        cameraRunning: Boolean,
        capturing: Boolean,
        images: Long,
        statesDecoded: Long,
        symbols: Long,
    ): Decision {
        val plan = cs.plan
        val focusRunning = cameraRunning && capturing && cs.phase == FastCameraPhase.RUNNING
        var focus = keeper.update(nowMs, focusRunning, cs.focus, cs.focusSeq, cs.focusMisses, statesDecoded + symbols)
        if (focus == FocusKeeper.Action.RESCAN && plan?.manualExposure != true) focus = FocusKeeper.Action.NONE
        val opening = cameraRunning && cs.phase in OPENING_PHASES
        val streaming = cameraRunning && cs.phase in STREAMING_PHASES
        val w = watchdog.update(nowMs, cs.startSeq, opening, streaming, images)
        return Decision(focus, w, cs.startSeq)
    }

    fun reset() {
        keeper.reset()
        watchdog.reset()
    }

    companion object {
        /** Ouverture et configuration : aucune image attendue encore (délai de grâce). */
        val OPENING_PHASES = setOf(FastCameraPhase.OPENING, FastCameraPhase.CONFIGURING)

        /** Requête répétée posée : des images doivent arriver. */
        val STREAMING_PHASES = setOf(FastCameraPhase.WARMUP, FastCameraPhase.LOCKING, FastCameraPhase.RUNNING)
    }
}
