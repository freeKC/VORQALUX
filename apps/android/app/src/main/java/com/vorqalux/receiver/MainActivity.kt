package com.vorqalux.receiver

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.hardware.display.DisplayManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings as AndroidSettings
import android.view.Surface
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.core.content.ContextCompat
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.lifecycleScope
import com.vorqalux.receiver.camera.CameraInfo
import com.vorqalux.receiver.camera.CameraPhase
import com.vorqalux.receiver.camera.FastCamera
import com.vorqalux.receiver.start.PlainText
import com.vorqalux.receiver.start.VqBrand
import com.vorqalux.receiver.start.VqBrandTheme
import com.vorqalux.receiver.ui.AppRoot
import com.vorqalux.receiver.ui.AppViewModel
import com.vorqalux.receiver.ui.FastPhase
import com.vorqalux.receiver.ui.FastViewModel
import com.vorqalux.receiver.ui.Screen
import com.vorqalux.receiver.ui.SimpleReceiveScreen
import com.vorqalux.receiver.ui.VqTheme
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch

/**
 * Activité du récepteur. Gère la permission CAMERA, le cycle de vie (caméra relâchée en arrière-plan),
 * la rotation d'affichage et FLAG_KEEP_SCREEN_ON pendant la capture.
 */
class MainActivity : ComponentActivity() {
    private val vm: AppViewModel by viewModels()
    private val fvm: FastViewModel by viewModels()

    /** La demande de permission en cours vient de l'écran rapide (FF1). */
    private var permissionForFast = false

    /**
     * Vrai si l'activité a été ouverte par « Recevoir » de l'accueil : elle montre directement la
     * réception rapide FF1 (le profil émis par défaut par « Envoyer »), et la quitter hors session
     * ferme l'activité. L'accueil d'origine du récepteur (P0, reprises, réglages, diagnostics)
     * reste atteint par le Mode avancé.
     */
    private var fastEntry by mutableStateOf(false)

    /**
     * Vrai si l'activité a été ouverte par « Recevoir » de l'accueil ([SCREEN_RECEIVE]) : parcours
     * simple (écran [SimpleReceiveScreen], réglages par défaut, accord demandé pour chaque fichier). Les
     * entrées [SCREEN_FAST], [SCREEN_HOME] et le lancement sans extra (bancs) gardent les écrans
     * techniques.
     */
    private var simpleEntry by mutableStateOf(false)

    private val permissionLauncher = registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        vm.setPermissionGranted(granted, asked = true)
        fvm.setPermissionGranted(granted)
        // Accordée depuis le bouton « Scanner » (ou « Démarrer » du mode rapide) : la capture
        // démarre directement.
        if (granted) {
            // Parcours simple : l'écran ouvre lui-même la session dès que la permission est là.
            if (permissionForFast) {
                if (!simpleEntry) fvm.start(CameraInfo.defaultCamera(vm.ui.value.cameras)?.id)
            } else {
                vm.startCapture()
            }
        } else if (permissionForFast) {
            // Refus (définitif ou non) depuis l'écran rapide : message et accès aux réglages.
            fvm.onPermissionDenied()
        }
        permissionForFast = false
    }

    private val displayListener = object : DisplayManager.DisplayListener {
        override fun onDisplayAdded(displayId: Int) = Unit
        override fun onDisplayRemoved(displayId: Int) = Unit
        override fun onDisplayChanged(displayId: Int) = updateRotation()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        applyStartScreen(intent)
    }

    /** Écran d'entrée demandé par l'accueil ([EXTRA_SCREEN]) ; n'interrompt jamais une session. */
    private fun applyStartScreen(intent: Intent?) {
        // Essais (build de débogage seulement) : mode de secours de la caméra forcé ou relâché.
        if (BuildConfig.DEBUG && intent?.hasExtra(EXTRA_FORCE_AE_FALLBACK) == true) {
            FastCamera.forceAeFallbackForTests = intent.getBooleanExtra(EXTRA_FORCE_AE_FALLBACK, false)
        }
        when (intent?.getStringExtra(EXTRA_SCREEN)) {
            SCREEN_RECEIVE -> {
                simpleEntry = true
                fastEntry = true
                // Nouvelle ouverture de « Recevoir » (activité neuve ou rappelée depuis l'accueil) :
                // les fichiers refusés lors d'une ouverture précédente seront de nouveau proposés.
                fvm.beginSimpleScreen()
                if (vm.ui.value.screen == Screen.HOME) vm.navigate(Screen.FAST)
            }
            SCREEN_FAST -> {
                simpleEntry = false
                fastEntry = true
                if (vm.ui.value.screen == Screen.HOME) vm.navigate(Screen.FAST)
            }
            SCREEN_HOME -> {
                simpleEntry = false
                fastEntry = false
                if (vm.ui.value.screen == Screen.FAST && fvm.ui.value.phase == FastPhase.SETUP) vm.navigate(Screen.HOME)
            }
            else -> Unit
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Langue de l'interface : celle du système, relue à chaque création (changement de langue compris).
        PlainText.followSystem()
        fastEntry = savedInstanceState?.getBoolean(STATE_FAST_ENTRY) ?: false
        simpleEntry = savedInstanceState?.getBoolean(STATE_SIMPLE_ENTRY) ?: false
        if (savedInstanceState == null) {
            applyStartScreen(intent)
        } else if (simpleEntry && vm.ui.value.screen == Screen.HOME) {
            // Recréation (mort du processus comprise) : l'écran rapide reste l'écran courant
            // (écran maintenu allumé pendant la capture).
            vm.navigate(Screen.FAST)
        }
        // Barres système toujours sombres (icônes claires), quel que soit le thème du système.
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
        )
        lifecycle.addObserver(object : DefaultLifecycleObserver {
            override fun onStart(owner: LifecycleOwner) {
                vm.setPermissionGranted(hasCameraPermission())
                fvm.setPermissionGranted(hasCameraPermission())
                updateRotation()
                vm.setForeground(true)
                fvm.setForeground(true)
            }

            override fun onStop(owner: LifecycleOwner) {
                vm.setForeground(false)
                fvm.setForeground(false)
            }
        })
        getSystemService(DisplayManager::class.java)?.registerDisplayListener(displayListener, null)

        // Écran maintenu allumé uniquement pendant une capture réelle (mode normal ou rapide).
        lifecycleScope.launch {
            combine(vm.ui, vm.cameraStatus, fvm.cameraStatus) { u, c, f ->
                (u.screen == Screen.CAPTURE && c.phase == CameraPhase.RUNNING) || (u.screen == Screen.FAST && fvm.capturing(f))
            }
                .collect { keepOn ->
                    if (keepOn) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                    else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                }
        }

        setContent {
            if (simpleEntry) {
                val u by vm.ui.collectAsStateWithLifecycle()
                VqBrandTheme {
                    Surface(Modifier.fillMaxSize(), color = VqBrand.DeepSpace) {
                        SimpleReceiveScreen(
                            fvm = fvm,
                            cameraId = CameraInfo.defaultCamera(u.cameras)?.takeIf { it.isBack }?.id,
                            camerasKnown = u.cameras.isNotEmpty() || u.camerasError != null,
                            requestCameraPermission = {
                                permissionForFast = true
                                permissionLauncher.launch(Manifest.permission.CAMERA)
                            },
                            openAppSettings = {
                                startActivity(
                                    Intent(AndroidSettings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)),
                                )
                            },
                            onExit = { finish() },
                        )
                    }
                }
            } else {
                AppContent()
            }
        }
    }

    /** Écrans techniques du récepteur (accueil d'origine P0, réception rapide, réglages, diagnostics). */
    @Composable
    private fun AppContent() {
        VqTheme {
            AppRoot(
                vm = vm,
                fvm = fvm,
                requestCameraPermission = {
                    permissionForFast = false
                    permissionLauncher.launch(Manifest.permission.CAMERA)
                },
                requestCameraPermissionFast = {
                    permissionForFast = true
                    permissionLauncher.launch(Manifest.permission.CAMERA)
                },
                openAppSettings = {
                    startActivity(
                        Intent(AndroidSettings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)),
                    )
                },
                leaveFastSetup = if (fastEntry) ({ finish() }) else null,
            )
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean(STATE_FAST_ENTRY, fastEntry)
        outState.putBoolean(STATE_SIMPLE_ENTRY, simpleEntry)
    }

    override fun onDestroy() {
        getSystemService(DisplayManager::class.java)?.unregisterDisplayListener(displayListener)
        super.onDestroy()
    }

    companion object {
        /**
         * Écran d'entrée demandé par l'accueil : [SCREEN_RECEIVE] (parcours simple « Recevoir »),
         * [SCREEN_FAST] (écran technique de la réception rapide) ou [SCREEN_HOME] (accueil
         * d'origine du récepteur) ; sans extra, l'accueil d'origine (bancs, inchangé).
         */
        const val EXTRA_SCREEN = "com.vorqalux.receiver.extra.SCREEN"

        /** Booléen, build de débogage seulement : force (vrai) ou relâche (faux) le mode de secours caméra. */
        const val EXTRA_FORCE_AE_FALLBACK = "vq_force_ae_fallback"
        const val SCREEN_RECEIVE = "receive"
        const val SCREEN_FAST = "fast"
        const val SCREEN_HOME = "home"
        private const val STATE_FAST_ENTRY = "vq.fast_entry"
        private const val STATE_SIMPLE_ENTRY = "vq.simple_entry"
    }

    private fun hasCameraPermission(): Boolean =
        ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED

    private fun updateRotation() {
        val rot = if (Build.VERSION.SDK_INT >= 30) {
            display?.rotation ?: Surface.ROTATION_0
        } else {
            @Suppress("DEPRECATION")
            windowManager.defaultDisplay.rotation
        }
        val deg = when (rot) {
            Surface.ROTATION_90 -> 90
            Surface.ROTATION_180 -> 180
            Surface.ROTATION_270 -> 270
            else -> 0
        }
        vm.setDisplayRotation(deg)
        fvm.setDisplayRotation(deg)
    }
}
