package com.vorqalux.lab

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.graphics.Color
import android.graphics.Matrix
import android.graphics.RectF
import android.graphics.SurfaceTexture
import android.graphics.Typeface
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.Gravity
import android.view.Surface
import android.view.TextureView
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.TextView

/**
 * Activité unique : aperçu de cadrage (TextureView), état en surimpression, réception des
 * commandes. Pilotage sans toucher l'écran :
 *   adb shell am start -n com.vorqalux.lab/.LabActivity -a com.vorqalux.lab.CAPTURE --es set NOM ...
 *   adb shell am broadcast -a com.vorqalux.lab.COMMAND -p com.vorqalux.lab --es cmd STATUS
 * (diffusion reçue seulement quand l'activité est au premier plan). Aucun canal de retour vers
 * l'émetteur : l'état n'est publié que localement (status.json, logcat « VQLAB »).
 */
class LabActivity : Activity() {
    private lateinit var engine: CaptureEngine
    private lateinit var textureView: TextureView
    private lateinit var overlay: TextView
    private val ui = Handler(Looper.getMainLooper())
    private val pending = ArrayList<Command>()
    private var isStarted = false
    private var lastPreviewInfo: Triple<Int, Int, Int>? = null
    private var tickCount = 0

    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            dispatch(intent)
        }
    }

    private val ticker = object : Runnable {
        override fun run() {
            overlay.text = engine.uiText()
            val pi = engine.previewInfo
            if (pi != lastPreviewInfo) {
                lastPreviewInfo = pi
                applyTransform()
            }
            if (++tickCount % 4 == 0) engine.tick()
            ui.postDelayed(this, 250)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        engine = CaptureEngine(this, LabStorage(this))
        val root = FrameLayout(this)
        root.setBackgroundColor(Color.BLACK)
        textureView = TextureView(this)
        root.addView(textureView, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        overlay = TextView(this).apply {
            setTextColor(getColor(R.color.vq_text))
            setBackgroundColor(getColor(R.color.vq_overlay))
            typeface = Typeface.MONOSPACE
            textSize = 11f
            setPadding(16, 8, 16, 8)
        }
        root.addView(overlay, FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.TOP or Gravity.START))
        setContentView(root)
        textureView.surfaceTextureListener = object : TextureView.SurfaceTextureListener {
            override fun onSurfaceTextureAvailable(st: SurfaceTexture, w: Int, h: Int) {
                engine.setTexture(st)
                applyTransform()
            }

            override fun onSurfaceTextureSizeChanged(st: SurfaceTexture, w: Int, h: Int) = applyTransform()

            override fun onSurfaceTextureDestroyed(st: SurfaceTexture): Boolean {
                engine.setTexture(null)
                return true
            }

            override fun onSurfaceTextureUpdated(st: SurfaceTexture) = Unit
        }
        if (checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(Manifest.permission.CAMERA), REQ_CAMERA)
        }
        dispatch(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        dispatch(intent)
    }

    /*
     * La caméra suit onStart/onStop et non onResume/onPause : `am start` sur l'activité déjà au
     * premier plan provoque onPause → onNewIntent → onResume, ce qui fermerait la caméra (et
     * interromprait une rafale) à chaque commande. L'activité reste visible pendant ce cycle.
     */
    // RECEIVER_EXPORTED (API 33) est une constante : ignorée par les versions antérieures.
    @SuppressLint("InlinedApi")
    override fun onStart() {
        super.onStart()
        isStarted = true
        val filter = IntentFilter(ACTION_COMMAND)
        // Exportée : `adb shell am broadcast` émet depuis l'utilisateur shell (drapeau ignoré avant
        // l'API 33, où les récepteurs dynamiques sont exportés par défaut).
        registerReceiver(receiver, filter, Context.RECEIVER_EXPORTED)
        if (checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
            engine.resume()
            for (c in pending) engine.command(c)
            pending.clear()
        } else {
            overlay.text = getString(R.string.permission_needed)
        }
        ui.post(ticker)
    }

    override fun onStop() {
        isStarted = false
        ui.removeCallbacks(ticker)
        try {
            unregisterReceiver(receiver)
        } catch (e: IllegalArgumentException) {
            Log.w(TAG, "récepteur déjà désinscrit", e)
        }
        engine.pause()
        super.onStop()
    }

    override fun onDestroy() {
        engine.shutdown()
        super.onDestroy()
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == REQ_CAMERA && grantResults.firstOrNull() == PackageManager.PERMISSION_GRANTED && isStarted) {
            engine.resume()
            for (c in pending) engine.command(c)
            pending.clear()
        }
    }

    /** Convertit les extras en chaînes et transmet la commande au moteur. */
    private fun dispatch(intent: Intent?) {
        if (intent == null) return
        val extras = HashMap<String, String>()
        intent.extras?.let { b ->
            for (k in b.keySet()) {
                @Suppress("DEPRECATION")
                val v = b.get(k)
                if (v != null) extras[k] = v.toString()
            }
        }
        val action = intent.action?.takeIf { it != ACTION_COMMAND && it != Intent.ACTION_MAIN }
        val cmd = CommandParser.parse(action, extras) ?: return
        Log.i(TAG, "RECV action=${intent.action} extras=${extras.toSortedMap()}")
        // Consommée : une recréation de l'activité ne la rejouera pas.
        intent.action = Intent.ACTION_MAIN
        intent.replaceExtras(Bundle())
        if (isStarted && checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
            engine.command(cmd)
        } else {
            pending += cmd
        }
    }

    /**
     * Aperçu affiché en entier (sans recadrage). TextureView applique déjà la matrice de la
     * SurfaceTexture, qui redresse l'image du capteur pour l'orientation NATURELLE de l'appareil
     * (portrait) et l'étire à la taille de la vue : il reste à annuler cet étirement et à
     * compenser la rotation de l'écran (méthode de l'exemple Camera2Basic). Défaut corrigé le
     * 2026-12-03 : l'ancienne version retournait de nouveau l'image selon l'orientation du
     * capteur (aperçu tourné de 90° et déformé en paysage sur le Galaxy S24+).
     */
    private fun applyTransform() {
        val pi = engine.previewInfo ?: return
        val vw = textureView.width.toFloat()
        val vh = textureView.height.toFloat()
        if (vw <= 0 || vh <= 0) return
        val bw = pi.first.toFloat()
        val bh = pi.second.toFloat()
        @Suppress("DEPRECATION")
        val displayDeg = when (windowManager.defaultDisplay.rotation) {
            Surface.ROTATION_90 -> 90
            Surface.ROTATION_180 -> 180
            Surface.ROTATION_270 -> 270
            else -> 0
        }
        val cx = vw / 2
        val cy = vh / 2
        val m = Matrix()
        if (displayDeg == 90 || displayDeg == 270) {
            // Le contenu est l'image « portrait » (bh × bw) étirée sur la vue : la ramener à ses
            // proportions, la faire tenir en entier une fois tournée, puis la tourner.
            val viewRect = RectF(0f, 0f, vw, vh)
            val bufRect = RectF(0f, 0f, bh, bw)
            bufRect.offset(cx - bufRect.centerX(), cy - bufRect.centerY())
            m.setRectToRect(viewRect, bufRect, Matrix.ScaleToFit.FILL)
            val s = minOf(vw / bw, vh / bh)
            m.postScale(s, s, cx, cy)
            m.postRotate((displayDeg - 180).toFloat(), cx, cy)
        } else {
            val s = minOf(vw / bh, vh / bw)
            m.setScale(bh * s / vw, bw * s / vh, cx, cy)
            if (displayDeg == 180) m.postRotate(180f, cx, cy)
        }
        textureView.setTransform(m)
    }

    companion object {
        const val TAG = "VQLAB"
        const val ACTION_COMMAND = "com.vorqalux.lab.COMMAND"
        private const val REQ_CAMERA = 1
    }
}
