package com.vorqalux.receiver.tx

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.math.max

/**
 * Zone d'émission sous l'habillage de l'application (fonctions pures, testées en JVM).
 *
 * La surface d'émission couvre toute la fenêtre (étendue sous les barres du système et
 * l'encoche) ; la ZONE est la partie de cette surface où la trame peut être dessinée en pixels
 * physiques exacts : surface moins, sur chaque bord, le plus grand de la barre du système visible,
 * de la marge sûre de l'encoche et du retrait des coins arrondis, moins la barre d'application
 * (habillage) et une marge. La zone est calculée UNE fois au démarrage de l'émission ; la trame
 * qui y est émise (dimensions, origine, module, programme) est décidée par la règle partagée de la
 * façade, côté natif (`nativePreview`, `nativeStart`) : aucune règle de taille ici.
 *
 * Barre d'application : rail vertical sur le côté de l'encoche (ou de la barre de navigation à
 * trois boutons) en paysage, barre horizontale en haut en portrait. En paysage, la hauteur de
 * l'écran limite la trame (module visé ⌊min(L, H)/100⌋ de la règle) et la largeur est en excès :
 * un rail latéral ne prend que de la largeur, et sur le côté de l'encoche il recouvre une bande
 * déjà perdue pour la trame.
 */
object TxZone {
    /** Place de la barre d'application. */
    enum class Bar {
        /** Aucune (plein écran sans habillage, mode avancé). */
        NONE,

        /** Rail vertical sur le côté le plus entamé (encoche, barre de navigation latérale). */
        SIDE,

        /** Barre horizontale en haut. */
        TOP,
    }

    /** Barre d'application (rectangle dans la surface, null si aucune) et zone de la trame. */
    data class Layout(val bar: TxFrame.Rect?, val zone: TxFrame.Rect, val barOnLeft: Boolean)

    /** Barre d'application de l'habillage selon l'orientation : rail en paysage, en haut en portrait. */
    fun barFor(dressed: Boolean, portrait: Boolean): Bar = when {
        !dressed -> Bar.NONE
        portrait -> Bar.TOP
        else -> Bar.SIDE
    }

    /**
     * Disposition d'une surface [surfaceW] × [surfaceH] (pixels physiques, la fenêtre entière) :
     * [bars] barres du système VISIBLES, [cutout] marges sûres de l'encoche, [cornerRadius] plus
     * grand rayon des coins arrondis, barre d'application [bar] d'épaisseur [barPx], marge
     * supplémentaire [extra] autour de la zone ; null si la zone serait vide.
     */
    fun layout(
        surfaceW: Int,
        surfaceH: Int,
        bars: TxFrame.Insets,
        cutout: TxFrame.Insets,
        cornerRadius: Int,
        bar: Bar,
        barPx: Int,
        extra: Int,
    ): Layout? {
        val c = TxFrame.cornerInset(cornerRadius)
        // Ce que le système retire de chaque bord (barres visibles, encoche).
        val sysL = max(bars.left, cutout.left)
        val sysT = max(bars.top, cutout.top)
        val sysR = max(bars.right, cutout.right)
        val sysB = max(bars.bottom, cutout.bottom)
        var l = max(sysL, c)
        var t = max(sysT, c)
        var r = max(sysR, c)
        val b = max(sysB, c)
        // Rail du côté le plus entamé (gauche à égalité).
        val onLeft = sysL >= sysR
        val barRect = when (bar) {
            Bar.NONE -> null
            Bar.TOP -> TxFrame.Rect(0, 0, surfaceW, sysT + barPx).also { t = max(t, it.height) }
            Bar.SIDE -> if (onLeft) {
                TxFrame.Rect(0, 0, sysL + barPx, surfaceH).also { l = max(l, it.width) }
            } else {
                TxFrame.Rect(surfaceW - sysR - barPx, 0, sysR + barPx, surfaceH).also { r = max(r, it.width) }
            }
        }
        val w = surfaceW - l - r - 2 * extra
        val h = surfaceH - t - b - 2 * extra
        if (w <= 0 || h <= 0) return null
        return Layout(barRect, TxFrame.Rect(l + extra, t + extra, w, h), onLeft)
    }

    /**
     * Marges du système ESTIMÉES dans l'orientation d'émission avant d'y être (prévisualisation
     * de l'écran Envoyer, tenu en portrait) ; HYPOTHÈSES : la surface tourne de 90° dans le sens
     * de `SCREEN_ORIENTATION_LANDSCAPE` (le haut du portrait passe à gauche) ; l'encoche suit la
     * dalle ; la barre de navigation par gestes reste en bas avec la même épaisseur ; la barre
     * d'état est masquée pendant l'émission. La zone réelle est mesurée au démarrage.
     *
     * Rend (largeur, hauteur, barres visibles pendant l'émission, encoche) dans l'orientation
     * d'émission.
     */
    data class Estimate(val width: Int, val height: Int, val bars: TxFrame.Insets, val cutout: TxFrame.Insets)

    fun estimate(
        currentW: Int,
        currentH: Int,
        navigation: TxFrame.Insets,
        cutout: TxFrame.Insets,
        portraitTarget: Boolean,
        dressed: Boolean,
    ): Estimate {
        val currentPortrait = currentH > currentW
        // En plein écran sans habillage, les deux barres sont masquées.
        val nav = if (dressed) navigation else TxFrame.Insets()
        if (currentPortrait == portraitTarget) return Estimate(currentW, currentH, nav, cutout)
        val rotatedCutout = if (portraitTarget) {
            // Paysage (haut du portrait à gauche) vers portrait : la gauche remonte en haut.
            TxFrame.Insets(left = cutout.bottom, top = cutout.left, right = cutout.top, bottom = cutout.right)
        } else {
            // Portrait vers paysage : le haut passe à gauche.
            TxFrame.Insets(left = cutout.top, top = cutout.right, right = cutout.bottom, bottom = cutout.left)
        }
        val navThickness = maxOf(nav.left, nav.top, nav.right, nav.bottom)
        return Estimate(currentH, currentW, TxFrame.Insets(bottom = navThickness), rotatedCutout)
    }

    /** Demande à la règle (JSON de la zone pour `nativePreview` et `nativeStart`). */
    fun zoneJson(zone: TxFrame.Rect, refreshHz: Double, modeHz: Double?, label: String): JsonObject = buildJsonObject {
        put("width", zone.width)
        put("height", zone.height)
        put("refresh_hz", refreshHz)
        modeHz?.let { put("mode_hz", it) }
        put("label", label)
    }

    /**
     * Rectangle de la trame dans la SURFACE d'après la réponse native (`frame_width`,
     * `frame_height`, `origin_x`, `origin_y` du démarrage ou de l'objet `fit`) : coin de la zone
     * plus origine ; null si la réponse est incomplète ou sort de la zone.
     */
    fun placeFrame(zone: TxFrame.Rect, o: JsonObject): TxFrame.Rect? {
        val w = TxReport.long(o, "frame_width")?.toInt() ?: return null
        val h = TxReport.long(o, "frame_height")?.toInt() ?: return null
        val x = TxReport.long(o, "origin_x")?.toInt() ?: return null
        val y = TxReport.long(o, "origin_y")?.toInt() ?: return null
        if (w <= 0 || h <= 0 || x < 0 || y < 0 || x + w > zone.width || y + h > zone.height) return null
        return TxFrame.Rect(zone.left + x, zone.top + y, w, h)
    }
}
