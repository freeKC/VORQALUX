package com.vorqalux.receiver.tx

import android.annotation.SuppressLint
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ActivityInfo
import android.content.res.Configuration
import android.graphics.PixelFormat
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.TypedValue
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
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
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
import androidx.core.view.ViewCompat
import androidx.core.view.isVisible
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.lifecycleScope
import com.vorqalux.receiver.start.HomeActivity
import com.vorqalux.receiver.start.PlainText
import com.vorqalux.receiver.start.VqBrandTheme
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.math.roundToInt

/**
 * Écran « Envoyer » : choix du fichier (sélecteur du système, sans permission de stockage),
 * préparation, trame prévue, avertissement de scintillement, puis émission.
 *
 * Écran d'émission (phases [TxFlow.emissionScreen]), par défaut SOUS L'HABILLAGE de
 * l'application : barre d'application native (rail sur le côté de l'encoche en paysage, barre en
 * haut en portrait) avec le bouton « Arrêter » toujours visible, barre de navigation du système
 * laissée en place, barre d'état masquée ; la trame occupe une ZONE de taille FIXE, calculée UNE
 * fois au démarrage à partir de la surface réelle (pixels physiques : barres visibles, encoche,
 * coins arrondis, barre d'application, marge ; [TxZone]) ; dans cette zone, la trame (dimensions,
 * origine, module, programme) est décidée par la règle partagée de la façade, côté natif, puis
 * dessinée au pixel physique exact, le reste sombre. En mode avancé, « plein écran sans
 * habillage » (barres masquées, pas de barre d'application) passe par la même règle.
 *
 * Orientation verrouillée (paysage par défaut, portrait en mode avancé), mode d'affichage
 * demandé (même résolution, fréquence la plus haute) puis relu, cadence MESURÉE sur ~1 s de
 * synchronisations verticales, luminosité de la fenêtre au maximum (rendue à l'arrêt), écran
 * maintenu allumé, fenêtre étendue sous l'encoche (la zone l'évite). Pas de redimensionnement en
 * cours d'émission : un changement de taille, d'orientation ou le passage en multi-fenêtre une
 * fois la zone figée ARRÊTE l'émission avec un message.
 *
 * ARRÊT IMMÉDIAT : le bouton « Arrêter » de la barre, un appui n'importe où, la touche retour, la
 * mise en arrière-plan, la perte du focus, l'extinction de l'écran, la destruction de la surface
 * ou un changement de configuration déclenchent [stopNow] dès le contact : vue sombre par-dessus
 * la surface (image fixe), arrêt de la présentation, `VorqaluxSender.halt` (immédiat), puis, hors du
 * fil principal, fin des fils natifs, bilan et fermeture de l'émetteur.
 *
 * PARCOURS SIMPLE (défaut, « Envoyer » de l'accueil, ou partage reçu par [ShareActivity]) :
 * réglages par défaut, choix du fichier ouvert tout de suite (ou fichier du partage),
 * préparation, puis « zéro appui » (DÉCISION DU PROPRIÉTAIRE du 2026-12-13, [ZeroTap]) :
 * avertissement de scintillement validé une seule fois par appareil, ensuite compte à rebours de
 * 2 s (« L'écran va scintiller », « Annuler ») qui ne tourne qu'au premier plan, avec le focus,
 * écran allumé et déverrouillé, puis émission ; aucune carte technique (barre : « Envoi », nom
 * du fichier, temps écoulé, durée estimée, « Arrêter »), le détail derrière « Détails »
 * ([SimpleSendScreen]). L'écran technique (trame prévue, mode avancé, bilan) s'ouvre avec
 * [EXTRA_EXPERT] depuis les Outils experts. Les règles d'arrêt sont les mêmes dans les deux cas.
 *
 * NOT RUN sur appareil : écran compilé, jamais exécuté dans le lot.
 */
class SendActivity : ComponentActivity() {
    private val vm: SendViewModel by viewModels()
    private val main = Handler(Looper.getMainLooper())

    private lateinit var root: FrameLayout
    private lateinit var surfaceView: SurfaceView
    private lateinit var cover: FrameLayout
    private lateinit var coverText: TextView
    private lateinit var appBar: LinearLayout
    private lateinit var stopButton: Button
    private lateinit var barText: TextView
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

    /** Parcours simple (pas d'[EXTRA_EXPERT]). */
    private var simple = true

    /** Écran ouvert par un partage reçu ([ShareActivity]) : « Terminer » ramène à l'application d'origine. */
    private var fromShare = false

    /** Partage reçu pendant une préparation ou un compte à rebours, en attente de réponse. */
    private var pendingShare: Intent? = null

    /** Réponse « Envoyer ce fichier » donnée : le partage en attente part dès le retour au choix du fichier. */
    private var pendingShareAccepted = false

    /** Compte à rebours du démarrage seul (parcours simple, accord déjà donné). */
    private val countdown = Countdown()

    private val countdownTick = object : Runnable {
        override fun run() {
            when (val st = countdown.tick(android.os.SystemClock.elapsedRealtime(), autoStartGateOpen())) {
                is Countdown.State.Running -> {
                    vm.setCountdown(st.secondsLeft)
                    main.postDelayed(this, COUNTDOWN_TICK_MS)
                }
                Countdown.State.Done -> {
                    countdown.reset()
                    vm.acceptWarning()
                }
                Countdown.State.Cancelled -> {
                    countdown.reset()
                    vm.interruptAuto()
                }
                Countdown.State.Idle -> Unit
            }
        }
    }

    /** Début de l'émission visible (horloge monotone, ms) pour le temps écoulé du parcours simple. */
    private var emitStartMs = 0L

    /** Temps écoulé dans la barre du parcours simple, une fois par seconde pendant l'émission. */
    private val elapsedTick = object : Runnable {
        override fun run() {
            if (vm.phase != SendPhase.EMITTING) return
            val s = (android.os.SystemClock.elapsedRealtime() - emitStartMs) / 1000
            setBarText(SimpleSendBar.lines(vm.ui.value.fileName, s, SimpleSendBar.estimateSeconds(vm.ui.value)))
            main.postDelayed(this, 1_000)
        }
    }

    /** Taille de la surface quand la zone a été figée (null : pas encore). */
    private var frozenSize: Pair<Int, Int>? = null

    /**
     * Entrées de la disposition figées avec la zone (barres visibles, encoche, rotation de
     * l'écran) : un changement ensuite arrête l'émission.
     */
    private data class FrozenInputs(val bars: TxFrame.Insets, val cutout: TxFrame.Insets, val rotation: Int)

    private var frozenInputs: FrozenInputs? = null

    /** Garde-fou d'orientation (annulé à chaque nouvelle émission et en sortie d'émission). */
    private val orientationCheck = Runnable {
        if (vm.phase == SendPhase.CALIBRATING && !calibrationRequested) {
            val o = if (vm.ui.value.settings.portrait) "portrait" else "paysage"
            stopNow(StopCause.ERROR, "l'écran n'est pas passé en $o (surface ${surfaceW}×${surfaceH}) : émission impossible ici")
        }
    }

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
        // Langue de l'interface : celle du système, relue à chaque création (changement de langue compris).
        PlainText.followSystem()
        simple = intent?.getBooleanExtra(EXTRA_EXPERT, false) != true
        fromShare = intent?.getBooleanExtra(EXTRA_SHARE, false) == true
        // Un partage ouvre toujours le parcours simple.
        if (fromShare) simple = true
        vm.configure(simple)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
        )
        // Toute la surface de l'écran, encoche comprise : la zone de la trame l'évite.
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
        stopButton = newStopButton()
        barText = TextView(this).apply {
            setTextColor(MUTED)
            textSize = 10f
            gravity = Gravity.CENTER
        }
        appBar = LinearLayout(this).apply {
            setBackgroundColor(BAR_BG)
            gravity = Gravity.CENTER
            visibility = View.GONE
            addView(stopButton)
            addView(barText)
        }
        val actions = SendActions(
            pickFile = { pickFile.launch(arrayOf("*/*")) },
            cancel = { vm.cancelPreparation() },
            requestStart = { vm.requestStart() },
            accept = { vm.acceptWarning() },
            // Parcours simple : « Annuler » de l'écran de sécurité revient au choix du fichier (sinon
            // le fichier prêt relancerait aussitôt l'écran de sécurité).
            // Parcours simple : « Annuler » de l'écran de sécurité ou du compte à rebours revient au
            // choix du fichier (ou à l'application qui partageait), sans émettre.
            decline = {
                if (simple) {
                    cancelCountdown(interrupt = false)
                    vm.reset()
                    if (fromShare) finish()
                } else {
                    vm.declineWarning()
                }
            },
            exportJournal = { vm.ui.value.journal?.let { exportJournal.launch(it.name) } },
            exportBilan = { vm.ui.value.bilan?.let { exportBilan.launch(it.name) } },
            sendAgain = { vm.sendAgain() },
            reset = { vm.reset() },
            openAdvanced = {
                startActivity(Intent(this@SendActivity, HomeActivity::class.java).putExtra(HomeActivity.EXTRA_ADVANCED, true))
            },
            back = { onBack() },
            finish = {
                vm.reset()
                finish()
            },
            recheck = {
                vm.clearMessage()
                refreshPreview()
            },
            acceptConsent = {
                vm.giveConsent()
                vm.acceptWarning()
            },
            answerShare = { yes -> answerShare(yes) },
        )
        compose = ComposeView(this).apply {
            setContent {
                VqBrandTheme {
                    if (simple) SimpleSendScreen(vm = vm, actions = actions) else SendScreen(vm = vm, actions = actions)
                }
            }
        }
        root = FrameLayout(this)
        root.addView(surfaceView, match)
        root.addView(cover, match)
        root.addView(appBar, FrameLayout.LayoutParams(0, 0))
        root.addView(compose, match)
        setContentView(root)

        // Barres du système ou encoche changées : barre d'application replacée tant que la zone
        // n'est pas figée ; hors émission, trame prévue recalculée.
        ViewCompat.setOnApplyWindowInsetsListener(root) { _, insets ->
            main.post { onLayoutInputsChanged() }
            insets
        }
        root.addOnLayoutChangeListener { _, l, t, r, b, ol, ot, or, ob ->
            if (r - l != or - ol || b - t != ob - ot) main.post { onLayoutInputsChanged() }
        }

        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() = onBack()
        })
        lifecycleScope.launch {
            vm.ui.map { it.phase }.distinctUntilChanged().collect { applyPhase(it) }
        }
        lifecycleScope.launch {
            vm.ui.map { it.settings }.distinctUntilChanged().collect { refreshPreview() }
        }
        // Parcours simple : le fichier du partage, sinon le sélecteur du système tout de suite (une fois).
        if (savedInstanceState == null && vm.phase == SendPhase.IDLE && vm.ui.value.libError == null) {
            if (fromShare) takeShare(intent) else if (simple) pickFile.launch(arrayOf("*/*"))
        }
        // Partage accepté pendant une préparation : il part au retour au choix du fichier.
        lifecycleScope.launch {
            vm.ui.map { it.phase }.distinctUntilChanged().collect { p ->
                if (!pendingShareAccepted) return@collect
                when (p) {
                    SendPhase.IDLE -> {
                        val i = pendingShare
                        pendingShare = null
                        pendingShareAccepted = false
                        if (i != null) takeShare(i)
                    }
                    SendPhase.READY, SendPhase.WARNING, SendPhase.DONE, SendPhase.FAILED -> vm.reset()
                    else -> Unit
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        // Avec le mode de lancement standard, chaque partage ouvre un NOUVEL écran Envoyer (dans la
        // tâche de l'application qui partage) : cette branche ne sert que si le système remet
        // l'intention à un écran existant. Un écran technique n'accepte pas de partage (il ne
        // bascule jamais en parcours simple, dont le compte à rebours n'y serait pas visible).
        if (intent.getBooleanExtra(EXTRA_SHARE, false) && simple) {
            setIntent(intent)
            fromShare = true
            when (ShareFlow.whileBusy(vm.phase)) {
                ShareFlow.WhileBusy.START -> {
                    vm.reset()
                    takeShare(intent)
                }
                // Rien n'est interrompu sans réponse : « Une émission est en cours. Arrêter et
                // envoyer ce fichier ? » (une émission en cours, elle, s'est déjà arrêtée au
                // passage en arrière-plan qui précède la remise de l'intention).
                ShareFlow.WhileBusy.ASK -> {
                    cancelCountdown(interrupt = true)
                    pendingShare = intent
                    vm.setShareQuestion(true)
                }
            }
        }
    }

    /** Partage reçu : fichier (URI avec permission de lecture), texte, ou refus en langage courant. */
    private fun takeShare(i: Intent) {
        val refusal = i.getStringExtra(EXTRA_SHARE_REFUSAL)
        val text = i.getStringExtra(EXTRA_SHARE_TEXT)
        val uri = if (Build.VERSION.SDK_INT >= 33) {
            i.getParcelableExtra(EXTRA_SHARE_URI, android.net.Uri::class.java)
        } else {
            @Suppress("DEPRECATION")
            i.getParcelableExtra(EXTRA_SHARE_URI) as? android.net.Uri
        }
        when {
            refusal != null -> vm.failShare(refusal)
            uri != null -> vm.chooseFile(uri, shared = true)
            text != null -> vm.chooseText(i.getStringExtra(EXTRA_SHARE_NAME) ?: ShareFlow.DEFAULT_TEXT_NAME, text)
            else -> vm.failShare(ShareFlow.REFUSED_EMPTY)
        }
    }

    private fun answerShare(yes: Boolean) {
        vm.setShareQuestion(false)
        if (!yes) {
            pendingShare = null
            return
        }
        pendingShareAccepted = true
        val p = vm.phase
        when {
            TxFlow.emissionScreen(p) -> stopNow(StopCause.STOP_BUTTON)
            p == SendPhase.COPYING || p == SendPhase.PREPARING -> vm.cancelPreparation()
            p == SendPhase.IDLE -> {
                val i = pendingShare
                pendingShare = null
                pendingShareAccepted = false
                if (i != null) takeShare(i)
            }
            else -> vm.reset()
        }
    }

    // --------------------------------------------------------------------- démarrage seul

    /** Premier plan, focus de la fenêtre, écran allumé et déverrouillé. */
    private fun autoStartGateOpen(): Boolean {
        val pm = getSystemService(android.os.PowerManager::class.java)
        val km = getSystemService(android.app.KeyguardManager::class.java)
        return ZeroTap.gateOpen(
            resumed = lifecycle.currentState.isAtLeast(androidx.lifecycle.Lifecycle.State.RESUMED),
            hasFocus = hasWindowFocus(),
            interactive = pm?.isInteractive == true,
            keyguardLocked = km?.isKeyguardLocked != false,
        )
    }

    /** Lance le compte à rebours si tout est réuni (sinon il attend le focus ou la reprise). */
    private fun maybeStartCountdown() {
        val u = vm.ui.value
        if (!simple || u.phase != SendPhase.WARNING || u.shareQuestion) return
        if (ZeroTap.step(u.consent, u.autoInterrupted) != ZeroTap.Step.COUNTDOWN) return
        if (countdown.running || !autoStartGateOpen()) return
        countdown.reset()
        val st = countdown.start(android.os.SystemClock.elapsedRealtime())
        if (st is Countdown.State.Running) vm.setCountdown(st.secondsLeft)
        main.removeCallbacks(countdownTick)
        main.postDelayed(countdownTick, COUNTDOWN_TICK_MS)
    }

    /** Arrête le compte à rebours ; [interrupt] : plus de démarrage seul pour ce fichier. */
    private fun cancelCountdown(interrupt: Boolean) {
        main.removeCallbacks(countdownTick)
        if (countdown.running) {
            countdown.cancel()
            countdown.reset()
            if (interrupt) vm.interruptAuto() else vm.setCountdown(null)
        }
    }

    override fun onResume() {
        super.onResume()
        if (vm.phase == SendPhase.IDLE || vm.phase == SendPhase.READY) vm.reloadSettings()
        vm.refreshConsent()
        refreshPreview()
        maybeStartCountdown()
    }

    override fun onPause() {
        // Compte à rebours : jamais en arrière-plan ; au retour, démarrage à la main.
        cancelCountdown(interrupt = true)
        // Mise en arrière-plan (ou écran éteint, ou multi-fenêtre) : arrêt immédiat.
        stopNow(if (isChangingConfigurations) StopCause.CONFIG_CHANGED else StopCause.BACKGROUND)
        super.onPause()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) maybeStartCountdown() else cancelCountdown(interrupt = true)
        if (!hasFocus) stopNow(StopCause.FOCUS_LOST)
    }

    override fun onMultiWindowModeChanged(isInMultiWindowMode: Boolean, newConfig: Configuration) {
        super.onMultiWindowModeChanged(isInMultiWindowMode, newConfig)
        if (TxFlow.multiWindowAction(vm.phase, isInMultiWindowMode) == StopAction.STOP_EMISSION) {
            stopNow(StopCause.CONFIG_CHANGED, CONFIG_MESSAGE)
        }
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        // Orientation verrouillée : un passage à l'autre orientation une fois la zone figée arrête.
        val portrait = vm.ui.value.settings.portrait
        val wanted = if (portrait) Configuration.ORIENTATION_PORTRAIT else Configuration.ORIENTATION_LANDSCAPE
        if (frozenSize != null && TxFlow.emissionScreen(vm.phase) && newConfig.orientation != wanted) {
            stopNow(StopCause.CONFIG_CHANGED, CONFIG_MESSAGE)
        }
    }

    override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
        // Sur l'écran d'émission, tout contact arrête l'émission (bouton « Arrêter » de la barre
        // ou trame) et rien d'autre ne reçoit le geste.
        if (TxFlow.emissionScreen(vm.phase)) {
            if (ev.actionMasked == MotionEvent.ACTION_DOWN) {
                // Rectangle du bouton relevé au moment même de l'appui (jamais périmé).
                val button = if (appBar.isVisible && stopButton.width > 0) rectInWindow(stopButton) else null
                stopNow(TxFlow.touchCause(ev.x, ev.y, button))
            }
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
            TxFlow.emissionScreen(p) -> stopNow(StopCause.BACK)
            p == SendPhase.COPYING || p == SendPhase.PREPARING -> vm.cancelPreparation()
            p == SendPhase.WARNING -> if (simple) {
                cancelCountdown(interrupt = false)
                vm.reset()
                if (fromShare) finish()
            } else {
                vm.declineWarning()
            }
            else -> finish()
        }
    }

    private fun toast(msg: String) = Toast.makeText(this, msg, Toast.LENGTH_LONG).show()

    private fun dp(v: Int): Int = (v * resources.displayMetrics.density).roundToInt()

    private fun rectInWindow(v: View): TxFrame.Rect {
        val xy = IntArray(2)
        v.getLocationInWindow(xy)
        return TxFrame.Rect(xy[0], xy[1], v.width, v.height)
    }

    /** Bouton « Arrêter » de la barre d'application, dans la langue de l'interface ([PlainText]). */
    @SuppressLint("SetTextI18n")
    private fun newStopButton(): Button = Button(this).apply {
        text = PlainText.STOP
        isAllCaps = false
        // Texte ajusté à la place disponible (rail étroit, grande police du système).
        setAutoSizeTextTypeUniformWithConfiguration(9, 15, 1, TypedValue.COMPLEX_UNIT_SP)
        maxLines = 1
        setPadding(dp(4), dp(4), dp(4), dp(4))
        setTextColor(android.graphics.Color.WHITE)
        setBackgroundColor(STOP_RED)
        minWidth = 0
        minimumWidth = 0
        minHeight = dp(48)
        minimumHeight = dp(48)
        contentDescription = PlainText.TX_STOP_DESCRIPTION
        // Le toucher est déjà traité dès le contact (dispatchTouchEvent) ; ce rappel sert aux
        // services d'accessibilité (activation sans toucher).
        setOnClickListener { stopNow(StopCause.STOP_BUTTON) }
    }

    /**
     * Texte de la barre d'application (parcours simple : [SimpleSendBar], dans la langue de
     * l'interface ; écran technique : français) : une ligne par élément dans le rail,
     * une seule ligne dans la barre du haut.
     */
    @SuppressLint("SetTextI18n")
    private fun setBarText(lines: List<String>) {
        barText.text = if (appBar.orientation == LinearLayout.VERTICAL) lines.joinToString("\n") else lines.joinToString(" · ")
    }

    /** Texte de la vue sombre (parcours simple : [SimpleSendCover], dans la langue de l'interface ; écran technique : français). */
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
                main.removeCallbacks(elapsedTick)
                setCover(if (simple) SimpleSendCover.stopping() else "Émission arrêtée (${cause.label}).\nFin en cours…")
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
        val s = vm.ui.value.settings
        val w = TxFlow.window(p, dressed = !s.fullScreen, portrait = s.portrait)
        if (w.keepScreenOn) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        window.attributes = window.attributes.apply {
            screenBrightness = if (w.brightnessMax) WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_FULL else WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE
        }
        requestedOrientation = when (w.orientation) {
            TxOrientation.LANDSCAPE -> ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE
            TxOrientation.PORTRAIT -> ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
            null -> ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        }
        val ctl = WindowCompat.getInsetsController(window, window.decorView)
        ctl.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        if (w.hideStatusBar) ctl.hide(WindowInsetsCompat.Type.statusBars()) else ctl.show(WindowInsetsCompat.Type.statusBars())
        if (w.hideNavigationBar) ctl.hide(WindowInsetsCompat.Type.navigationBars()) else ctl.show(WindowInsetsCompat.Type.navigationBars())
        surfaceView.visibility = if (w.surface) View.VISIBLE else View.GONE
        appBar.visibility = if (w.appBar) View.VISIBLE else View.GONE
        compose.visibility = if (TxFlow.emissionScreen(p)) View.GONE else View.VISIBLE
        when (p) {
            SendPhase.CALIBRATING -> {
                cover.visibility = View.VISIBLE
                frozenSize = null
                frozenInputs = null
                // Barre placée d'abord : son orientation décide de la forme du texte.
                placeBar()
                setBarText(if (simple) SimpleSendBar.lines(vm.ui.value.fileName, 0) else listOf("Émission", "en préparation"))
                orientationDeadline()
                setCover(
                    if (simple) {
                        SimpleSendCover.preparing()
                    } else {
                        "Mesure de la cadence de l'écran…\n" + if (w.appBar) "« Arrêter » ou un appui arrête." else "Un appui arrête."
                    },
                )
                registerScreenOff()
                requestMode()
                maybeCalibrate()
            }
            SendPhase.STARTING -> {
                cover.visibility = View.VISIBLE
                setCover(
                    if (simple) {
                        SimpleSendCover.preparing()
                    } else {
                        "Préparation de la trame…\n" + if (w.appBar) "« Arrêter » ou un appui arrête." else "Un appui arrête."
                    },
                )
            }
            // La vue sombre reste jusqu'au premier état prêt (TxPresenter.Listener.onEmitStarted).
            // L'émission ne commence que si la fenêtre a le focus (rien par-dessus).
            SendPhase.EMITTING -> if (!hasWindowFocus()) stopNow(StopCause.FOCUS_LOST)
            SendPhase.STOPPING -> Unit
            else -> {
                // Parcours simple : compte à rebours (accord déjà donné) en WARNING seulement.
                if (p != SendPhase.WARNING) cancelCountdown(interrupt = false)
                cover.visibility = View.GONE
                main.removeCallbacks(elapsedTick)
                unregisterScreenOff()
                frozenSize = null
                frozenInputs = null
                main.removeCallbacks(orientationCheck)
                // Prochaine émission : la surface sera recréée, sa taille relue.
                surfaceW = 0
                surfaceH = 0
                // Défense : aucun présentateur ne survit hors de l'écran d'émission.
                presenter?.let { pr ->
                    presenter = null
                    pr.stop()
                    Thread({ pr.release() }, "vq-tx-release").start()
                }
                releasing = null
                calibrationRequested = false
                // Plus de préférence de mode d'affichage hors émission.
                if (window.attributes.preferredDisplayModeId != 0) {
                    window.attributes = window.attributes.apply { preferredDisplayModeId = 0 }
                }
                refreshPreview()
                if (p == SendPhase.WARNING) maybeStartCountdown()
            }
        }
    }

    /** Barres du système, encoche ou taille changées : barre replacée (zone non figée) ou trame prévue recalculée. */
    private fun onLayoutInputsChanged() {
        if (TxFlow.emissionScreen(vm.phase)) {
            if (frozenSize == null) {
                placeBar()
            } else if (TxFlow.frozenChangeAction(vm.phase, frozenInputs, currentInputs()) == StopAction.STOP_EMISSION) {
                stopNow(StopCause.CONFIG_CHANGED, "$CONFIG_MESSAGE (barres du système, encoche ou rotation de l'écran changées)")
            }
        } else {
            refreshPreview()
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

    // --------------------------------------------------------------------- disposition

    /** Entrées de la disposition relues de la fenêtre : barres VISIBLES, encoche, coins. */
    private data class SystemInsets(val bars: TxFrame.Insets, val navigation: TxFrame.Insets, val cutout: TxFrame.Insets, val cornerRadius: Int)

    private fun systemInsets(): SystemInsets? {
        val insets = ViewCompat.getRootWindowInsets(root) ?: return null
        val b = insets.getInsets(WindowInsetsCompat.Type.systemBars())
        val n = insets.getInsetsIgnoringVisibility(WindowInsetsCompat.Type.navigationBars())
        val cutout = insets.displayCutout?.let { TxFrame.Insets(it.safeInsetLeft, it.safeInsetTop, it.safeInsetRight, it.safeInsetBottom) } ?: TxFrame.Insets()
        val platform = root.rootWindowInsets
        val radius = if (Build.VERSION.SDK_INT >= 31 && platform != null) {
            listOf(RoundedCorner.POSITION_TOP_LEFT, RoundedCorner.POSITION_TOP_RIGHT, RoundedCorner.POSITION_BOTTOM_LEFT, RoundedCorner.POSITION_BOTTOM_RIGHT)
                .maxOf { platform.getRoundedCorner(it)?.radius ?: 0 }
        } else {
            0
        }
        return SystemInsets(TxFrame.Insets(b.left, b.top, b.right, b.bottom), TxFrame.Insets(n.left, n.top, n.right, n.bottom), cutout, radius)
    }

    /** Entrées de la disposition du moment (null si illisibles : rien n'est conclu). */
    private fun currentInputs(): FrozenInputs? {
        val sys = systemInsets() ?: return null
        return FrozenInputs(sys.bars, sys.cutout, displayCompat()?.rotation ?: -1)
    }

    private fun barPx(bar: TxZone.Bar): Int = when (bar) {
        TxZone.Bar.NONE -> 0
        TxZone.Bar.SIDE -> dp(BAR_SIDE_DP)
        TxZone.Bar.TOP -> dp(BAR_TOP_DP)
    }

    /** Disposition de la surface actuelle (barres visibles, encoche, coins, barre d'application, marge). */
    private fun currentLayout(sys: SystemInsets, w: Int, h: Int): TxZone.Layout? {
        val s = vm.ui.value.settings
        val bar = TxZone.barFor(!s.fullScreen, s.portrait)
        return TxZone.layout(w, h, sys.bars, sys.cutout, sys.cornerRadius, bar, barPx(bar), s.marginPx)
    }

    /** Place la barre d'application d'après la disposition actuelle (contenu écarté de l'encoche et des barres). */
    private fun placeBar(): TxZone.Layout? {
        val sys = systemInsets() ?: return null
        // Tant que la surface n'a pas de taille (création, bascule), la fenêtre en tient lieu :
        // la surface couvre la fenêtre entière ; la zone n'est figée que d'après la surface.
        val w = if (surfaceW > 0) surfaceW else root.width
        val h = if (surfaceH > 0) surfaceH else root.height
        if (w <= 0 || h <= 0) return null
        val layout = currentLayout(sys, w, h) ?: return null
        val r = layout.bar ?: return layout
        val side = r.height > r.width
        appBar.orientation = if (side) LinearLayout.VERTICAL else LinearLayout.HORIZONTAL
        if (side) {
            stopButton.layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(56))
            barText.layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply {
                topMargin = dp(8)
            }
            // Parcours simple : Envoi, nom, temps écoulé, durée estimée (jusqu'à 10 lignes étroites).
            barText.maxLines = if (simple) 10 else 6
        } else {
            stopButton.layoutParams = LinearLayout.LayoutParams(dp(112), LinearLayout.LayoutParams.MATCH_PARENT)
            barText.layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply {
                marginStart = dp(12)
            }
            barText.maxLines = 1
        }
        val sl = maxOf(sys.bars.left, sys.cutout.left)
        val st = maxOf(sys.bars.top, sys.cutout.top)
        val sr = maxOf(sys.bars.right, sys.cutout.right)
        val sb = maxOf(sys.bars.bottom, sys.cutout.bottom)
        val pad = dp(4)
        if (side) {
            appBar.setPadding(if (layout.barOnLeft) sl + pad else pad, st + pad, if (layout.barOnLeft) pad else sr + pad, sb + pad)
        } else {
            appBar.setPadding(sl + pad, st + pad, sr + pad, pad)
        }
        appBar.layoutParams = FrameLayout.LayoutParams(r.width, r.height).apply {
            leftMargin = r.left
            topMargin = r.top
        }
        return layout
    }

    /**
     * Trame prévue avant le démarrage : zone de l'orientation d'émission (mesurée si l'écran y
     * est déjà, ESTIMÉE sinon : [TxZone.estimate]), fréquence du mode qui sera demandé ; calcul
     * natif par la règle partagée.
     */
    private fun refreshPreview() {
        if (TxFlow.emissionScreen(vm.phase) || vm.ui.value.libError != null) return
        val w = root.width
        val h = root.height
        if (w <= 0 || h <= 0) return
        val sys = systemInsets() ?: return
        val s = vm.ui.value.settings
        val est = TxZone.estimate(w, h, sys.navigation, sys.cutout, s.portrait, dressed = !s.fullScreen)
        val bar = TxZone.barFor(!s.fullScreen, s.portrait)
        val layout = TxZone.layout(est.width, est.height, est.bars, est.cutout, sys.cornerRadius, bar, barPx(bar), s.marginPx)
        val d = displayCompat()
        val mode = d?.let { TxCadence.pickMode(it.supportedModes.map { m -> m.info() }, it.mode.info()) }
        val hz = mode?.hz?.toDouble()?.takeIf { it > 1.0 } ?: 60.0
        val notes = mutableListOf<String>()
        notes += if ((h > w) != s.portrait) {
            "Zone ESTIMÉE avant la bascule en ${if (s.portrait) "portrait" else "paysage"} (barre de navigation supposée en bas) : " +
                "la zone réelle est mesurée au démarrage et la trame recalculée ; elle s'affiche dans la barre et au bilan."
        } else {
            "Zone mesurée dans l'orientation actuelle ; refaite au démarrage."
        }
        notes += "États par seconde à la fréquence du mode (${TxCadence.formatHz(hz)}) ; au démarrage, la cadence est mesurée."
        var reduced = false
        if (d != null) {
            val m = d.mode
            val larger = TxFrame.largerMode(m.physicalWidth, m.physicalHeight, d.supportedModes.map { it.physicalWidth to it.physicalHeight })
            if (larger != null) {
                // Même règle que le refus du démarrage (onCalibrated) : connue dès maintenant.
                reduced = !s.allowScaled
                notes += "Résolution d'écran réduite (${m.physicalWidth}×${m.physicalHeight}, écran ${larger.first}×${larger.second}) : " +
                    "pixels physiques exacts IMPOSSIBLES ; l'émission sera refusée sauf « surface mise à l'échelle » du mode avancé."
            } else if (!TxFrame.pixelsExact(w, h, m.physicalWidth, m.physicalHeight)) {
                notes += "Fenêtre ${w}×$h différente du mode d'affichage ${m.physicalWidth}×${m.physicalHeight} (multi-fenêtre ?) : " +
                    "l'émission sera refusée sauf « surface mise à l'échelle » du mode avancé."
            }
        }
        vm.updatePreview(
            layout?.let { TxZone.surface(it.zone, hz, hz, "prévisualisation") },
            notes,
            "zone d'émission vide après l'habillage et les marges (fenêtre ${est.width}×${est.height})",
            reducedResolution = reduced,
        )
    }

    // --------------------------------------------------------------------- surface et mesure

    private val surfaceCallback = object : SurfaceHolder.Callback {
        override fun surfaceCreated(holder: SurfaceHolder) {
            surfaceReady = true
        }

        override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
            surfaceW = width
            surfaceH = height
            if (TxFlow.sizeChangeAction(vm.phase, frozenSize, width to height) == StopAction.STOP_EMISSION) {
                stopNow(StopCause.CONFIG_CHANGED, "$CONFIG_MESSAGE (surface ${frozenSize?.first}×${frozenSize?.second} devenue ${width}×$height)")
                return
            }
            if (frozenSize == null && TxFlow.emissionScreen(vm.phase)) placeBar()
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
     * Garde-fou : si la surface n'est pas passée dans l'orientation demandée après
     * [ORIENTATION_TIMEOUT_MS] (par exemple un grand écran sous Android 16, qui ignore
     * l'orientation demandée), arrêt explicite.
     */
    private fun orientationDeadline() {
        main.removeCallbacks(orientationCheck)
        main.postDelayed(orientationCheck, ORIENTATION_TIMEOUT_MS)
    }

    /** Lance la mesure quand la surface est dans l'orientation demandée, après un temps de bascule du mode. */
    private fun maybeCalibrate() {
        if (vm.phase != SendPhase.CALIBRATING || !surfaceReady || calibrationRequested) return
        if (!TxFlow.orientationReached(vm.ui.value.settings.portrait, surfaceW, surfaceH)) return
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
            // La suite porte un nom DISTINCT de ce rappel (handleCalibrated, méthode de l'activité) :
            // avec le même nom et la même signature, l'appel désignait ce rappel lui-même et se
            // repostait sans fin sur le fil principal (défaut vu sur l'appareil le 2026-12-13 :
            // écran figé sur la mesure). Ne pas redonner le même nom aux deux.
            main.post { handleCalibrated(frameTimesNs) }
        }

        override fun onEmitStarted() {
            // La surface est noire jusqu'au premier état (rafraîchissement suivant).
            main.post {
                if (vm.phase == SendPhase.EMITTING) {
                    cover.visibility = View.GONE
                    if (simple) {
                        emitStartMs = android.os.SystemClock.elapsedRealtime()
                        main.removeCallbacks(elapsedTick)
                        elapsedTick.run()
                    }
                }
            }
        }

        override fun onEnded(cause: StopCause, detail: String?) {
            main.post { stopNow(cause, detail) }
        }
    }

    /** Suite de la mesure de cadence, sur le fil principal (nom distinct du rappel du présentateur). */
    private fun handleCalibrated(times: LongArray) {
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
        // Zone FIGÉE ici, une fois : barres visibles, encoche, coins, barre d'application, marge.
        val sys = systemInsets() ?: return stopNow(StopCause.ERROR, "marges du système illisibles")
        val layout = placeBar() ?: return stopNow(StopCause.ERROR, "surface ${surfaceW}×${surfaceH} : zone d'émission vide après l'habillage et les marges")
        frozenSize = surfaceW to surfaceH
        frozenInputs = FrozenInputs(sys.bars, sys.cutout, d.rotation)
        val z = layout.zone
        val bar = layout.bar
        val label = "${Build.MANUFACTURER} ${Build.MODEL} ; mode ${mode.physicalWidth}×${mode.physicalHeight} à " +
            "${mode.refreshRate} Hz (n° ${mode.modeId}, demandé n° ${requestedMode?.id}) ; surface ${surfaceW}×${surfaceH}" +
            (if (exact) " (pixels exacts)" else " (MISE À L'ÉCHELLE par le système)") +
            (larger?.let { " ; RÉSOLUTION RÉDUITE (écran ${it.first}×${it.second})" } ?: "") +
            (if (bar == null) " ; sans habillage" else " ; habillage : barre ${bar.width}×${bar.height} en (${bar.left}, ${bar.top})") +
            " ; zone ${z.width}×${z.height} en (${z.left}, ${z.top}) ; coins ${sys.cornerRadius} px ; encoche " +
            "${sys.cutout.left}/${sys.cutout.top}/${sys.cutout.right}/${sys.cutout.bottom} px ; barres " +
            "${sys.bars.left}/${sys.bars.top}/${sys.bars.right}/${sys.bars.bottom} px"
        val layoutJson = layoutJson(layout, sys, settings, exact, larger)
        // Un écart entre cadence mesurée et mode relu est écrit par le cœur dans les avertissements
        // du journal et du bilan (aucun message par-dessus la trame).
        val modeHz = mode.refreshRate.toDouble()
        vm.startEmission(
            ScreenInfo(z, m.hz, modeHz, label, layoutJson),
            m,
            onStarted = { tx, frame, hz, started ->
                // Parcours simple : aucune grandeur technique dans la barre (temps écoulé dès le premier état).
                if (!simple) TxReport.fit(started)?.let { setBarText(listOf("Émission") + TxReport.fitShort(it).split('\n')) }
                presenter?.emit(tx, frame, hz)
            },
            onFailed = { msg -> stopNow(StopCause.ERROR, msg) },
        )
    }

    private fun rectJson(r: TxFrame.Rect) = buildJsonObject {
        put("left", r.left)
        put("top", r.top)
        put("width", r.width)
        put("height", r.height)
    }

    private fun insetsJson(i: TxFrame.Insets) = buildJsonObject {
        put("left", i.left)
        put("top", i.top)
        put("right", i.right)
        put("bottom", i.bottom)
    }

    private fun layoutJson(layout: TxZone.Layout, sys: SystemInsets, s: TxSettings, exact: Boolean, larger: Pair<Int, Int>?): JsonObject = buildJsonObject {
        put("surface_width", surfaceW)
        put("surface_height", surfaceH)
        put("pixels_exacts", exact && larger == null)
        put("habillage", if (s.fullScreen) "plein écran sans habillage" else "barre d'application")
        put("orientation", if (s.portrait) "portrait" else "paysage")
        layout.bar?.let { put("barre_application", rectJson(it)) }
        put("zone", rectJson(layout.zone))
        put("barres_systeme_visibles", insetsJson(sys.bars))
        put("encoche", insetsJson(sys.cutout))
        put("rayon_coins", sys.cornerRadius)
        put("marge", s.marginPx)
        put("densite", resources.displayMetrics.density.toDouble())
    }

    companion object {
        /** Ouvre l'écran technique (trame prévue, réglages du mode avancé, bilan) au lieu du parcours simple. */
        const val EXTRA_EXPERT = "vq_envoi_expert"

        /** Ouvert par un partage reçu ([ShareActivity]), avec l'un des extras ci-dessous. */
        const val EXTRA_SHARE = "vq_partage"
        const val EXTRA_SHARE_URI = "vq_partage_uri"
        const val EXTRA_SHARE_TEXT = "vq_partage_texte"
        const val EXTRA_SHARE_NAME = "vq_partage_nom"
        const val EXTRA_SHARE_REFUSAL = "vq_partage_refus"

        /** Pas du compte à rebours (ms). */
        const val COUNTDOWN_TICK_MS = 100L

        /** Rafraîchissements mesurés avant l'émission (~1 s à 120 Hz, 2 s à 60 Hz). */
        const val CALIBRATION_FRAMES = 121

        /** Attente de la bascule du mode d'affichage avant la mesure (ms). */
        const val MODE_SETTLE_MS = 500L

        /** Délai maximal de passage dans l'orientation demandée (ms). */
        const val ORIENTATION_TIMEOUT_MS = 5_000L

        /** Épaisseur du rail de l'habillage en paysage (dp). */
        const val BAR_SIDE_DP = 72

        /** Hauteur de la barre de l'habillage en portrait (dp). */
        const val BAR_TOP_DP = 56

        /** Message d'un changement de configuration pendant l'émission. */
        const val CONFIG_MESSAGE = "la taille ou l'orientation de la fenêtre a changé (écran partagé, pliage, rotation) : " +
            "émission arrêtée, la trame est de taille fixe sur Android ; relancer l'émission"

        /** Image fixe sombre de l'arrêt (Deep Space de la charte). */
        const val DARK_COVER = 0xFF071827.toInt()
        const val MUTED = 0xFFA6BBD0.toInt()

        /** Fond de la barre d'application et bouton d'arrêt. */
        const val BAR_BG = 0xFF0B2236.toInt()
        const val STOP_RED = 0xFFC62828.toInt()
    }
}
