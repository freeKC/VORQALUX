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
import androidx.core.content.ContextCompat
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.lifecycleScope
import com.vorqalux.receiver.camera.CameraPhase
import com.vorqalux.receiver.ui.AppRoot
import com.vorqalux.receiver.ui.AppViewModel
import com.vorqalux.receiver.ui.FastViewModel
import com.vorqalux.receiver.ui.Screen
import com.vorqalux.receiver.ui.VqTheme
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch

/**
 * Activité unique. Gère la permission CAMERA, le cycle de vie (caméra relâchée en arrière-plan),
 * la rotation d'affichage et FLAG_KEEP_SCREEN_ON pendant la capture.
 */
class MainActivity : ComponentActivity() {
    private val vm: AppViewModel by viewModels()
    private val fvm: FastViewModel by viewModels()

    /** La demande de permission en cours vient de l'écran rapide (FF1). */
    private var permissionForFast = false

    private val permissionLauncher = registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        vm.setPermissionGranted(granted, asked = true)
        fvm.setPermissionGranted(granted)
        // Accordée depuis le bouton « Scanner » (ou « Démarrer » du mode rapide) : la capture
        // démarre directement.
        if (granted) {
            if (permissionForFast) fvm.start(com.vorqalux.receiver.camera.CameraInfo.defaultCamera(vm.ui.value.cameras)?.id) else vm.startCapture()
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

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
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
                )
            }
        }
    }

    override fun onDestroy() {
        getSystemService(DisplayManager::class.java)?.unregisterDisplayListener(displayListener)
        super.onDestroy()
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
