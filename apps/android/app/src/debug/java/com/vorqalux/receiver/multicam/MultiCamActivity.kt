package com.vorqalux.receiver.multicam

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.util.Log
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vorqalux.receiver.ui.VqTheme
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.File

/**
 * Essai d'acquisition multicapteur, CONSTRUCTION DE DÉBOGAGE SEULEMENT (déclarée par
 * src/debug/AndroidManifest.xml, absente de l'APK de publication), à côté du banc FF1. Lancée
 * sans toucher l'écran :
 *
 * ```
 * adb install -r -g app-debug.apk        # -g accorde CAMERA (sinon : refus immédiat et motivé)
 * adb shell am start -S -W -n com.vorqalux.receiver/.multicam.MultiCamActivity \
 *     --es vq_capteurs 0,1,2 --es vq_tailles 960x720 --es vq_uc distincts --ei vq_secondes 60 --es vq_id trio-uc
 * ```
 *
 * Extras : voir [MultiCamArgsParser.KEYS] et le README de l'application. Protégée par
 * `android.permission.DUMP` (shell adb). Garde l'écran allumé, s'affiche au-dessus de l'écran
 * verrouillé (la caméra exige l'activité au premier plan), écrit `vq-multicam/<id>/`, puis se ferme.
 */
class MultiCamActivity : ComponentActivity() {
    private var runner: MultiCamRunner? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        if (Build.VERSION.SDK_INT >= 27) {
            setShowWhenLocked(true)
            setTurnScreenOn(true)
        }
        val extras = intent.extras
        val map = extras?.keySet()?.associateWith { k ->
            @Suppress("DEPRECATION")
            extras.get(k)
        }.orEmpty()
        val args = try {
            MultiCamArgsParser.parse(map)
        } catch (e: IllegalArgumentException) {
            refuse(map["vq_id"] as? String, e.message ?: "arguments invalides")
            return
        }
        if (!args.discoveryOnly &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED
        ) {
            // Refus net et immédiat : ce n'est pas une panne récupérable par redémarrage.
            refuse(
                args.runId,
                "permission CAMERA absente : installer avec adb install -r -g, ou adb shell pm grant " +
                    "com.vorqalux.receiver android.permission.CAMERA",
            )
            return
        }
        if (savedInstanceState != null) {
            Log.w(TAG, "activité recréée pendant un essai : pas de second essai")
            finish()
            return
        }
        val r = MultiCamRunner(this, args, args.runId ?: MultiCamRunner.defaultRunId()) { _ ->
            runOnUiThread { finishAndRemoveTask() }
        }
        runner = r
        setContent {
            VqTheme {
                val st by r.status.collectAsStateWithLifecycle()
                Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
                    Column(
                        Modifier.fillMaxSize().padding(12.dp).verticalScroll(rememberScrollState()),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text("Essai multicapteur (débogage)", style = MaterialTheme.typography.titleMedium)
                        Text(st, style = MaterialTheme.typography.bodySmall, fontFamily = FontFamily.Monospace)
                        Text(
                            "Sorties : ${r.outDir.absolutePath}. Ne pas toucher l'écran ; l'activité se ferme à la fin.",
                            style = MaterialTheme.typography.labelSmall,
                        )
                    }
                }
            }
        }
        r.start()
    }

    override fun onDestroy() {
        runner?.requestStop()
        super.onDestroy()
    }

    /** Arguments refusés : rapport d'échec (si un identifiant valide est donné) puis fermeture. */
    private fun refuse(id: String?, why: String) {
        Log.e(TAG, "VQMC REFUSED $why")
        try {
            val safe = id?.takeIf { Regex("^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$").matches(it) }
            if (safe != null) {
                val out = File(MultiCamDirs(this).root, safe)
                out.mkdirs()
                File(out, "rapport.json").writeText(
                    buildJsonObject {
                        put("format", MultiCamRunner.REPORT_FORMAT)
                        put("run_id", safe)
                        put("ok", false)
                        put("erreurs", buildJsonArray { add(JsonPrimitive("arguments refusés : $why")) })
                    }.toString() + "\n",
                )
            }
        } catch (e: Exception) {
            Log.e(TAG, "rapport de refus", e)
        }
        finish()
    }

    companion object {
        private const val TAG = "VQ-MC"
    }
}
