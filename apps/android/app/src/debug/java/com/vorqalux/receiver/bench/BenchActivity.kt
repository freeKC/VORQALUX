package com.vorqalux.receiver.bench

import android.graphics.SurfaceTexture
import android.os.Build
import android.os.Bundle
import android.util.Log
import android.view.TextureView
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vorqalux.receiver.ui.VqTheme
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.File

/**
 * Banc de rejeu embarqué, CONSTRUCTION DE DÉBOGAGE SEULEMENT (déclaré par
 * src/debug/AndroidManifest.xml, absent de l'APK de publication). Lancé sans toucher l'écran :
 *
 * ```
 * adb shell am start -S -W -n com.vorqalux.app.debug/com.vorqalux.receiver.bench.BenchActivity \
 *     --es vq_rejeu extrait --ei vq_secondes 300 --ef vq_vitesse 1.0 --ez vq_camera true --es vq_id x1
 * ```
 *
 * Protégé par `android.permission.DUMP` (détenue par le shell adb, pas par les applications
 * tierces). Garde l'écran allumé, s'affiche au-dessus de l'écran verrouillé (la caméra exige
 * l'activité au premier plan), rejoue, écrit `vq-bench/sorties/<id>/rapport.json`, puis se ferme.
 */
class BenchActivity : ComponentActivity() {
    private var runner: BenchRunner? = null
    private val message = MutableStateFlow("…")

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
        val dirs = BenchDirs(this)
        val args = try {
            BenchArgsParser.parse(map)
        } catch (e: IllegalArgumentException) {
            refuse(dirs, map["vq_id"] as? String, e.message ?: "arguments invalides")
            return
        }
        if (args.prepareOnly) {
            dirs.prepare()
            File(dirs.root, "pret.json").writeText(
                buildJsonObject {
                    put("pret", true)
                    put("jeux", dirs.sets.absolutePath)
                    put("sorties", dirs.outputs.absolutePath)
                }.toString() + "\n",
            )
            Log.i(TAG, "VQBENCH READY racine=${dirs.root.absolutePath}")
            finish()
            return
        }
        if (savedInstanceState != null) {
            // Recréation (rare : configChanges couvre la rotation) : le rejeu en cours continue sur
            // son fil ; on n'en lance surtout pas un second.
            Log.w(TAG, "activité recréée pendant un banc : pas de second rejeu")
            finish()
            return
        }
        dirs.prepare()
        val r = BenchRunner(this, args, args.runId ?: BenchRunner.defaultRunId()) { _ ->
            runOnUiThread { finishAndRemoveTask() }
        }
        runner = r
        setContent {
            VqTheme {
                val st by r.status.collectAsStateWithLifecycle()
                Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
                    Column(Modifier.fillMaxSize().padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text("Banc de rejeu FF1 (débogage)", style = MaterialTheme.typography.titleMedium)
                        Text(st, style = MaterialTheme.typography.bodyMedium)
                        Text(
                            "Sorties : ${r.outDir.absolutePath}. Ne pas toucher l'écran ; l'activité se ferme à la fin.",
                            style = MaterialTheme.typography.labelSmall,
                        )
                        if (args.camera) {
                            AndroidView(
                                modifier = Modifier.fillMaxWidth().weight(1f),
                                factory = { ctx ->
                                    TextureView(ctx).apply {
                                        surfaceTextureListener = object : TextureView.SurfaceTextureListener {
                                            override fun onSurfaceTextureAvailable(s: SurfaceTexture, w: Int, h: Int) {
                                                r.preview = s
                                            }
                                            override fun onSurfaceTextureSizeChanged(s: SurfaceTexture, w: Int, h: Int) = Unit
                                            override fun onSurfaceTextureDestroyed(s: SurfaceTexture): Boolean = true
                                            override fun onSurfaceTextureUpdated(s: SurfaceTexture) = Unit
                                        }
                                    }
                                },
                            )
                        }
                    }
                }
            }
        }
        r.start()
    }

    /** Arguments refusés : rapport d'échec (si un identifiant est donné) puis fermeture. */
    private fun refuse(dirs: BenchDirs, id: String?, why: String) {
        Log.e(TAG, "VQBENCH REFUSED $why")
        message.value = why
        try {
            val safe = id?.takeIf { Regex("^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$").matches(it) }
            if (safe != null) {
                val out = File(dirs.outputs, safe)
                out.mkdirs()
                File(out, "rapport.json").writeText(
                    buildJsonObject {
                        put("format", "vq-ff1-banc-1")
                        put("run_id", safe)
                        put("ok", false)
                        put("erreurs", kotlinx.serialization.json.buildJsonArray { add(JsonPrimitive("arguments refusés : $why")) })
                    }.toString() + "\n",
                )
            }
        } catch (e: Exception) {
            Log.e(TAG, "rapport de refus", e)
        }
        finish()
    }

    companion object {
        private const val TAG = "VQ-Banc"
    }
}
