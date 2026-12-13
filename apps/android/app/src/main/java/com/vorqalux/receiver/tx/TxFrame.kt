package com.vorqalux.receiver.tx

import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.sqrt

/**
 * Placement de la trame FF1 sur la surface d'émission (fonctions pures, testées en JVM).
 *
 * La trame est dessinée en PIXELS PHYSIQUES EXACTS : un pixel de trame = un pixel de la surface,
 * sans mise à l'échelle ni filtrage, la surface plein écran ayant la taille du mode d'affichage.
 * Les zones que l'écran ne montre pas (encoche ou poinçon de la caméra avant, coins arrondis)
 * sont évitées par des marges noires : la trame est plus petite que la surface et décalée.
 */
object TxFrame {
    /** Marges en pixels (gauche, haut, droite, bas). */
    data class Insets(val left: Int = 0, val top: Int = 0, val right: Int = 0, val bottom: Int = 0)

    /** Rectangle de la trame dans la surface. */
    data class Rect(val left: Int, val top: Int, val width: Int, val height: Int)

    /**
     * Retrait qui sort un rectangle d'un coin arrondi de rayon [radius] : le coin `(m, m)` du
     * rectangle est dans l'arrondi si `(r − m)·√2 ≤ r`, d'où `m = ⌈r·(1 − 1/√2)⌉`.
     */
    fun cornerInset(radius: Int): Int = if (radius <= 0) 0 else ceil(radius * (1.0 - 1.0 / sqrt(2.0))).toInt()

    /**
     * Trame d'une surface [surfaceW] × [surfaceH] : sur chaque bord, le plus grand de la marge de
     * l'encoche ([cutout], marges sûres du système) et du retrait des coins arrondis
     * ([cornerRadius], plus grand rayon des quatre coins), plus [extra] ; null si rien ne reste.
     */
    fun frameRect(surfaceW: Int, surfaceH: Int, cutout: Insets, cornerRadius: Int, extra: Int): Rect? {
        val c = cornerInset(cornerRadius)
        val l = max(cutout.left, c) + extra
        val t = max(cutout.top, c) + extra
        val r = max(cutout.right, c) + extra
        val b = max(cutout.bottom, c) + extra
        val w = surfaceW - l - r
        val h = surfaceH - t - b
        return if (w <= 0 || h <= 0) null else Rect(l, t, w, h)
    }

    /**
     * Plus grand mode annoncé s'il est plus grand que le mode courant ([currentW] × [currentH]),
     * sinon null : signe d'une résolution réduite par l'utilisateur (le panneau agrandit alors
     * l'image). Ne voit rien si le système n'expose pas les autres résolutions comme des modes.
     */
    fun largerMode(currentW: Int, currentH: Int, modes: List<Pair<Int, Int>>): Pair<Int, Int>? {
        val area = currentW.toLong() * currentH
        return modes.maxByOrNull { it.first.toLong() * it.second }?.takeIf { it.first.toLong() * it.second > area }
    }

    /**
     * Vrai si la surface a la taille physique du mode d'affichage (dans un sens ou dans l'autre :
     * les tailles du mode sont données dans l'orientation naturelle de l'écran).
     */
    fun pixelsExact(surfaceW: Int, surfaceH: Int, modeW: Int, modeH: Int): Boolean =
        (surfaceW == modeW && surfaceH == modeH) || (surfaceW == modeH && surfaceH == modeW)
}
