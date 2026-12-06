package com.vorqalux.receiver.ui

import android.graphics.Matrix
import android.graphics.SurfaceTexture
import android.view.TextureView
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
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
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vorqalux.receiver.camera.CamConst
import com.vorqalux.receiver.camera.CameraPhase
import com.vorqalux.receiver.camera.CapPhase
import com.vorqalux.receiver.core.Advice
import com.vorqalux.receiver.core.Format
import com.vorqalux.receiver.core.ManifestView
import com.vorqalux.receiver.core.Snapshot
import kotlinx.coroutines.delay

@Composable
fun CaptureScreen(vm: AppViewModel, ui: UiState) {
    val snap by vm.snapshot.collectAsStateWithLifecycle()
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing),
    ) {
        val landscape = maxWidth > maxHeight
        if (landscape) {
            Row(Modifier.fillMaxSize()) {
                PreviewArea(vm, ui, snap, Modifier.weight(1f).fillMaxHeight())
                CapturePanel(vm, ui, snap, Modifier.width(380.dp).fillMaxHeight())
            }
        } else {
            Column(Modifier.fillMaxSize()) {
                PreviewArea(vm, ui, snap, Modifier.fillMaxWidth().weight(0.5f))
                CapturePanel(vm, ui, snap, Modifier.fillMaxWidth().weight(0.5f))
            }
        }
    }
    val pending = snap?.pendingManifest
    if (snap?.state == "AWAIT_CONFIRMATION" && pending != null && !pending.rejected) {
        ConfirmDialog(vm, ui, pending)
    }
    if (!ui.settings.flickerWarningAcknowledged) {
        FlickerDialog { vm.updateSettings { it.copy(flickerWarningAcknowledged = true) } }
    }
}

@Composable
private fun PreviewArea(vm: AppViewModel, ui: UiState, snap: Snapshot?, modifier: Modifier) {
    val camStatus by vm.cameraStatus.collectAsStateWithLifecycle()
    val stats by vm.cameraStats.collectAsStateWithLifecycle()
    var viewSize by remember { mutableStateOf(IntSize.Zero) }
    var tap by remember { mutableStateOf<Offset?>(null) }
    val info = ui.camera
    val activeSize = camStatus.activeMode?.size
    val rotation = stats?.rotationDeg
        ?: info?.let { OverlayGeometry.imageRotation(it.sensorOrientation, ui.displayRotationDeg, it.isFront) } ?: 0
    val mirror = info?.isFront == true

    DisposableEffect(Unit) {
        onDispose { vm.setPreviewTexture(null) }
    }
    LaunchedEffect(tap) {
        if (tap != null) {
            delay(1200)
            tap = null
        }
    }

    Box(
        modifier
            // La TextureView agrandie (recadrage centré) ne doit pas déborder de sa zone.
            .clipToBounds()
            .background(Color.Black)
            .onSizeChanged { viewSize = it }
            .pointerInput(activeSize, rotation, mirror, viewSize) {
                detectTapGestures { o ->
                    val sz = activeSize ?: return@detectTapGestures
                    if (viewSize.width == 0) return@detectTapGestures
                    val p = OverlayGeometry.viewToImage(
                        Pt(o.x.toDouble(), o.y.toDouble()), sz.width.toDouble(), sz.height.toDouble(),
                        rotation, mirror, viewSize.width.toDouble(), viewSize.height.toDouble(),
                    )
                    if (p.x in 0.0..sz.width.toDouble() && p.y in 0.0..sz.height.toDouble()) {
                        tap = o
                        vm.focusAt(p.x, p.y)
                    }
                }
            },
    ) {
        if (!ui.userPaused) {
            AndroidView(
                modifier = Modifier.fillMaxSize(),
                factory = { ctx ->
                    TextureView(ctx).apply {
                        surfaceTextureListener = object : TextureView.SurfaceTextureListener {
                            override fun onSurfaceTextureAvailable(st: SurfaceTexture, w: Int, h: Int) = vm.setPreviewTexture(st)
                            override fun onSurfaceTextureSizeChanged(st: SurfaceTexture, w: Int, h: Int) = Unit
                            override fun onSurfaceTextureDestroyed(st: SurfaceTexture): Boolean {
                                vm.setPreviewTexture(null)
                                return true
                            }
                            override fun onSurfaceTextureUpdated(st: SurfaceTexture) = Unit
                        }
                    }
                },
                update = { tv ->
                    val ps = camStatus.previewSize
                    val w = tv.width.toDouble()
                    val h = tv.height.toDouble()
                    if (ps != null && info != null && w > 0 && h > 0) {
                        val t = OverlayGeometry.textureTransform(
                            ps.width.toDouble(), ps.height.toDouble(), info.sensorOrientation,
                            ui.displayRotationDeg, w, h,
                        )
                        val m = Matrix()
                        val cx = (w / 2).toFloat()
                        val cy = (h / 2).toFloat()
                        m.postScale(t.sx.toFloat(), t.sy.toFloat(), cx, cy)
                        m.postRotate(t.angleDeg, cx, cy)
                        m.postScale(t.scale.toFloat(), t.scale.toFloat(), cx, cy)
                        tv.setTransform(m)
                    }
                },
            )
        }

        // Quadrilatère de l'écran détecté (coins du plan Y transformés vers la vue).
        Canvas(Modifier.fillMaxSize()) {
            val s = snap ?: return@Canvas
            val sc = s.screen
            val age = sc.lastLockAgeMs ?: return@Canvas
            if (age > 3_000) return@Canvas
            val pts = OverlayGeometry.quadToView(
                sc.quad, sc.imageWidth, sc.imageHeight, rotation, mirror,
                size.width.toDouble(), size.height.toDouble(),
            ) ?: return@Canvas
            val color = if (sc.locked) VqColors.Locked else VqColors.Partial.copy(alpha = 0.7f)
            val path = Path().apply {
                moveTo(pts[0].x.toFloat(), pts[0].y.toFloat())
                for (i in 1..3) lineTo(pts[i].x.toFloat(), pts[i].y.toFloat())
                close()
            }
            drawPath(
                path, color,
                style = Stroke(width = 4f, pathEffect = if (sc.locked) null else PathEffect.dashPathEffect(floatArrayOf(18f, 12f))),
            )
            // Coin haut-gauche de l'écran émetteur (marqueur 0) : repère d'orientation.
            drawCircle(color, radius = 10f, center = Offset(pts[0].x.toFloat(), pts[0].y.toFloat()))
            for (i in 1..3) drawCircle(color, radius = 5f, center = Offset(pts[i].x.toFloat(), pts[i].y.toFloat()))
        }
        tap?.let { t ->
            Canvas(Modifier.fillMaxSize()) {
                drawCircle(Color.White, radius = 48f, center = t, style = Stroke(width = 3f))
            }
        }

        // Bandeau d'état superposé.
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
            val f = snap?.frames
            // FPS natif affiché seulement pendant une capture réelle (pas de valeur figée en pause).
            val fps = if (camStatus.phase == CameraPhase.RUNNING && !ui.userPaused) f?.fpsCaptureSensor5s else null
            Text(
                "${Format.number(fps)} i/s",
                color = Color.White,
                style = MaterialTheme.typography.labelLarge,
                fontFamily = FontFamily.Monospace,
            )
        }
        val message = when {
            ui.userPaused -> "En pause : caméra relâchée."
            ui.busy != null -> ui.busy
            ui.engineError != null -> null
            !ui.permissionGranted -> "Permission caméra requise."
            camStatus.phase == CameraPhase.ERROR -> "Caméra : ${camStatus.error}"
            camStatus.phase == CameraPhase.OPENING || camStatus.phase == CameraPhase.CONFIGURING -> "Caméra : ${camStatus.phase.label}…"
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
private fun CapturePanel(vm: AppViewModel, ui: UiState, snap: Snapshot?, modifier: Modifier) {
    val camStatus by vm.cameraStatus.collectAsStateWithLifecycle()
    val stats by vm.cameraStats.collectAsStateWithLifecycle()
    Column(
        modifier
            .background(MaterialTheme.colorScheme.background)
            .verticalScroll(rememberScrollState())
            .padding(10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = { vm.togglePause() }, enabled = ui.engineOpen) {
                Text(if (ui.userPaused) "Reprendre" else "Pause")
            }
            OutlinedButton(onClick = { vm.leaveCapture() }) { Text("Quitter") }
            if (snap?.state == "FINAL_VERIFY") {
                FilledTonalButton(onClick = { vm.finalizeNow() }, enabled = ui.busy == null) { Text("Vérifier") }
            }
        }
        ui.engineError?.let { Text("Session native : $it", color = VqColors.Error, style = MaterialTheme.typography.bodySmall) }
        MessageLine(ui)
        camStatus.note?.let { Text(it, color = VqColors.Warning, style = MaterialTheme.typography.bodySmall) }
        if (snap == null) {
            Text(if (ui.engineOpen) "En attente du premier instantané…" else "Session native fermée.", color = VqColors.Muted)
            return@Column
        }
        snap.error?.let { Text("Erreur : $it", color = VqColors.Error, style = MaterialTheme.typography.bodySmall) }
        snap.backgroundError?.let { Text("Dernier échec en arrière-plan : $it", color = VqColors.Warning, style = MaterialTheme.typography.bodySmall) }
        snap.lastRejection?.let { Text("Manifeste refusé : $it", color = VqColors.Warning, style = MaterialTheme.typography.bodySmall) }

        // Conseils de cadrage.
        val advice = Advice.of(snap)
        if (advice.isNotEmpty()) {
            Surface(color = VqColors.Warning.copy(alpha = 0.12f), shape = RoundedCornerShape(8.dp)) {
                Column(Modifier.padding(8.dp)) {
                    advice.forEach { Text("• $it", color = VqColors.Warning, style = MaterialTheme.typography.bodySmall) }
                }
            }
        }

        // Fichier et progression (octets prouvés par Merkle uniquement).
        val m = snap.manifest
        val p = snap.progress
        SectionCard(if (m != null) m.safeName else "Fichier") {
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
                    KeyValue("Vérifié", "${Format.bytes(p.verifiedBytes)} / ${Format.bytes(p.fileSize)} (${Format.percent(p.fraction)})")
                }
                val c = snap.chunks
                KeyValue("Chunks", "${c.verified} vérifiés / ${m.chunkCount} — ${c.partial} partiels, ${c.decoding} en décodage, ${c.quarantined} en quarantaine")
                ChunkMap(snap.chunkMap)
            }
        }

        // Débits (unités explicites ; débit utile = octets vérifiés).
        SectionCard("Débit") {
            val t = snap.throughput
            KeyValue("Utile instantané (5 s)", Format.rate(t.verifiedBytesPerS5s))
            KeyValue("Utile moyen (temps actif)", Format.rate(t.verifiedBytesPerSAvg))
            KeyValue("Fragments nouveaux (5 s)", Format.rate(t.newFragmentBytesPerS5s))
            KeyValue("Symboles nouveaux (5 s)", "${Format.number(t.newSymbolsPerS5s)} /s")
            KeyValue("Temps actif", Format.duration(snap.time.sessionActiveMs ?: snap.time.activeMs))
            val remaining = p?.let { it.fileSize - it.verifiedBytes }
            KeyValue("Temps restant (estimation)", if (m == null) "—" else Format.eta(remaining, t.verifiedBytesPerSAvg))
            if ((t.resumedVerifiedBytes ?: 0) > 0) {
                KeyValue("Repris du disque", Format.bytes(t.resumedVerifiedBytes))
            }
            Text(
                "Le débit instantané varie en dents de scie : un chunk de 256 Kio n'est compté qu'une fois prouvé.",
                style = MaterialTheme.typography.labelSmall,
                color = VqColors.Muted,
            )
        }

        // Alignement, contraste, voies.
        SectionCard("Écran émetteur et voies") {
            val sc = snap.screen
            KeyValue("Accroché", if (sc.locked) "oui" else "non", if (sc.locked) VqColors.Locked else VqColors.Warning)
            KeyValue("Marqueurs d'angle", Advice.markerCount(sc.markersMask)?.let { "$it / 4" } ?: "—")
            KeyValue("Résidu de reprojection", sc.residualRmsPx?.let { "${Format.number(it, 2)} px" } ?: "—")
            KeyValue("Macro-cellule projetée", sc.macroCellPx?.let { "${Format.number(it, 1)} px capteur" } ?: "—")
            KeyValue("Contraste B", Format.number(snap.laneB?.contrast, 3))
            KeyValue("Voies actives", snap.activeLanes.joinToString(" ").ifEmpty { "aucune" })
            LaneTable(snap.lanes)
        }

        SectionCard("Caméra et traitement") {
            val f = snap.frames
            KeyValue("Mode obtenu", camStatus.activeMode?.label ?: camStatus.phase.label)
            KeyValue("FPS capteur / traitement (5 s)", "${Format.number(f.fpsCaptureSensor5s)} / ${Format.number(f.fpsProcessing5s)} i/s")
            KeyValue("Démodulation (moy. 5 s / max)", "${Format.number(f.procMsAvg5s, 1)} / ${Format.number(f.procMsMax, 1)} ms")
            KeyValue("Pose réelle", Format.exposure(stats?.lastMeta?.exposureNs))
            KeyValue("ISO réel", stats?.lastMeta?.iso?.toString() ?: "—")
            stats?.cap?.let { c ->
                if (c.phase != CapPhase.OFF) {
                    KeyValue(
                        "Plafond de pose",
                        c.phase.label + (c.capNs?.let { " — ${Format.exposure(it)}" } ?: "") +
                            (if (c.hold) " (figée, écran accroché)" else "") +
                            if (c.isoLimited) " (ISO en butée)" else "",
                        if (c.phase == CapPhase.UNSUPPORTED) VqColors.Warning else Color.Unspecified,
                    )
                    c.note?.let { Text(it, color = VqColors.Warning, style = MaterialTheme.typography.labelSmall) }
                }
            }
            KeyValue(
                "AE / AWB / AF",
                "${CamConst.aeName(stats?.lastMeta?.aeState)} / ${CamConst.awbName(stats?.lastMeta?.awbState)} / ${CamConst.afName(stats?.lastMeta?.afState)}",
            )
            KeyValue(
                "Verrous AE / AWB / AF",
                listOf(stats?.aeLocked, stats?.awbLocked, stats?.focusLocked).joinToString(" / ") { if (it == true) "oui" else "non" },
            )
            KeyValue("Images traitées", "${f.processed} (${f.locked} avec écran)")
            KeyValue("Images abandonnées (retard)", "${stats?.imagesDroppedLate ?: 0} app · ${f.busyDropped} natif")
            KeyValue("Statut thermique", AppViewModel.thermalName(ui.thermalStatus))
            if (ui.traceFile != null) KeyValue("Trace JSONL", ui.traceFile)
            snap.frameDump?.let { d ->
                KeyValue(
                    "Images caméra enregistrées",
                    "${d.written} / ${d.maxFrames}" + (if (d.droppedFull > 0) " (${d.droppedFull} sautées)" else "") +
                        if (d.limitReached) " — plafond atteint" else "",
                    if (d.error != null) VqColors.Error else Color.Unspecified,
                )
            }
        }
        Text(
            "Avertissement : l'écran émetteur affiche des motifs qui changent rapidement. Inutile de le fixer : " +
                "détournez le regard, faites des pauses, baissez sa luminosité si besoin.",
            style = MaterialTheme.typography.labelSmall,
            color = VqColors.Muted,
        )
        Spacer(Modifier.height(16.dp))
    }
}

@Composable
private fun ConfirmDialog(vm: AppViewModel, ui: UiState, m: ManifestView) {
    LaunchedEffect(m.manifestId) { vm.refreshStorage() }
    val required = m.requiredDiskBytes
    val enough = required == null || ui.freeBytes < 0 || required <= ui.freeBytes
    AlertDialog(
        onDismissRequest = {},
        title = { Text("Recevoir ce fichier ?") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(m.safeName, fontWeight = FontWeight.Bold, style = MaterialTheme.typography.titleMedium)
                KeyValue("Taille", "${Format.bytes(m.fileSize)} (${Format.exactBytes(m.fileSize)})")
                KeyValue("Chunks", m.chunkCount.toString())
                KeyValue("Espace requis", Format.bytes(required))
                KeyValue("Espace libre", Format.bytes(ui.freeBytes.takeIf { it >= 0 }), if (enough) Color.Unspecified else VqColors.Error)
                ui.settings.storageCapBytes?.let { KeyValue("Plafond réglé", Format.bytes(it)) }
                Text("SHA-256 annoncé :", style = MaterialTheme.typography.labelSmall, color = VqColors.Muted)
                Text(Format.groupedHex(m.fileSha256), fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.labelSmall)
                if (m.resumable) Text("Une session existe : les chunks déjà vérifiés seront conservés.", color = VqColors.Verified)
                if (!enough) Text("Espace insuffisant pour ce fichier et ses données temporaires.", color = VqColors.Error)
                Text(
                    "Rien n'est écrit avant votre accord. Le fichier restera dans le stockage privé ; il ne sera " +
                        "ni ouvert ni exécuté automatiquement.",
                    style = MaterialTheme.typography.labelSmall,
                    color = VqColors.Muted,
                )
                ui.actionError?.let { Text(it, color = VqColors.Error) }
            }
        },
        confirmButton = { TextButton(onClick = { vm.confirm(m.manifestId) }) { Text("Accepter et recevoir") } },
        dismissButton = { TextButton(onClick = { vm.reject(m.manifestId) }) { Text("Refuser") } },
    )
}

@Composable
private fun FlickerDialog(onAck: () -> Unit) {
    AlertDialog(
        onDismissRequest = {},
        title = { Text("Avertissement de scintillement") },
        text = {
            Text(
                "L'écran émetteur affiche des motifs gris qui changent jusqu'à 20 fois par seconde. Les personnes " +
                    "sensibles aux lumières clignotantes (épilepsie photosensible) doivent éviter de le regarder. " +
                    "Le téléphone n'a pas besoin que vous fixiez l'écran : posez-le, détournez le regard et faites des pauses. " +
                    "La capture s'arrête dès que vous appuyez sur Pause ou Quitter.",
            )
        },
        confirmButton = { TextButton(onClick = onAck) { Text("J'ai compris") } },
    )
}
