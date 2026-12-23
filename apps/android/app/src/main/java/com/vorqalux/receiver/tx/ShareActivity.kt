package com.vorqalux.receiver.tx

import android.app.Activity
import android.content.ClipData
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.Environment
import androidx.core.content.IntentCompat
import com.vorqalux.receiver.start.PlainText
import java.io.File

/**
 * Cible de partage du système (« Partager », « VORQALUX : envoyer par l'écran »), filtre
 * `android.intent.action.SEND` de type `*` / `*`. Activité EXPORTÉE (nécessaire) et sans
 * interface : elle ne fait RIEN d'autre que lire l'intention reçue ([ShareFlow.classify] :
 * fichier par URI `content`, URI `file` seulement lisible sous le stockage partagé hors
 * Android/data et Android/obb (jamais un fichier privé de l'application), ou
 * texte seul) et lancer l'écran Envoyer (non exporté) en parcours simple, en lui transmettant la
 * permission de lecture de l'URI. Elle est dans la tâche de l'application qui partage : à la fin,
 * « Terminer » y ramène. Aucune émission ne démarre ici ; l'écran Envoyer applique l'accord donné
 * à l'avertissement de scintillement ([ZeroTap]). `ACTION_SEND_MULTIPLE` n'est pas pris.
 *
 * Une URI que l'application n'a pas le droit de lire (partage sans droit de lecture, droit déjà
 * retiré) fait lever `SecurityException` au lancement lui-même, parce qu'on ne peut pas transmettre
 * un droit qu'on n'a pas : l'écran Envoyer est alors ouvert sur le refus ([ShareFlow.forward]).
 */
class ShareActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Langue du système avant tout : les noms de secours en dépendent (TxFlow.safeName),
        // et le processus peut démarrer ici.
        PlainText.followSystem()
        val fwd = sendIntent()
        // Extras malformés (Parcelable inconnu, BadParcelableException) : refus, jamais d'arrêt brutal.
        val read = runCatching {
            val stream = streamUri(intent)
            val r = ShareFlow.classify(intent?.action, stream?.scheme, intent?.getCharSequenceExtra(Intent.EXTRA_TEXT), intent?.getCharSequenceExtra(Intent.EXTRA_SUBJECT))
            stream to r
        }.getOrElse { null to ShareFlow.Request.Refused("intention illisible : ${it.javaClass.simpleName}") }
        val stream = read.first
        when (val r = read.second) {
            ShareFlow.Request.Stream -> if (stream != null) forwardUri(fwd, stream) else fwd.putExtra(SendActivity.EXTRA_SHARE_REFUSAL, ShareFlow.REFUSED_EMPTY)
            ShareFlow.Request.FileStream ->
                if (stream != null && fileUriAllowed(stream)) {
                    forwardUri(fwd, stream)
                } else {
                    fwd.putExtra(SendActivity.EXTRA_SHARE_REFUSAL, ShareFlow.REFUSED_SCHEME + " : file")
                }
            is ShareFlow.Request.Text -> fwd.putExtra(SendActivity.EXTRA_SHARE_TEXT, r.text).putExtra(SendActivity.EXTRA_SHARE_NAME, r.name)
            is ShareFlow.Request.Refused -> fwd.putExtra(SendActivity.EXTRA_SHARE_REFUSAL, r.reason)
        }
        ShareFlow.forward(
            request = read.second,
            launch = { startActivity(fwd) },
            // Intention NEUVE, sans l'URI ni le droit de lecture : la même serait refusée de nouveau.
            refuse = { reason -> startActivity(sendIntent().putExtra(SendActivity.EXTRA_SHARE_REFUSAL, reason)) },
        )
        finish()
    }

    private fun sendIntent() = Intent(this, SendActivity::class.java).putExtra(SendActivity.EXTRA_SHARE, true)

    private fun forwardUri(fwd: Intent, uri: Uri) {
        fwd.putExtra(SendActivity.EXTRA_SHARE_URI, uri)
        // Permission de lecture transmise à l'écran Envoyer (même application) pour cette URI seulement.
        fwd.clipData = ClipData.newRawUri("", uri)
        fwd.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    }

    private fun streamUri(i: Intent?): Uri? =
        if (i == null) null else IntentCompat.getParcelableExtra(i, Intent.EXTRA_STREAM, Uri::class.java)

    /** URI `file` : lisible, sous le stockage partagé, hors Android/data et Android/obb. */
    private fun fileUriAllowed(uri: Uri): Boolean = runCatching {
        val f = File(uri.path ?: return false)
        @Suppress("DEPRECATION")
        val shared = Environment.getExternalStorageDirectory()?.canonicalPath
        ShareFlow.fileAllowed(f.canonicalPath, shared, f.canRead())
    }.getOrDefault(false)
}
