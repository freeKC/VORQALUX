package com.vorqalux.receiver.tx

import android.annotation.SuppressLint
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ActivityInfo
import android.graphics.PixelFormat
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.Display
import android.view.Gravity
import android.view.MotionEvent
import android.view.RoundedCorner
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.TextView
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.ui.platform.ComposeView
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.lifecycleScope
import com.vorqalux.receiver.start.HomeActivity
import com.vorqalux.receiver.start.VqBrandTheme
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/**
 * Écran « Envoyer » : choix du fichier (sélecteur du système, sans permission de stockage),
 * préparation, avertissement de scintillement, puis émission en PLEIN ÉCRAN.
 *
 * Plein écran (phases [TxFlow.fullScreen]) : orientation verrouillée en PAYSAGE (l'écran du
 * téléphone, 3120 × 1440 sur le S24+, est plus proche du 16:9 d'une webcam couchée), mode
 * d'affichage demandé (même résolution, fréquence la plus haute) puis relu, cadence MESURÉE sur
 * ~1 s de synchronisations verticales, luminosité de la fenêtre au maximum (rendue à l'arrêt),
 * écran maintenu allumé, barres système masquées, fenêtre étendue sous l'encoche (la trame
 * l'évite par des marges, [TxFrame]).
 *
 * ARRÊT IMMÉDIAT : un appui n'importe où, la touche retour, la mise en arrière-plan, la perte du
 * focus, l'extinction de l'écran ou la destruction de la surface déclenchent [stopNow] : vue
 * sombre par-dessus la surface (image fixe), arrêt de la présentation, `nativeStop` (sans
 * verrou), puis, hors du fil principal, fin des fils natifs, bilan et libération de la poignée.
 *
 * NOT RUN sur appareil : écran compilé, jamais exécuté dans le lot.
 */
class SendActivity : ComponentActivity() {
    private val vm: SendViewModel by viewModels()
    private val main = Handler(Looper.getMainLooper())

    private lateinit var surfaceView: SurfaceView
    private lateinit var cover: FrameLayout
    private lateinit var coverText: TextView
    private lateinit var compose: ComposeView

    private var presenter: TxPresenter? = null

    /** Présentateur en cours de libération (arrêt lancé), pour honorer `surfaceDestroyed`. */
    private var releasing: TxPresenter? = null
    private var surfaceReady = false
    private var surfaceW = 0
    private var surfaceH = 0
    private var calibrationRequested = false
    private var requestedMode: TxCadence.ModeInfo? = null
    private var screenOffReceiver: BroadcastReceiver? = null

    private val pickFile = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        uri?.let { vm.chooseFile(it) }
    }
    private val exportJournal = registerForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        uri?.let { vm.export(vm.ui.value.journal, it, ::toast) }
    }
    private val exportBilan = registerForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        uri?.let { vm.export(vm.ui.value.bilan, it, ::toast) }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
        )
        // Toute la surface de l'écran, encoche comprise : la trame l'évite par ses marges.
        if (Build.VERSION.SDK_INT >= 28) {
            window.attributes = window.attributes.apply {
                layoutInDisplayCutoutMode = if (Build.VERSION.SDK_INT >= 30) {
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
                } else {
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
                }
            }
        }

        val match = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
        surfaceView = SurfaceView(this).apply {
            visibility = View.GONE
            // Tampon 8 bits par canal (le défaut d'une SurfaceView est RGB_565).
            holder.setFormat(PixelFormat.RGBA_8888)
            holder.addCallback(surfaceCallback)
        }
        coverText = TextView(this).apply {
            setTextColor(MUTED)
            textSize = 14f
            gravity = Gravity.CENTER
        }
        cover = FrameLayout(this).apply {
            setBackgroundColor(DARK_COVER)
            visibility = View.GONE
            addView(coverText, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.CENTER))
        }
        compose = ComposeView(this).apply {
            setContent {
                VqBrandTheme {
                    SendScreen(
                        vm = vm,
                        actions = SendActions(
                            pickFile = { pickFile.launch(arrayOf("*/*")) },
                            cancel = { vm.cancelPreparation() },
                            requestStart = { vm.requestStart() },
                            accept = { vm.acceptWarning() },
                            decline = { vm.declineWarning() },
                            exportJournal = { vm.ui.value.journal?.let { exportJournal.launch(it.name) } },
                            exportBilan = { vm.ui.value.bilan?.let { exportBilan.launch(it.name) } },
                            sendAgain = { vm.sendAgain() },
                            reset = { vm.reset() },
                            openAdvanced = {
                                startActivity(Intent(this@SendActivity, HomeActivity::class.java).putExtra(HomeActivity.EXTRA_ADVANCED, true))
                            },
                            back = { onBack() },
                        ),
                    )
                }
            }
        }
        val root = FrameLayout(this)
        root.addView(surfaceView, match)
        root.addView(cover, match)
        root.addView(compose, match)
        setContentView(root)

        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() = onBack()
        })
        lifecycleScope.launch {
            vm.ui.map { it.phase }.distinctUntilChanged().collect { applyPhase(it) }
        }
    }

    override fun onResume() {
        super.onResume()
        if (vm.phase == SendPhase.IDLE || vm.phase == SendPhase.READY) vm.reloadSettings()
    }

    override fun onPause() {
        // Mise en arrière-plan (ou écran éteint, ou multi-fenêtre) : arrêt immédiat.
        stopNow(StopCause.BACKGROUND)
        super.onPause()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (!hasFocus) stopNow(StopCause.FOCUS_LOST)
    }

    override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
        // En plein écran, tout appui arrête l'émission et rien d'autre ne reçoit le geste.
        if (TxFlow.fullScreen(vm.phase)) {
            if (ev.actionMasked == MotionEvent.ACTION_DOWN) stopNow(StopCause.TAP)
            return true
        }
        return super.dispatchTouchEvent(ev)
    }

    override fun onDestroy() {
        stopNow(StopCause.BACKGROUND)
        unregisterScreenOff()
        super.onDestroy()
    }

    private fun onBack() {
        val p = vm.phase
        when {
            TxFlow.fullScreen(p) -> stopNow(StopCause.BACK)
            p == SendPhase.COPYING || p == SendPhase.PREPARING -> vm.cancelPreparation()
            p == SendPhase.WARNING -> vm.declineWarning()
            else -> finish()
        }
    }

    private fun toast(msg: String) = Toast.makeText(this, msg, Toast.LENGTH_LONG).show()

    /** Texte de la vue sombre (français seulement, comme le reste de l'application). */
    @SuppressLint("SetTextI18n")
    private fun setCover(text: String) {
        coverText.text = text
    }

    // --------------------------------------------------------------------- arrêt immédiat

    /** Arrêt de cause [cause] : vue sombre tout de suite, présentation et natif arrêtés, fin hors du fil principal. */
    private fun stopNow(cause: StopCause, detail: String? = null) {
        when (TxFlow.stopAction(vm.phase, cause)) {
            StopAction.STOP_EMISSION -> {
                cover.visibility = View.VISIBLE
                setCover("Émission arrêtée (${cause.label}).\nFin en cours…")
                presenter?.stop()
                vm.beginStop(cause)
                restoreBrightness()
                val p = presenter
                presenter = null
                releasing = p
                calibrationRequested = false
                vm.finishStop(cause, p, detail)
            }
            StopAction.CANCEL_PREPARATION -> vm.cancelPreparation()
            StopAction.IGNORE -> Unit
        }
    }

    private fun restoreBrightness() {
        window.attributes = window.attributes.apply { screenBrightness = WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE }
        window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    }

    // --------------------------------------------------------------------- fenêtre par phase

    private fun applyPhase(p: SendPhase) {
        val w = TxFlow.window(p)
        if (w.keepScreenOn) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        window.attributes = window.attributes.apply {
            screenBrightness = if (w.brightnessMax) WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_FULL else WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE
        }
        requestedOrientation = if (w.landscape) ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE else ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        val ctl = WindowCompat.getInsetsController(window, window.decorView)
        if (w.immersive) {
            ctl.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            ctl.hide(WindowInsetsCompat.Type.systemBars())
        } else {
            ctl.show(WindowInsetsCompat.Type.systemBars())
        }
        surfaceView.visibility = if (w.surface) View.VISIBLE else View.GONE
        compose.visibility = if (TxFlow.fullScreen(p)) View.GONE else View.VISIBLE
        when (p) {
            SendPhase.CALIBRATING -> {
                cover.visibility = View.VISIBLE
                orientationDeadline()
                setCover("Mesure de la cadence de l'écran…\nUn appui arrête.")
                registerScreenOff()
                requestMode()
                maybeCalibrate()
            }
            SendPhase.STARTING -> {
                cover.visibility = View.VISIBLE
                setCover("Préparation de la trame…\nUn appui arrête.")
            }
            // La vue sombre reste jusqu'au premier état prêt (TxPresenter.Listener.onEmitStarted).
            // L'émission ne commence que si la fenêtre a le focus (rien par-dessus).
            SendPhase.EMITTING -> if (!hasWindowFocus()) stopNow(StopCause.FOCUS_LOST)
            SendPhase.STOPPING -> Unit
            else -> {
                cover.visibility = View.GONE
                unregisterScreenOff()
                // Défense : aucun présentateur ne survit hors du plein écran.
                presenter?.let { p ->
                    presenter = null
                    p.stop()
                    Thread({ p.release() }, "vq-tx-release").start()
                }
                releasing = null
                calibrationRequested = false
                // Plus de préférence de mode d'affichage hors émission.
                if (window.attributes.preferredDisplayModeId != 0) {
                    window.attributes = window.attributes.apply { preferredDisplayModeId = 0 }
                }
            }
        }
    }

    private fun displayCompat(): Display? =
        if (Build.VERSION.SDK_INT >= 30) display else @Suppress("DEPRECATION") windowManager.defaultDisplay

    private fun Display.Mode.info() = TxCadence.ModeInfo(modeId, physicalWidth, physicalHeight, refreshRate)

    /** Demande le mode de même résolution à la fréquence la plus haute (relu après la mesure). */
    private fun requestMode() {
        val d = displayCompat() ?: return
        val pick = TxCadence.pickMode(d.supportedModes.map { it.info() }, d.mode.info())
        requestedMode = pick
        window.attributes = window.attributes.apply { preferredDisplayModeId = pick.id }
    }

    private fun registerScreenOff() {
        if (screenOffReceiver != null) return
        val r = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) {
                if (intent.action == Intent.ACTION_SCREEN_OFF) stopNow(StopCause.SCREEN_OFF)
            }
        }
        ContextCompat.registerReceiver(this, r, IntentFilter(Intent.ACTION_SCREEN_OFF), ContextCompat.RECEIVER_NOT_EXPORTED)
        screenOffReceiver = r
    }

    private fun unregisterScreenOff() {
        screenOffReceiver?.let { runCatching { unregisterReceiver(it) } }
        screenOffReceiver = null
    }

    // --------------------------------------------------------------------- surface et mesure

    private val surfaceCallback = object : SurfaceHolder.Callback {
        override fun surfaceCreated(holder: SurfaceHolder) {
            surfaceReady = true
        }

        override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
            surfaceW = width
            surfaceH = height
            maybeCalibrate()
        }

        override fun surfaceDestroyed(holder: SurfaceHolder) {
            surfaceReady = false
            presenter?.surfaceGone()
            releasing?.surfaceGone()
            stopNow(StopCause.SURFACE_LOST)
        }
    }

    /**
     * Garde-fou : si la surface n'est pas passée en paysage après [ORIENTATION_TIMEOUT_MS] (par
     * exemple un grand écran sous Android 16, qui ignore l'orientation demandée), arrêt explicite.
     */
    private fun orientationDeadline() {
        main.postDelayed({
            if (vm.phase == SendPhase.CALIBRATING && !calibrationRequested) {
                stopNow(StopCause.ERROR, "l'écran n'est pas passé en paysage (surface ${surfaceW}×${surfaceH}) : émission impossible ici")
            }
        }, ORIENTATION_TIMEOUT_MS)
    }

    /** Lance la mesure quand la surface est en paysage, après un temps de bascule du mode. */
    private fun maybeCalibrate() {
        if (vm.phase != SendPhase.CALIBRATING || !surfaceReady || calibrationRequested) return
        if (surfaceW <= surfaceH) return // l'orientation paysage n'est pas encore appliquée
        calibrationRequested = true
        main.postDelayed({
            if (vm.phase != SendPhase.CALIBRATING || !surfaceReady) return@postDelayed
            val hz = requestedMode?.hz ?: displayCompat()?.mode?.refreshRate ?: 60f
            if (Build.VERSION.SDK_INT >= 30) {
                runCatching { surfaceView.holder.surface.setFrameRate(hz, Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE) }
            }
            presenter = TxPresenter(surfaceView.holder, presenterListener).also { it.calibrate(CALIBRATION_FRAMES) }
        }, MODE_SETTLE_MS)
    }

    private val presenterListener = object : TxPresenter.Listener {
        override fun onCalibrated(frameTimesNs: LongArray) {
            main.post { onCalibrated(frameTimesNs) }
        }

        override fun onEmitStarted() {
            // La surface est noire jusqu'au premier état (rafraîchissement suivant).
            main.post { if (vm.phase == SendPhase.EMITTING) cover.visibility = View.GONE }
        }

        override fun onEnded(cause: StopCause, detail: String?) {
            main.post { stopNow(cause, detail) }
        }
    }

    private fun onCalibrated(times: LongArray) {
        if (vm.phase != SendPhase.CALIBRATING) return
        val m = TxCadence.measure(times.toList())
            ?: return stopNow(StopCause.ERROR, "cadence non mesurable (${times.size} instants de synchronisation verticale)")
        val d = displayCompat() ?: return stopNow(StopCause.ERROR, "écran introuvable")
        val mode = d.mode
        val exact = TxFrame.pixelsExact(surfaceW, surfaceH, mode.physicalWidth, mode.physicalHeight)
        val settings = vm.ui.value.settings
        if (!exact && !settings.allowScaled) {
            return stopNow(
                StopCause.ERROR,
                "surface ${surfaceW}×${surfaceH} différente du mode d'affichage ${mode.physicalWidth}×${mode.physicalHeight} : " +
                    "la trame serait mise à l'échelle par le système. Régler la résolution d'écran au maximum " +
                    "(Paramètres, Affichage, Résolution de l'écran) ou l'accepter en mode avancé (essais seulement).",
            )
        }
        // Résolution réduite (par exemple FHD+ sur un écran WQHD+) : si le système l'expose comme un
        // mode plus petit, le panneau agrandit l'image et les pixels ne sont plus exacts sur la dalle.
        val larger = TxFrame.largerMode(
            mode.physicalWidth,
            mode.physicalHeight,
            d.supportedModes.map { it.physicalWidth to it.physicalHeight },
        )
        if (larger != null && !settings.allowScaled) {
            return stopNow(
                StopCause.ERROR,
                "résolution d'écran réduite : mode ${mode.physicalWidth}×${mode.physicalHeight}, alors que l'écran " +
                    "offre ${larger.first}×${larger.second} ; l'image serait agrandie par l'écran. Régler la " +
                    "résolution au maximum (Paramètres, Affichage, Résolution de l'écran) ou l'accepter en mode " +
                    "avancé (essais seulement).",
            )
        }
        val insets = surfaceView.rootWindowInsets
        val cutout = if (Build.VERSION.SDK_INT >= 28) {
            insets?.displayCutout?.let { TxFrame.Insets(it.safeInsetLeft, it.safeInsetTop, it.safeInsetRight, it.safeInsetBottom) }
        } else {
            null
        } ?: TxFrame.Insets()
        val radius = if (Build.VERSION.SDK_INT >= 31 && insets != null) {
            listOf(RoundedCorner.POSITION_TOP_LEFT, RoundedCorner.POSITION_TOP_RIGHT, RoundedCorner.POSITION_BOTTOM_LEFT, RoundedCorner.POSITION_BOTTOM_RIGHT)
                .maxOf { insets.getRoundedCorner(it)?.radius ?: 0 }
        } else {
            0
        }
        val rect = TxFrame.frameRect(surfaceW, surfaceH, cutout, radius, settings.marginPx)
            ?: return stopNow(StopCause.ERROR, "surface ${surfaceW}×${surfaceH} trop petite pour les marges")
        val label = "${Build.MANUFACTURER} ${Build.MODEL} ; mode ${mode.physicalWidth}×${mode.physicalHeight} à " +
            "${mode.refreshRate} Hz (n° ${mode.modeId}, demandé n° ${requestedMode?.id}) ; surface ${surfaceW}×${surfaceH}" +
            (if (exact) " (pixels exacts)" else " (MISE À L'ÉCHELLE par le système)") +
            (larger?.let { " ; RÉSOLUTION RÉDUITE (écran ${it.first}×${it.second})" } ?: "") +
            " ; trame ${rect.width}×${rect.height} en (${rect.left}, ${rect.top}) ; coins $radius px ; encoche " +
            "${cutout.left}/${cutout.top}/${cutout.right}/${cutout.bottom} px"
        // Un écart entre cadence mesurée et mode relu est écrit par le cœur dans les avertissements
        // du journal et du bilan (aucun message par-dessus la trame).
        val modeHz = mode.refreshRate.toDouble()
        vm.startEmission(
            ScreenInfo(rect, m.hz, modeHz, label),
            m,
            onStarted = { r, hz -> presenter?.emit(vm.handle, r, hz) },
            onFailed = { msg -> stopNow(StopCause.ERROR, msg) },
        )
    }

    companion object {
        /** Rafraîchissements mesurés avant l'émission (~1 s à 120 Hz, 2 s à 60 Hz). */
        const val CALIBRATION_FRAMES = 121

        /** Attente de la bascule du mode d'affichage avant la mesure (ms). */
        const val MODE_SETTLE_MS = 500L

        /** Délai maximal de passage en paysage (ms). */
        const val ORIENTATION_TIMEOUT_MS = 5_000L

        /** Image fixe sombre de l'arrêt (Deep Space de la charte). */
        const val DARK_COVER = 0xFF071827.toInt()
        const val MUTED = 0xFFA6BBD0.toInt()
    }
}
