package com.vorqalux.receiver.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vorqalux.receiver.camera.CameraInfo
import com.vorqalux.receiver.core.Format
import com.vorqalux.receiver.core.StoredSession
import com.vorqalux.receiver.engine.NativeLoad
import java.text.DateFormat
import java.util.Date
import java.util.Locale

/** Racine de navigation (état simple, sans bibliothèque de navigation). */
@Composable
fun AppRoot(
    vm: AppViewModel,
    fvm: FastViewModel,
    requestCameraPermission: () -> Unit,
    requestCameraPermissionFast: () -> Unit,
    openAppSettings: () -> Unit,
    // Entrée directe par l'écran rapide (« Recevoir » de l'accueil) : quitter cet écran hors session
    // ferme le récepteur au lieu de montrer son accueil d'origine (Mode avancé).
    leaveFastSetup: (() -> Unit)? = null,
) {
    val ui by vm.ui.collectAsStateWithLifecycle()
    // Surface : fixe la couleur de contenu (texte clair sur fond sombre) pour tous les écrans.
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        when (ui.screen) {
            Screen.HOME -> HomeScreen(vm, ui, requestCameraPermission, openAppSettings)
            Screen.CAPTURE -> CaptureScreen(vm, ui)
            Screen.DONE -> DoneScreen(vm, ui)
            Screen.SESSIONS -> SessionsScreen(vm, ui)
            Screen.SETTINGS -> SettingsScreen(vm, ui)
            Screen.DIAGNOSTICS -> DiagnosticsScreen(vm, ui)
            Screen.FAST -> FastScreen(fvm, CameraInfo.defaultCamera(ui.cameras)?.takeIf { it.isBack }?.id, requestCameraPermissionFast, openAppSettings) {
                leaveFastSetup?.invoke() ?: vm.navigate(Screen.HOME)
            }
        }
    }
    BackHandler(enabled = ui.screen != Screen.HOME) {
        when (ui.screen) {
            Screen.CAPTURE, Screen.DONE -> vm.leaveCapture()
            Screen.FAST -> {
                // Session rapide ouverte : on la ferme (tout est durable) avant de revenir.
                if (fvm.ui.value.phase != FastPhase.SETUP) fvm.leave() else (leaveFastSetup?.invoke() ?: vm.navigate(Screen.HOME))
            }
            else -> vm.navigate(Screen.HOME)
        }
    }
}

/** En-tête d'écran secondaire avec retour. */
@Composable
fun ScreenHeader(title: String, onBack: () -> Unit, trailing: @Composable () -> Unit = {}) {
    Row(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = 8.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        TextButton(onClick = onBack) { Text("‹ Retour") }
        Text(title, style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
        trailing()
    }
}

@Composable
fun MessageLine(ui: UiState) {
    ui.actionError?.let { Text(it, color = VqColors.Error, style = MaterialTheme.typography.bodySmall) }
    ui.actionInfo?.let { Text(it, color = VqColors.Verified, style = MaterialTheme.typography.bodySmall) }
}

@Composable
fun HomeScreen(vm: AppViewModel, ui: UiState, requestCameraPermission: () -> Unit, openAppSettings: () -> Unit) {
    Column(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Spacer(Modifier.height(12.dp))
        Text("VORQALUX", style = MaterialTheme.typography.displaySmall, fontWeight = FontWeight.Bold)
        Text("Receiver · Data travels as light.", style = MaterialTheme.typography.titleMedium, color = VqColors.Muted)
        Spacer(Modifier.height(8.dp))

        val native = ui.native
        if (native is NativeLoad.Failed) {
            SectionCard("Cœur natif indisponible") {
                Text(native.reason, color = VqColors.Error, style = MaterialTheme.typography.bodyMedium)
            }
        }

        val col = Modifier.widthIn(max = 420.dp).fillMaxWidth()
        Button(
            onClick = {
                if (ui.permissionGranted) vm.startCapture() else requestCameraPermission()
            },
            enabled = ui.nativeOk && ui.camera != null,
            modifier = col.height(64.dp),
        ) { Text("Scanner", style = MaterialTheme.typography.titleLarge) }

        if (!ui.permissionGranted) {
            SectionCard("Permission caméra", col) {
                Text(
                    if (ui.permissionAsked) {
                        "La permission caméra a été refusée. Sans elle, l'écran émetteur ne peut pas être lu. " +
                            "Elle peut être accordée dans les paramètres de l'application."
                    } else {
                        "VORQALUX lit l'écran émetteur avec la caméra. La permission sera demandée au premier scan."
                    },
                    style = MaterialTheme.typography.bodySmall,
                )
                if (ui.permissionAsked) {
                    OutlinedButton(onClick = openAppSettings) { Text("Ouvrir les paramètres de l'application") }
                }
            }
        }

        val resumable = ui.sessions.size
        FilledTonalButton(onClick = { vm.navigate(Screen.FAST) }, enabled = ui.nativeOk, modifier = col) {
            Text("Rapide (FF1, expérimental)")
        }
        FilledTonalButton(onClick = { vm.navigate(Screen.SESSIONS) }, enabled = ui.nativeOk, modifier = col) {
            Text(if (resumable > 0) "Reprendre ($resumable session${if (resumable > 1) "s" else ""})" else "Reprendre")
        }
        FilledTonalButton(onClick = { vm.navigate(Screen.SETTINGS) }, modifier = col) { Text("Réglages") }
        FilledTonalButton(onClick = { vm.navigate(Screen.DIAGNOSTICS) }, modifier = col) { Text("Diagnostics") }

        if (ui.camerasError != null) {
            Text("Caméra : ${ui.camerasError}", color = VqColors.Error, style = MaterialTheme.typography.bodySmall)
        }
        ui.camera?.let { c ->
            Text(
                "${c.title} : ${ui.captureMode?.label ?: "aucun mode compatible"}, mode ${ui.settings.receptionMode.label}",
                style = MaterialTheme.typography.bodySmall,
                color = VqColors.Muted,
                textAlign = TextAlign.Center,
            )
        }
        Text(
            "Stockage privé libre : ${Format.bytes(ui.freeBytes.takeIf { it >= 0 })}",
            style = MaterialTheme.typography.bodySmall,
            color = VqColors.Muted,
        )
        MessageLine(ui)
        Spacer(Modifier.height(8.dp))
        Text(
            "Hors ligne : aucune permission réseau. Rien n'est jamais envoyé à l'émetteur ; " +
                "il ignore tout de cette réception.",
            style = MaterialTheme.typography.bodySmall,
            color = VqColors.Muted,
            textAlign = TextAlign.Center,
        )
    }
}

fun formatDate(unixMs: Long?): String =
    if (unixMs == null || unixMs <= 0) "-"
    else DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT, Locale.FRANCE).format(Date(unixMs))

@Composable
fun SessionsScreen(vm: AppViewModel, ui: UiState) {
    var toDelete by remember { mutableStateOf<StoredSession?>(null) }
    Column(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing),
    ) {
        ScreenHeader("Reprendre", onBack = { vm.navigate(Screen.HOME) })
        Column(Modifier.padding(horizontal = 16.dp)) {
            Text(
                "Sessions persistées dans le stockage privé. Les chunks vérifiés sont conservés ; la reprise " +
                    "continue dès que le même manifeste est de nouveau à l'écran.",
                style = MaterialTheme.typography.bodySmall,
                color = VqColors.Muted,
            )
            ui.sessionsError?.let { Text(it, color = VqColors.Error) }
            MessageLine(ui)
            ui.busy?.let { Text(it, color = VqColors.Partial) }
            Spacer(Modifier.height(8.dp))
        }
        if (ui.sessions.isEmpty()) {
            Text("Aucune session.", Modifier.padding(16.dp), color = VqColors.Muted)
        }
        LazyColumn(
            Modifier.fillMaxSize().padding(horizontal = 12.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            items(ui.sessions, key = { it.manifestId }) { s ->
                SectionCard(s.safeName ?: "(nom illisible)") {
                    val fraction = if (s.fileSize != null && s.verifiedBytes != null && s.fileSize > 0) {
                        s.verifiedBytes.toDouble() / s.fileSize
                    } else if (s.fileSize == 0L && s.finalized) 1.0 else null
                    KeyValue("Taille", Format.bytes(s.fileSize))
                    KeyValue("Vérifié", "${Format.percent(fraction)} (${Format.bytes(s.verifiedBytes)})")
                    KeyValue("Chunks vérifiés", "${s.verifiedChunks ?: "-"} / ${s.chunkCount ?: "-"}")
                    KeyValue("État", if (s.finalized) "fichier vérifié (SHA-256)" else "partiel")
                    KeyValue("Dernière activité", formatDate(s.lastModifiedUnixMs))
                    KeyValue("Disque occupé", Format.bytes(s.diskBytes))
                    KeyValue("Destination", "stockage privé de l'application")
                    if (s.journalUnreadable) Text("Journal illisible : la reprise revérifiera les données.", color = VqColors.Warning)
                    fraction?.let { LinearProgressIndicator(progress = { it.toFloat().coerceIn(0f, 1f) }, modifier = Modifier.fillMaxWidth()) }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(onClick = { vm.startCapture(s.manifestId, finalized = s.finalized) }, enabled = ui.permissionGranted || s.finalized) {
                            Text(if (s.finalized) "Ouvrir / enregistrer" else "Reprendre")
                        }
                        OutlinedButton(onClick = { toDelete = s }) { Text("Supprimer") }
                    }
                    if (!ui.permissionGranted && !s.finalized) {
                        Text("Permission caméra requise pour reprendre.", style = MaterialTheme.typography.labelSmall, color = VqColors.Warning)
                    }
                }
            }
        }
    }
    toDelete?.let { s ->
        AlertDialog(
            onDismissRequest = { toDelete = null },
            title = { Text("Supprimer la session ?") },
            text = {
                Text(
                    "« ${s.safeName} » : ${Format.bytes(s.verifiedBytes)} vérifiés seront effacés du stockage privé " +
                        "(fichier partiel, données temporaires et fichier final interne). Action définitive.",
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    vm.deleteSession(s.manifestId)
                    toDelete = null
                }) { Text("Supprimer", color = VqColors.Error) }
            },
            dismissButton = { TextButton(onClick = { toDelete = null }) { Text("Annuler") } },
        )
    }
}
