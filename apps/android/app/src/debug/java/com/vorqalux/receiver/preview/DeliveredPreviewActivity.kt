package com.vorqalux.receiver.preview

import android.os.Bundle
import android.util.Base64
import android.util.Log
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.vorqalux.receiver.core.NativeCore
import com.vorqalux.receiver.start.PlainText
import com.vorqalux.receiver.start.VqBrand
import com.vorqalux.receiver.ui.DeliveredBody
import com.vorqalux.receiver.ui.DeliveredContent
import com.vorqalux.receiver.ui.DeliveredGestures
import com.vorqalux.receiver.ui.DoneContent
import com.vorqalux.receiver.ui.SimpleRxStage
import com.vorqalux.receiver.ui.SystemGestures
import com.vorqalux.receiver.ui.VqTheme

/**
 * Aperçu de l'écran de fin d'un texte ou d'un lien reçu (ADR 0019), CONSTRUCTION DE DÉBOGAGE
 * SEULEMENT (déclaré par src/debug/AndroidManifest.xml, absent de l'APK de publication) : sur un
 * émulateur, aucune réception optique n'est possible, cet aperçu fait passer un contenu donné par
 * adb par le VRAI cœur, à travers le SDK comme l'application ([DeliveredContent.sdkCore]), puis montre
 * le même haut d'écran que la fin de réception ([DeliveredBody] : « Copier », « Partager », « Ouvrir le
 * lien » avec sa nouvelle validation). La réponse brute montrée et journalisée est celle de l'ancien pont
 * (`nativeClassifyDelivered`, même règle) : le SDK rend un objet, pas ce JSON. Il ne montre ni l'enregistrement du fichier ni l'écran de fin d'un
 * fichier ordinaire, qui restent ceux de la réception réelle.
 *
 * ```
 * adb -e shell am start -S -W -n com.vorqalux.app.debug/com.vorqalux.receiver.preview.DeliveredPreviewActivity \
 *     --es vq_nom partage.txt --es vq_base64 aHR0cHM6Ly9leGFtcGxlLmNvbS8=
 * ```
 *
 * `vq_nom` (défaut `partage.txt`) ; contenu par `vq_base64` (octets) ou `vq_texte` (UTF-8) ;
 * `vq_borne` : borne d'affichage à essayer (défaut : celle de l'écran, pour la mesure mémoire).
 * Protégé par `android.permission.DUMP` (shell adb, pas les applications tierces). Écrit dans le
 * journal la réponse du cœur (`VQPREVIEW`).
 */
class DeliveredPreviewActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Même langue que l'écran de fin réel (celle du système).
        PlainText.followSystem()
        val name = intent.getStringExtra("vq_nom") ?: "partage.txt"
        val bytes = intent.getStringExtra("vq_base64")?.let { Base64.decode(it, Base64.DEFAULT) }
            ?: intent.getStringExtra("vq_texte")?.toByteArray(Charsets.UTF_8)
            ?: ByteArray(0)
        val json = try {
            NativeCore.nativeClassifyDelivered(name, bytes)
        } catch (e: Throwable) {
            "erreur : $e"
        }
        Log.i(TAG, "VQPREVIEW nom=$name octets=${bytes.size} reponse=${asciiOnly(json.take(JSON_SHOWN))}")
        val delivered = DeliveredContent.classify(name, bytes, DeliveredContent.sdkCore)
        // Même décision que l'écran de fin (fichier vérifié) : un texte vide ou fait de blancs
        // est un fichier.
        val content = DoneContent.of(SimpleRxStage.RECEIVED, true, true, delivered)
        val displayMax = intent.getIntExtra("vq_borne", DeliveredContent.DISPLAY_MAX)
        // Effets réels du système, chaque appel journalisé (`VQGESTE`) : l'essai d'interface
        // apps/android/tools/test_delivered_preview.py compte ces lignes avant et après chaque toucher.
        val gestures = LoggingGestures(SystemGestures(this))
        setContent {
            VqTheme {
                Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
                    Column(
                        Modifier
                            .fillMaxSize()
                            .windowInsetsPadding(WindowInsets.safeDrawing)
                            .verticalScroll(rememberScrollState())
                            .padding(24.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
                    ) {
                        Text("Aperçu (débogage) : « $name », ${bytes.size} octets", style = MaterialTheme.typography.labelSmall, color = VqBrand.MutedDark)
                        if (content == DoneContent.FILE) {
                            Text(
                                "Fichier ordinaire : l'écran de fin habituel s'applique (non montré par cet aperçu).",
                                style = MaterialTheme.typography.titleMedium,
                                textAlign = TextAlign.Center,
                            )
                        } else {
                            DeliveredBody(delivered, DeliveredContent.sdkCore, gestures, displayMax)
                        }
                        // Début de la réponse brute du cœur, hors ASCII échappé : le champ `text` peut
                        // contenir des caractères de sens d'écriture, qu'il ne faut pas montrer tels
                        // quels ; tronqué, sinon 64 Kio d'écriture CJK font tuer l'aperçu.
                        Text(asciiOnly(json.take(JSON_SHOWN)), style = MaterialTheme.typography.labelSmall, fontFamily = VqBrand.Mono, color = VqBrand.MutedDark)
                    }
                }
            }
        }
    }

    /** Gestes réels, chaque appel journalisé avant d'être fait. */
    private class LoggingGestures(private val real: DeliveredGestures) : DeliveredGestures {
        override fun copy(text: String): Boolean {
            Log.i(TAG, "VQGESTE copy ${text.length}")
            return real.copy(text)
        }

        override fun share(text: String): Boolean {
            Log.i(TAG, "VQGESTE share ${text.length}")
            return real.share(text)
        }

        override fun open(url: String): Boolean {
            Log.i(TAG, "VQGESTE open $url")
            return real.open(url)
        }
    }

    private companion object {
        const val TAG = "VQ-Preview"

        /** Caractères de la réponse brute montrés et journalisés au plus. */
        const val JSON_SHOWN = 300

        fun asciiOnly(s: String): String = buildString {
            for (c in s) if (c.code in 0x20..0x7E) append(c) else append("\\u%04X".format(java.util.Locale.ROOT, c.code))
        }
    }
}
