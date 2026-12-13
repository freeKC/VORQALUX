package com.vorqalux.receiver.ui

import android.graphics.Matrix
import android.graphics.SurfaceTexture
import android.view.TextureView
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vorqalux.receiver.camera.CamConst
import com.vorqalux.receiver.camera.FastCameraPhase
import com.vorqalux.receiver.camera.FastCaptureSettings
import com.vorqalux.receiver.core.FastDisplay
import com.vorqalux.receiver.core.FastManifest
import com.vorqalux.receiver.core.FastSnapshot
import com.vorqalux.receiver.core.Format

/**
 * Écran du mode « Rapide (FF1) » : réglages et sessions persistées, puis capture (aperçu de
 * cadrage, progression, débits, pertes, files, chauffe, mémoire, processeur), puis fin (nom,
 * taille, SHA-256 relu). Toutes les grandeurs viennent de l'instantané natif ou du relevé de
 * l'appareil ; inconnu = `Format.UNKNOWN` (trait d'union).
 */
@Composable
fun FastScreen(
    fvm: FastViewModel,
    cameraId: String?,
    requestCameraPermission: () -> Unit,
    openAppSettings: () -> Unit,
    onLeave: () -> Unit,
) {
    val ui by fvm.ui.collectAsStateWithLifecycle()
    when (ui.phase) {
        FastPhase.SETUP -> FastSetup(fvm, ui, cameraId, requestCameraPermission, openAppSettings, onLeave)
        FastPhase.OPENING, FastPhase.CAPTURE, FastPhase.FINALIZING -> FastCapture(fvm, ui)
        FastPhase.DONE -> FastDone(fvm, ui)
    }
}

@Composable
private fun FastSetup(
    fvm: FastViewModel,
    ui: FastUiState,
    cameraId: String?,
    requestCameraPermission: () -> Unit,
    openAppSettings: () -> Unit,
    onLeave: () -> Unit,
) {
    LaunchedEffect(Unit) { fvm.refreshSessions() }
    val s = ui.settings
    Column(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing),
    ) {
        ScreenHeader("Rapide (FF1)", onBack = onLeave)
        Column(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                "Profil rapide FF1 (expérimental) : écran émetteur en binaire dense, lu en 3840 × 2160 à 30 i/s, " +
                    "pose et ISO fixés, mise au point verrouillée. Téléphone posé sur un support, en paysage, " +
                    "l'écran émetteur occupant le cadre. Même transport que le mode normal : fichier vérifié par " +
                    "SHA-256, reprise après fermeture.",
                style = MaterialTheme.typography.bodySmall,
                color = VqColors.Muted,
            )
            val col = Modifier.widthIn(max = 480.dp).fillMaxWidth()
            Button(
                onClick = { if (ui.permissionGranted) fvm.start(cameraId) else requestCameraPermission() },
                enabled = cameraId != null && ui.busy == null,
                modifier = col.height(56.dp),
            ) { Text("Démarrer la réception rapide", style = MaterialTheme.typography.titleMedium) }
            if (cameraId == null) Text("Aucune caméra arrière exploitable.", color = VqColors.Error)
            ui.busy?.let { Text(it, color = VqColors.Partial) }
            ui.error?.let { Text(it, color = VqColors.Error, style = MaterialTheme.typography.bodySmall) }
            ui.info?.let { Text(it, color = VqColors.Verified, style = MaterialTheme.typography.bodySmall) }
            if (ui.permissionDenied && !ui.permissionGranted) {
                OutlinedButton(onClick = openAppSettings, modifier = col) { Text("Ouvrir les réglages de l'application") }
            }

            SectionCard("Capture", col) {
                Text("Pose", style = MaterialTheme.typography.labelMedium, color = VqColors.Muted)
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    FastCaptureSettings.EXPOSURES_NS.forEach { e ->
                        FilterChip(
                            selected = s.exposureNs == e,
                            onClick = { fvm.updateSettings { it.copy(exposureNs = e) } },
                            label = { Text("${Format.number(e / 1e6, 0)} ms") },
                        )
                    }
                }
                Text("ISO", style = MaterialTheme.typography.labelMedium, color = VqColors.Muted)
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    FastCaptureSettings.ISOS.forEach { i ->
                        FilterChip(selected = s.iso == i, onClick = { fvm.updateSettings { it.copy(iso = i) } }, label = { Text("$i") })
                    }
                }
                Text("Fils de démodulation (front)", style = MaterialTheme.typography.labelMedium, color = VqColors.Muted)
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    FastSettings.FRONT_THREADS.forEach { n ->
                        FilterChip(selected = s.frontThreads == n, onClick = { fvm.updateSettings { it.copy(frontThreads = n) } }, label = { Text("$n") })
                    }
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text("Trace native détaillée", style = MaterialTheme.typography.bodyMedium)
                        Text(
                            "Une ligne par seconde (≈ 36 Mio par heure), stockage privé. La trace de mesure de " +
                                "l'application (chauffe, énergie, mémoire, processeur) est toujours écrite.",
                            style = MaterialTheme.typography.labelSmall,
                            color = VqColors.Muted,
                        )
                    }
                    Switch(checked = s.nativeTrace, onCheckedChange = { v -> fvm.updateSettings { it.copy(nativeTrace = v) } })
                }
                Text(
                    "Défauts = réglages des séances réussies (pose 8 ms, ISO 110). Plus de pose : image plus " +
                        "lumineuse mais états mélangés.",
                    style = MaterialTheme.typography.labelSmall,
                    color = VqColors.Muted,
                )
            }

            SectionCard("Sessions rapides enregistrées", col) {
                ui.sessionsError?.let { Text(it, color = VqColors.Error, style = MaterialTheme.typography.bodySmall) }
                if (ui.sessions.isEmpty()) {
                    Text("Aucune.", style = MaterialTheme.typography.bodySmall, color = VqColors.Muted)
                } else {
                    Text(
                        "La reprise est automatique : démarrez la réception rapide devant le même fichier.",
                        style = MaterialTheme.typography.labelSmall,
                        color = VqColors.Muted,
                    )
                }
                ui.sessions.forEach { st ->
                    val f = if (st.fileSize != null && st.verifiedBytes != null && st.fileSize > 0) st.verifiedBytes.toDouble() / st.fileSize else null
                    KeyValue(
                        st.safeName ?: "(nom illisible)",
                        if (st.finalized) "vérifié (SHA-256), ${Format.bytes(st.fileSize)}" else "${Format.percent(f)} de ${Format.bytes(st.fileSize)}",
                    )
                }
            }
            Text(
                "Hors ligne : aucune permission réseau. Rien n'est jamais envoyé à l'émetteur.",
                style = MaterialTheme.typography.bodySmall,
                color = VqColors.Muted,
            )
        }
    }
}

@Composable
private fun FastCapture(fvm: FastViewModel, ui: FastUiState) {
    val snap by fvm.snapshot.collectAsStateWithLifecycle()
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing),
    ) {
        if (maxWidth > maxHeight) {
            Row(Modifier.fillMaxSize()) {
                FastPreview(fvm, ui, snap, Modifier.weight(1f).fillMaxHeight())
                FastPanel(fvm, ui, snap, Modifier.width(400.dp).fillMaxHeight())
            }
        } else {
            Column(Modifier.fillMaxSize()) {
                FastPreview(fvm, ui, snap, Modifier.fillMaxWidth().weight(0.45f))
                FastPanel(fvm, ui, snap, Modifier.fillMaxWidth().weight(0.55f))
            }
        }
    }
    val pending = snap?.pendingManifest
    if (snap?.state == "AWAIT_CONFIRMATION" && pending != null) FastConfirmDialog(fvm, pending)
}

/** Transformation « image entière visible » de l'aperçu (cadrage : rien n'est rogné). */
private fun fitMatrix(bufW: Double, bufH: Double, sensorOrientation: Int, displayRotation: Int, w: Double, h: Double): Matrix {
    val t = OverlayGeometry.textureTransform(bufW, bufH, sensorOrientation, displayRotation, w, h)
    val (nw, nh) = OverlayGeometry.displayDims(bufW, bufH, ((sensorOrientation % 360) + 360) % 360)
    val (rw, rh) = OverlayGeometry.displayDims(nw, nh, t.angleDeg.toInt())
    val fit = minOf(w / rw, h / rh)
    val m = Matrix()
    val cx = (w / 2).toFloat()
    val cy = (h / 2).toFloat()
    m.postScale(t.sx.toFloat(), t.sy.toFloat(), cx, cy)
    m.postRotate(t.angleDeg, cx, cy)
    m.postScale(fit.toFloat(), fit.toFloat(), cx, cy)
    return m
}

/**
 * Aperçu de la caméra rapide (TextureView, image entière visible) : sa texture est donnée au
 * modèle, qui ne démarre la caméra qu'une fois l'aperçu disponible. Partagé par l'écran technique
 * et l'écran simple « Recevoir ».
 */
@Composable
internal fun FastCameraView(fvm: FastViewModel, modifier: Modifier) {
    val cam by fvm.cameraStatus.collectAsStateWithLifecycle()
    AndroidView(
        modifier = modifier,
        factory = { ctx ->
            TextureView(ctx).apply {
                surfaceTextureListener = object : TextureView.SurfaceTextureListener {
                    override fun onSurfaceTextureAvailable(st: SurfaceTexture, w: Int, h: Int) = fvm.setPreviewTexture(st)
                    override fun onSurfaceTextureSizeChanged(st: SurfaceTexture, w: Int, h: Int) = Unit
                    override fun onSurfaceTextureDestroyed(st: SurfaceTexture): Boolean {
                        fvm.setPreviewTexture(null)
                        return true
                    }
                    override fun onSurfaceTextureUpdated(st: SurfaceTexture) = Unit
                }
            }
        },
        update = { tv ->
            val ps = cam.plan?.previewSize
            if (ps != null && tv.width > 0 && tv.height > 0) {
                tv.setTransform(
                    fitMatrix(
                        ps.width.toDouble(), ps.height.toDouble(), cam.sensorOrientation, fvm.displayRotation,
                        tv.width.toDouble(), tv.height.toDouble(),
                    ),
                )
            }
        },
    )
}

@Composable
private fun FastPreview(fvm: FastViewModel, ui: FastUiState, snap: FastSnapshot?, modifier: Modifier) {
    val cam by fvm.cameraStatus.collectAsStateWithLifecycle()
    DisposableEffect(Unit) { onDispose { fvm.setPreviewTexture(null) } }
    Box(modifier.clipToBounds().background(Color.Black)) {
        if (!ui.userPaused && ui.phase == FastPhase.CAPTURE) {
            FastCameraView(fvm, Modifier.fillMaxSize())
        }
        Row(
            Modifier
                .align(Alignment.TopStart)
                .padding(8.dp)
                .background(Color.Black.copy(alpha = 0.75f), RoundedCornerShape(8.dp))
                .padding(horizontal = 8.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            StateChip(snap?.state)
            Spacer(Modifier.width(8.dp))
            Text(
                "${Format.number(if (cam.phase == FastCameraPhase.RUNNING) fvm.camera.fps() else null)} i/s",
                color = Color.White,
                fontFamily = FontFamily.Monospace,
                style = MaterialTheme.typography.labelLarge,
            )
        }
        val message = when {
            ui.userPaused -> "En pause : caméra relâchée."
            ui.busy != null -> ui.busy
            !ui.permissionGranted -> "Permission caméra requise."
            cam.phase == FastCameraPhase.ERROR -> "Caméra : ${cam.error}"
            cam.phase != FastCameraPhase.RUNNING && cam.phase != FastCameraPhase.IDLE -> "Caméra : ${cam.phase.label}…"
            else -> null
        }
        message?.let {
            Text(
                it,
                Modifier
                    .align(Alignment.Center)
                    .background(Color.Black.copy(alpha = 0.6f), RoundedCornerShape(8.dp))
                    .padding(12.dp),
                color = Color.White,
            )
        }
    }
}

@Composable
private fun FastPanel(fvm: FastViewModel, ui: FastUiState, snap: FastSnapshot?, modifier: Modifier) {
    val cam by fvm.cameraStatus.collectAsStateWithLifecycle()
    val meter by fvm.meterView.collectAsStateWithLifecycle()
    Column(
        modifier
            .background(MaterialTheme.colorScheme.background)
            .verticalScroll(rememberScrollState())
            .padding(10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = { fvm.togglePause() }, enabled = ui.phase == FastPhase.CAPTURE) { Text(if (ui.userPaused) "Reprendre" else "Pause") }
            OutlinedButton(onClick = { fvm.refocus() }, enabled = cam.phase == FastCameraPhase.RUNNING) { Text("Refaire le point") }
            OutlinedButton(onClick = { fvm.leave() }) { Text("Quitter") }
        }
        ui.error?.let { Text(it, color = VqColors.Error, style = MaterialTheme.typography.bodySmall) }
        if (cam.phase == FastCameraPhase.ERROR) {
            Text("Caméra : ${cam.error ?: "erreur"}", color = VqColors.Error, style = MaterialTheme.typography.bodySmall)
            OutlinedButton(onClick = { fvm.restartCamera() }, enabled = ui.phase == FastPhase.CAPTURE && !ui.userPaused) {
                Text("Relancer la caméra")
            }
        }
        cam.lockNote?.let { Text(it, color = VqColors.Warning, style = MaterialTheme.typography.bodySmall) }
        cam.plan?.notes?.forEach { Text(it, color = VqColors.Warning, style = MaterialTheme.typography.labelSmall) }
        if (snap == null) {
            Text("En attente du premier instantané…", color = VqColors.Muted)
            return@Column
        }
        snap.error?.let { Text("Erreur : $it", color = VqColors.Error, style = MaterialTheme.typography.bodySmall) }
        snap.backgroundError?.let { Text("Dernier échec en arrière-plan : $it", color = VqColors.Warning, style = MaterialTheme.typography.bodySmall) }
        snap.lastRejection?.let { Text("Manifeste refusé : $it", color = VqColors.Warning, style = MaterialTheme.typography.bodySmall) }
        snap.refusal?.let { Text("Refus : $it", color = VqColors.Warning, style = MaterialTheme.typography.bodySmall) }

        val m = snap.manifest
        val p = snap.progress
        SectionCard(m?.safeName ?: "Fichier") {
            if (m == null) {
                Text(
                    if (snap.pendingManifest != null) "Manifeste reçu : confirmation requise." else "Aucun manifeste lu pour l'instant.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VqColors.Muted,
                )
            } else {
                KeyValue("Taille", "${Format.bytes(m.fileSize)} (${Format.exactBytes(m.fileSize)})")
                if (p != null) {
                    LinearProgressIndicator(
                        progress = { (p.fraction ?: 0.0).toFloat().coerceIn(0f, 1f) },
                        modifier = Modifier.fillMaxWidth().height(8.dp),
                        color = VqColors.Verified,
                    )
                    KeyValue("Vérifié (Merkle)", "${Format.bytes(p.verifiedBytes)} / ${Format.bytes(p.fileSize)} (${Format.percent(p.fraction)})")
                    KeyValue("Chunks", "${p.verified} vérifiés / ${p.chunkCount}, ${p.partial} partiels, ${p.decoding} en décodage")
                }
                // Progression en temps réel (ESTIMATION : symboles utiles collectés ÷ C·K, plafond 99 %).
                meter?.let { mv ->
                    KeyValue("Progression (symboles)", "${mv.percent} % : ${Format.count(mv.collected)} / ${Format.count(mv.needed)}")
                    KeyValue("Temps restant (symboles)", mv.remainingS?.let { Format.duration(it * 1000) } ?: "-")
                    KeyValue("Signal", mv.signal.name)
                }
            }
        }

        SectionCard("Débit utile") {
            val t = snap.throughput
            KeyValue("Instantané (5 s)", Format.rate(t.window.verifiedBytesPerS))
            KeyValue("Moyen (temps actif)", Format.rate(t.verifiedBytesPerSAvg))
            KeyValue("Temps actif", Format.duration(snap.time.activeMs))
            KeyValue("Temps restant (estimation)", if (m == null) "-" else Format.eta(p?.let { it.fileSize - it.verifiedBytes }, t.verifiedBytesPerSAvg))
            if ((t.resumedVerifiedBytes ?: 0) > 0) KeyValue("Repris du disque", Format.bytes(t.resumedVerifiedBytes))
        }

        SectionCard("Réception (pipeline natif)") {
            val c = snap.pipeline.counters
            KeyValue(
                "Temps réel",
                FastDisplay.realtime(snap.pipeline.realtimeHeld),
                if (snap.pipeline.realtimeHeld == false) VqColors.Warning else Color.Unspecified,
            )
            KeyValue("États décodés", Format.count(snap.states.decoded))
            KeyValue("États perdus", FastDisplay.lostStates(c), if (c.statesLost > 0) VqColors.Warning else Color.Unspecified)
            KeyValue("Blocs décodés / affichés", "${Format.count(snap.blocks.decoded)} / ${Format.count(snap.blocks.shown)}")
            KeyValue("Images", FastDisplay.frames(snap))
            KeyValue("Écran accroché", "${Format.count(snap.frames.locked)} / ${Format.count(snap.frames.processed)} images")
            KeyValue("Cadence capteur / traitée (5 s)", "${Format.number(snap.throughput.window.fpsSensor)} / ${Format.number(snap.throughput.window.fpsProcessed)} i/s")
            KeyValue("Files entrée / étalonnage / LDPC", FastDisplay.queues(snap.pipeline.queues))
            KeyValue("Front p50 / p95 (récents)", "${Format.number(snap.pipeline.latencyMs.front.recentP50)} / ${Format.number(snap.pipeline.latencyMs.front.recentP95)} ms")
            KeyValue("Fils occupés (1 s)", Format.number(snap.pipeline.busyThreads1s, 2))
        }

        SectionCard("Appareil") {
            val d = ui.device
            KeyValue("État thermique", FastDisplay.thermal(d?.thermalStatus))
            KeyValue("Marge thermique (10 s)", Format.number(d?.thermalHeadroom10s, 2))
            KeyValue("Batterie", FastDisplay.battery(d))
            KeyValue("Mémoire (RSS / pic)", "${Format.bytes(snap.process.rssBytes)} / ${Format.bytes(snap.process.rssPeakBytes)}")
            KeyValue("Java / tas natif", "${Format.bytes(d?.javaUsedBytes)} / ${Format.bytes(d?.nativeHeapAllocatedBytes)}")
            KeyValue("Processeur (cœurs, 1 s)", Format.number(snap.process.cpuCores1s, 2))
            KeyValue("Pose / ISO réels", "${Format.exposure(fvm.camera.lastMeta?.exposureNs)} / ${fvm.camera.lastMeta?.iso ?: "-"}")
            KeyValue("AF / AWB", "${CamConst.afName(fvm.camera.lastMeta?.afState)} / ${CamConst.awbName(fvm.camera.lastMeta?.awbState)}")
            KeyValue("Caméra", cam.phase.label + if (cam.settingsConfirmed == false) " (verrous non confirmés)" else "")
            ui.traceName?.let { KeyValue("Trace native", it) }
            ui.appTraceName?.let { KeyValue("Trace de mesure", it) }
            if (d != null && FastDisplay.currentIsNotConsumption(d.plugged)) {
                Text(
                    if (d.plugged == null) {
                        "Branchement inconnu : le courant de batterie ne vaut pas consommation."
                    } else {
                        "Branché (${FastDisplay.pluggedName(d.plugged)}) : le courant de batterie ne mesure pas la consommation."
                    },
                    style = MaterialTheme.typography.labelSmall,
                    color = VqColors.Warning,
                )
            }
        }
        Text(
            "Avertissement : l'écran émetteur affiche des motifs qui changent rapidement. Inutile de le fixer.",
            style = MaterialTheme.typography.labelSmall,
            color = VqColors.Muted,
        )
        Spacer(Modifier.height(16.dp))
    }
}

@Composable
private fun FastConfirmDialog(fvm: FastViewModel, m: FastManifest) {
    AlertDialog(
        onDismissRequest = {},
        title = { Text("Recevoir ce fichier ?") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(m.safeName, fontWeight = FontWeight.Bold, style = MaterialTheme.typography.titleMedium)
                KeyValue("Taille", "${Format.bytes(m.fileSize)} (${Format.exactBytes(m.fileSize)})")
                KeyValue("Chunks", m.chunkCount.toString())
                Text("SHA-256 annoncé :", style = MaterialTheme.typography.labelSmall, color = VqColors.Muted)
                Text(Format.groupedHex(m.fileSha256), fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.labelSmall)
                if (m.resumable) Text("Une session existe : les chunks déjà vérifiés seront conservés.", color = VqColors.Verified)
                Text(
                    "Rien n'est écrit avant votre accord. Le fichier restera dans le stockage privé ; il ne sera " +
                        "ni ouvert ni exécuté automatiquement.",
                    style = MaterialTheme.typography.labelSmall,
                    color = VqColors.Muted,
                )
            }
        },
        confirmButton = { TextButton(onClick = { fvm.confirm(m.manifestId) }) { Text("Accepter et recevoir") } },
        dismissButton = { TextButton(onClick = { fvm.leave() }) { Text("Refuser et quitter") } },
    )
}

@Composable
private fun FastDone(fvm: FastViewModel, ui: FastUiState) {
    val snap by fvm.snapshot.collectAsStateWithLifecycle()
    val fin = ui.final
    val ff = fin?.finalFile ?: snap?.finalFile
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null) fvm.exportTo(uri)
    }
    Column(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing),
    ) {
        ScreenHeader("Réception rapide", onBack = { fvm.leave() })
        Column(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            ui.error?.let { Text(it, color = VqColors.Error) }
            if (ff == null || fin?.passed != true) {
                Text(
                    if (fin == null) "Vérification impossible : voir le message ci-dessus." else "Fichier NON vérifié : ${fin.status} (${fin.reason})",
                    color = VqColors.Error,
                    style = MaterialTheme.typography.titleMedium,
                )
                OutlinedButton(onClick = { fvm.leave() }, modifier = Modifier.fillMaxWidth()) { Text("Retour") }
                return@Column
            }
            Text("Fichier vérifié", style = MaterialTheme.typography.headlineMedium, color = VqColors.Verified, fontWeight = FontWeight.Bold)
            SectionCard(ff.safeName) {
                KeyValue("Taille", "${Format.bytes(ff.size)} (${Format.exactBytes(ff.size)})")
                val reread = ff.sha256Reread
                Text(
                    if (reread != null) "SHA-256 relu sur disque (égal au manifeste) :" else "SHA-256 NON relu sur disque :",
                    style = MaterialTheme.typography.labelSmall,
                    color = if (reread != null) VqColors.Muted else VqColors.Error,
                )
                SelectionContainer {
                    Text(Format.groupedHex(reread ?: ff.sha256), fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodySmall)
                }
                val s = fin.snapshot
                if ((s.throughput.opticalVerifiedBytes ?: 0L) > 0L) {
                    KeyValue("Temps actif", Format.duration(s.time.activeMs))
                    KeyValue("Débit utile moyen", Format.rate(s.throughput.verifiedBytesPerSAvg))
                }
                KeyValue("États perdus", FastDisplay.lostStates(s.pipeline.counters))
                KeyValue("Temps réel", FastDisplay.realtime(s.pipeline.realtimeHeld))
                Text(fin.reason, style = MaterialTheme.typography.labelSmall, color = VqColors.Muted)
            }
            Button(onClick = { launcher.launch(ff.safeName) }, enabled = ui.export !is ExportState.Running, modifier = Modifier.fillMaxWidth()) {
                Text("Enregistrer…")
            }
            when (val e = ui.export) {
                is ExportState.Idle -> Unit
                is ExportState.Running -> Text("${e.phase} : ${Format.bytes(e.done)} / ${Format.bytes(e.total)}")
                is ExportState.Failed -> Text("Échec de l'enregistrement : ${e.message}", color = VqColors.Error)
                is ExportState.Finished -> Text(
                    if (e.result.verified) "Copie vérifiée : relecture identique au SHA-256 du manifeste." else "Copie NON vérifiée : ne pas l'utiliser.",
                    color = if (e.result.verified) VqColors.Verified else VqColors.Error,
                )
            }
            OutlinedButton(onClick = { fvm.leave() }, modifier = Modifier.fillMaxWidth()) { Text("Terminer") }
        }
    }
}
