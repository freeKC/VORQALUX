package com.vorqalux.receiver.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import androidx.core.net.toUri
import com.vorqalux.receiver.tx.ShareActivity

/**
 * Effets du système de l'écran de fin d'un texte ou d'un lien ([DeliveredGestures]) : presse-papiers,
 * feuille de partage, ouverture d'une adresse. Appelés seulement par [DeliveredTap.perform], dans
 * le gestionnaire d'un bouton ; aucune erreur du système ne remonte (réponse false).
 */
class SystemGestures(private val context: Context) : DeliveredGestures {
    override fun copy(text: String): Boolean = try {
        val cm = context.getSystemService(ClipboardManager::class.java)
        cm?.setPrimaryClip(ClipData.newPlainText("VORQALUX", text))
        cm != null
    } catch (e: RuntimeException) {
        false
    }

    /**
     * Feuille de partage du système, sans VORQALUX parmi les cibles (le texte reçu ne repart pas
     * vers l'écran Envoyer par ce bouton).
     */
    override fun share(text: String): Boolean = try {
        val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text)
        val chooser = Intent.createChooser(send, null)
            .putExtra(Intent.EXTRA_EXCLUDE_COMPONENTS, arrayOf(ComponentName(context, ShareActivity::class.java)))
        context.startActivity(chooser)
        true
    } catch (e: RuntimeException) {
        // ActivityNotFoundException, SecurityException.
        false
    }

    /**
     * Ouvre [url] dans l'application associée (navigateur ou application du site), catégorie
     * `BROWSABLE`, sans composant imposé. [url] est l'adresse rendue par le cœur
     * ([DeliveredContent.openLink]).
     */
    override fun open(url: String): Boolean = try {
        context.startActivity(Intent(Intent.ACTION_VIEW, url.toUri()).addCategory(Intent.CATEGORY_BROWSABLE))
        true
    } catch (e: RuntimeException) {
        // ActivityNotFoundException, SecurityException.
        false
    }
}
