package com.vorqalux.receiver.multicam

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.util.Log
import android.view.WindowManager
import android.view.Surface
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import com.vorqalux.receiver.camera.multi.CapturePlan
import kotlinx.coroutines.delay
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
 * adb shell am start -S -W -n com.vorqalux.app.debug/com.vorqalux.receiver.multicam.MultiCamActivity \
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
                    "$packageName android.permission.CAMERA",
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
                val aim by r.aim.collectAsStateWithLifecycle()
                Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
                    Box(Modifier.fillMaxSize()) {
                        Column(Modifier.fillMaxSize().padding(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text("Essai multicapteur (débogage)", style = MaterialTheme.typography.titleSmall)
                            Viewfinder(r, Modifier.fillMaxWidth().weight(1f))
                            Column(Modifier.fillMaxWidth().heightIn(max = 160.dp).verticalScroll(rememberScrollState())) {
                                Text(st, style = MaterialTheme.typography.bodySmall, fontFamily = FontFamily.Monospace)
                                Text(
                                    "Sorties : ${r.outDir.absolutePath}. L'activité se ferme à la fin.",
                                    style = MaterialTheme.typography.labelSmall,
                                )
                            }
                        }
                        AimBanner(r.label, aim, Modifier.align(Alignment.BottomCenter).fillMaxWidth())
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

/** Rotation de l'écran en degrés (0, 90, 180, 270). */
@Suppress("DEPRECATION")
private fun ComponentActivity.displayRotationDeg(): Int = when (windowManager.defaultDisplay.rotation) {
    Surface.ROTATION_90 -> 90
    Surface.ROTATION_180 -> 180
    Surface.ROTATION_270 -> 270
    else -> 0
}

/**
 * Vignettes de visée (une par source, le capteur principal en plus grand) avec l'aide au cadrage
 * en gros caractères, verte quand des états optiques arrivent. Rafraîchies 8 fois par seconde à
 * partir des images déjà capturées ([PreviewSink]) : aucun flux caméra en plus.
 */
@Composable
private fun ComponentActivity.Viewfinder(r: MultiCamRunner, modifier: Modifier) {
    val framing by r.framing.collectAsStateWithLifecycle()
    var tick by remember { mutableIntStateOf(0) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(125)
            tick++
        }
    }
    // tick lu AVANT tout retour : sans cela, la fonction ne se recomposait jamais quand l'aperçu
    // n'était pas encore prêt au premier affichage (r.preview et r.uiPlan ne sont pas des états
    // Compose) : vignettes jamais rendues, aperçu noir (constaté sur l'appareil, rendu_ms = 0).
    if (tick < 0) return
    val pv = r.preview
    val plan = r.uiPlan
    if (pv == null || plan == null) {
        Box(modifier, contentAlignment = Alignment.Center) {
            Text(if (pv == null && plan != null) "aperçu coupé (vq_apercu false)" else "aperçu en préparation", style = MaterialTheme.typography.bodyMedium)
        }
        return
    }
    val rot = displayRotationDeg()
    // Aperçu de la seule source de visée (vq_apercu visee) : elle seule a une vignette.
    val shown = plan.sources.filter { pv.has(it) }
    val main = if (plan.referenceSource in shown) plan.referenceSource else shown.firstOrNull() ?: plan.referenceSource
    val others = shown.filter { it != main }
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Thumb(pv, plan, main, rot, r.previewRotation, framing[main], tick, Modifier.weight(2f).fillMaxHeight())
        if (others.isNotEmpty()) {
            Column(Modifier.weight(1f).fillMaxHeight(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                for (s in others) Thumb(pv, plan, s, rot, r.previewRotation, framing[s], tick, Modifier.weight(1f).fillMaxWidth())
            }
        }
    }
}

/**
 * Protocole de visée en GROS, SOUS l'aperçu (la vignette de visée reste dégagée) : nom de la configuration (campagnes) ; « VISEZ L'ÉCRAN » et compte à
 * rebours de stabilité avant le départ ; bandeau discret pendant la mesure ; « JAMAIS VISÉ » en
 * cas d'échec. Rien sans protocole ni nom.
 */
@Composable
private fun AimBanner(label: String?, aim: AimUi?, modifier: Modifier) {
    if (label == null && aim == null) return
    val waiting = aim == null || aim.phase == AimGate.Phase.WAITING
    val bg = when {
        aim?.phase == AimGate.Phase.NEVER_AIMED -> Color(0xE0B00020)
        waiting -> Color(0xB0000000)
        else -> Color(0x99000000)
    }
    Column(modifier.background(bg).padding(12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        label?.let {
            Text(it.replace('_', ' '), color = Color.White, fontSize = if (waiting) 26.sp else 16.sp, fontWeight = FontWeight.Bold)
        }
        when (aim?.phase) {
            null -> Text("préparation…", color = Color.White, fontSize = 22.sp)
            AimGate.Phase.WAITING -> {
                Text("VISEZ L'ÉCRAN", color = Color(0xFFFFC107), fontSize = 32.sp, fontWeight = FontWeight.Black)
                val left = (aim.needS - aim.stableS).coerceAtLeast(0.0)
                Text(
                    if (aim.stableS > 0) "stable : départ dans %.1f s".format(java.util.Locale.ROOT, left) else "bandeau non vu sur s${aim.source}",
                    color = if (aim.stableS > 0) Color(0xFF3DDC84) else Color.White,
                    fontSize = 22.sp,
                    fontWeight = FontWeight.Bold,
                )
                Text("attente %.0f / %.0f s".format(java.util.Locale.ROOT, aim.waitedS, aim.maxS), color = Color.White, fontSize = 16.sp)
            }
            AimGate.Phase.RUNNING -> Text(
                "MESURE : %.0f s visées, pertes de visée %.0f s".format(java.util.Locale.ROOT, aim.aimedS, aim.lostS),
                color = Color(0xFF3DDC84),
                fontSize = 20.sp,
                fontWeight = FontWeight.Bold,
            )
            AimGate.Phase.NEVER_AIMED -> Text("JAMAIS VISÉ", color = Color.White, fontSize = 32.sp, fontWeight = FontWeight.Black)
        }
    }
}

@Composable
private fun Thumb(pv: PreviewSink, plan: CapturePlan, source: Int, displayRot: Int, extraRot: Int, f: Framing?, tick: Int, modifier: Modifier) {
    val sp = plan.stream(source)
    val rot = PreviewSink.rotationFor(sp?.sensorOrientation, displayRot, extraRot)
    Box(modifier.background(Color.Black)) {
        // tick lu ici : la vignette est redessinée à chaque rafraîchissement.
        val bmp = if (tick >= 0) pv.render(source, rot) else null
        if (bmp != null) {
            Image(bmp.asImageBitmap(), contentDescription = "aperçu s$source", modifier = Modifier.fillMaxSize(), contentScale = ContentScale.Fit)
        }
        Column(Modifier.align(Alignment.TopStart).background(Color(0x99000000)).padding(4.dp)) {
            Text(
                "s$source${sp?.focalMm?.let { " f=$it mm" } ?: ""}",
                color = Color.White,
                fontSize = 18.sp,
                fontWeight = FontWeight.Bold,
            )
            if (f?.standby == true) {
                Text("VEILLE", color = Color(0xFFB0BEC5), fontSize = 22.sp, fontWeight = FontWeight.Bold)
            }
            Text(
                f?.label ?: "-",
                color = if (f?.good == true) Color(0xFF3DDC84) else Color(0xFFFFC107),
                fontSize = 20.sp,
                fontWeight = FontWeight.Bold,
            )
        }
    }
}
