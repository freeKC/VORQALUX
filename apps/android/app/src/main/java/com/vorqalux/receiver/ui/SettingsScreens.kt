package com.vorqalux.receiver.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vorqalux.receiver.camera.CamConst
import com.vorqalux.receiver.camera.CameraInfo
import com.vorqalux.receiver.camera.CapPhase
import com.vorqalux.receiver.camera.CapStatus
import com.vorqalux.receiver.camera.CaptureModes
import com.vorqalux.receiver.camera.ExposureCapController
import com.vorqalux.receiver.camera.ManualExposure
import com.vorqalux.receiver.camera.ReceptionMode
import com.vorqalux.receiver.core.Format
import com.vorqalux.receiver.core.FrameDumpView
import com.vorqalux.receiver.core.FunnelTable
import com.vorqalux.receiver.core.TileView
import com.vorqalux.receiver.engine.FrameDumps
import com.vorqalux.receiver.engine.NativeLoad
import com.vorqalux.receiver.engine.StorageCaps
import java.io.File

@Composable
private fun Choice(label: String, selected: Boolean, enabled: Boolean = true, detail: String? = null, onClick: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .selectable(selected = selected, enabled = enabled, role = Role.RadioButton, onClick = onClick)
            .padding(vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        RadioButton(selected = selected, onClick = null, enabled = enabled)
        Column(Modifier.padding(start = 8.dp)) {
            Text(label, style = MaterialTheme.typography.bodyMedium, color = if (enabled) MaterialTheme.colorScheme.onSurface else VqColors.Muted)
            detail?.let { Text(it, style = MaterialTheme.typography.labelSmall, color = VqColors.Muted) }
        }
    }
}

@Composable
fun SettingsScreen(vm: AppViewModel, ui: UiState) {
    val s = ui.settings
    val cam = ui.camera
    var traceToExport by remember { mutableStateOf<File?>(null) }
    val traceLauncher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/x-ndjson")) { uri ->
        val f = traceToExport
        if (uri != null && f != null) vm.exportTrace(f, uri)
        traceToExport = null
    }
    Column(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing),
    ) {
        ScreenHeader("Réglages", onBack = { vm.navigate(Screen.HOME) })
        Column(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 12.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            MessageLine(ui)
            SectionCard("Mode de réception (récepteur uniquement)") {
                for (m in ReceptionMode.entries) {
                    val enabled = m != ReceptionMode.MANUAL || cam?.manualSensor == true
                    Choice(
                        m.label, s.receptionMode == m, enabled,
                        if (enabled) m.description else "${m.description} Indisponible : MANUAL_SENSOR non annoncé.",
                    ) { vm.updateSettings { it.copy(receptionMode = m) } }
                }
                Text(
                    "Aucun mode ne modifie l'émetteur : il ne reçoit jamais rien de ce téléphone.",
                    style = MaterialTheme.typography.labelSmall,
                    color = VqColors.Muted,
                )
            }

            SectionCard("Caméra") {
                if (ui.cameras.isEmpty()) Text("Aucune caméra énumérée.", color = VqColors.Muted)
                val def = CameraInfo.defaultCamera(ui.cameras)
                for (c in ui.cameras) {
                    val selected = (s.cameraId ?: def?.id) == c.id
                    Choice(
                        c.title + if (c.id == def?.id) " — principale" else "",
                        selected,
                        c.modes.isNotEmpty(),
                        "${c.modes.size} mode(s) compatible(s), niveau ${CameraInfo.hardwareLevelName(c.hardwareLevel)}",
                    ) { vm.updateSettings { it.copy(cameraId = if (c.id == def?.id) null else c.id) } }
                }
            }

            SectionCard("Résolution et cadence") {
                val modes = cam?.modes.orEmpty()
                if (modes.isEmpty()) Text("Aucun mode 720p/1080p/2160p à 30/60 i/s annoncé par cette caméra.", color = VqColors.Warning)
                val forced = s.receptionMode == ReceptionMode.STABLE || s.receptionMode == ReceptionMode.TURBO
                val current = ui.captureMode
                for (m in modes) {
                    Choice(
                        m.label + if (m.id == CaptureModes.DEFAULT_ID) " (défaut)" else "",
                        current?.id == m.id,
                        !forced,
                        "durée minimale ${Format.nanosAsMs(m.minFrameDurationNs)}, plage AE ${m.aeRange}",
                    ) { vm.updateSettings { it.copy(modeId = m.id) } }
                }
                if (forced) {
                    Text("Imposé par le mode ${s.receptionMode.label}.", style = MaterialTheme.typography.labelSmall, color = VqColors.Muted)
                }
            }

            if (s.receptionMode == ReceptionMode.MANUAL && cam != null) {
                SectionCard("Exposition manuelle") {
                    val frame = ui.captureMode?.frameDurationNs ?: 33_333_333L
                    val valid = ManualExposure.valid(cam.exposureRangeNs?.first, cam.exposureRangeNs?.second, frame)
                    if (valid.isEmpty()) Text("Aucun temps d'exposition candidat dans la plage annoncée.", color = VqColors.Warning)
                    for (e in valid) {
                        Choice(Format.exposure(e), s.manualExposureNs == e) {
                            vm.updateSettings { it.copy(manualExposureNs = e) }
                        }
                    }
                    Text(
                        "ISO : le plus bas conservant la luminosité mesurée par l'auto-exposition (plage annoncée " +
                            "${cam.isoRange?.let { "${it.first}–${it.second}" } ?: "—"}). Les valeurs EFFECTIVES sont affichées pendant la capture.",
                        style = MaterialTheme.typography.labelSmall,
                        color = VqColors.Muted,
                    )
                }
            }

            if (s.receptionMode != ReceptionMode.MANUAL) {
                SectionCard("Plafond de pose (modes ${ReceptionMode.AUTO.label}, ${ReceptionMode.STABLE.label}, ${ReceptionMode.TURBO.label})") {
                    val manualOk = cam?.manualSensor == true
                    val range = cam?.exposureRangeNs
                    for (c in ExposureCapController.OPTIONS_NS) {
                        val auto = c == ExposureCapController.AUTO_CAP_NS
                        val inRange = c == null || auto || range == null || c in range.first..range.second
                        val label = when {
                            c == null -> "Désactivé (auto-exposition libre)"
                            auto -> "Automatique selon le secteur : 1/100 s (50 Hz) ou 1/120 s (60 Hz)"
                            else -> Format.exposure(c)
                        } + if (c == ExposureCapController.DEFAULT_CAP_NS) " (défaut)" else ""
                        Choice(label, s.exposureCapNs == c, c == null || (manualOk && inRange)) {
                            vm.updateSettings { it.copy(exposureCapNs = c) }
                        }
                    }
                    Text(
                        "L'auto-exposition mesure d'abord la scène ; la pose est ensuite limitée à cette valeur, compensée par " +
                            "la sensibilité (ISO) puis réajustée sur la luminosité mesurée. Une pose courte évite de mélanger " +
                            "deux états de l'écran émetteur (50 ms chacun) et réduit le flou de bougé. En automatique, le " +
                            "plafond est un multiple de la demi-période du secteur (scintillement des éclairages), déduit de " +
                            "la caméra ou des poses choisies par l'auto-exposition ; à défaut 1/100 s. Une fois l'écran émetteur " +
                            "accroché, la pose est figée comme l'était le verrou d'exposition. " +
                            if (manualOk) "Les valeurs réellement appliquées sont affichées pendant la capture et dans Diagnostics." else
                                "Indisponible sur cette caméra (MANUAL_SENSOR non annoncé) : l'auto-exposition reste libre.",
                        style = MaterialTheme.typography.labelSmall,
                        color = VqColors.Muted,
                    )
                }
            }

            SectionCard("Stockage") {
                Text("Espace libre réel : ${Format.bytes(ui.freeBytes.takeIf { it >= 0 })} sur ${Format.bytes(ui.totalBytes.takeIf { it >= 0 })}", style = MaterialTheme.typography.bodySmall)
                Text("Plafond pour les sessions :", style = MaterialTheme.typography.bodySmall)
                for (cap in StorageCaps.OPTIONS) {
                    Choice(if (cap == null) "Espace libre disponible" else Format.bytes(cap), s.storageCapBytes == cap) {
                        vm.updateSettings { it.copy(storageCapBytes = cap) }
                    }
                }
                Text(
                    "Le budget transmis au cœur natif est le minimum du plafond et de l'espace libre au début de la session.",
                    style = MaterialTheme.typography.labelSmall,
                    color = VqColors.Muted,
                )
                OutlinedButton(onClick = { vm.navigate(Screen.SESSIONS) }) { Text("Gérer / supprimer les sessions") }
            }

            SectionCard("Traces de diagnostic (JSONL, locales)") {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .toggleable(value = s.traceEnabled, role = Role.Switch) { v -> vm.updateSettings { it.copy(traceEnabled = v) } },
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("Enregistrer une trace pendant la réception", Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                    Switch(checked = s.traceEnabled, onCheckedChange = null)
                }
                Text(
                    "Désactivé par défaut. Une ligne par seconde (états, compteurs, débits) ; ni contenu de fichier ni chemin. " +
                        "Rien n'est envoyé : l'export se fait vers l'emplacement que vous choisissez.",
                    style = MaterialTheme.typography.labelSmall,
                    color = VqColors.Muted,
                )
                for (f in ui.traceFiles.take(5)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("${f.name} (${Format.bytes(f.length())})", Modifier.weight(1f), style = MaterialTheme.typography.labelSmall)
                        OutlinedButton(onClick = {
                            traceToExport = f
                            traceLauncher.launch(f.name)
                        }) { Text("Exporter") }
                    }
                }
                if (ui.traceFiles.isNotEmpty()) {
                    OutlinedButton(onClick = { vm.deleteTraces() }) { Text("Supprimer les traces") }
                }
            }

            SectionCard("Enregistrer des images caméra (diagnostic, local)") {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .toggleable(value = s.frameDumpEnabled, role = Role.Switch) { v -> vm.updateSettings { it.copy(frameDumpEnabled = v) } },
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("Enregistrer des images caméra", Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                    Switch(checked = s.frameDumpEnabled, onCheckedChange = null)
                }
                Text("Une image démodulée sur :", style = MaterialTheme.typography.bodySmall)
                for (n in FrameDumps.EVERY_N_OPTIONS) {
                    Choice(if (n == 1) "chaque image" else "1 sur $n", s.frameDumpEveryN == n) {
                        vm.updateSettings { it.copy(frameDumpEveryN = n) }
                    }
                }
                Text("Nombre maximal d'images par réception :", style = MaterialTheme.typography.bodySmall)
                val size = ui.captureMode?.size
                for (m in FrameDumps.MAX_OPTIONS) {
                    Choice(
                        "$m images",
                        s.frameDumpMax == m,
                        detail = size?.let { "au plus ${Format.bytes(FrameDumps.maxBytes(it.width, it.height, m))} en ${it.width}×${it.height}" },
                    ) { vm.updateSettings { it.copy(frameDumpMax = m) } }
                }
                Text(
                    "Désactivé par défaut. Images PGM (plan de luminance) et index frames.jsonl (pose, ISO, résultat de " +
                        "démodulation) dans le stockage privé : diagnostics/frames/<horodatage>/. Les images montrent ce que " +
                        "voit la caméra, donc l'écran émetteur. Rien n'est envoyé ; rapatriement par câble (tools/pull-frames.sh) " +
                        "ou suppression ci-dessous. Plafonds stricts : 1 Gio par enregistrement, 2 Gio pour l'ensemble des " +
                        "enregistrements présents, et 1 Gio d'espace libre laissé aux réceptions (sinon l'enregistrement " +
                        "n'est pas démarré). Une image est sautée si l'écriture prend du retard, jamais la réception.",
                    style = MaterialTheme.typography.labelSmall,
                    color = VqColors.Muted,
                )
                val total = ui.frameDumps.sumOf { it.bytes }
                Text(
                    "Enregistrements présents : ${ui.frameDumps.size} (${ui.frameDumps.sumOf { it.frames }} images, ${Format.bytes(total)})",
                    style = MaterialTheme.typography.bodySmall,
                )
                for (d in ui.frameDumps.take(5)) {
                    Text("${d.name} : ${d.frames} images, ${Format.bytes(d.bytes)}", style = MaterialTheme.typography.labelSmall)
                }
                if (ui.frameDumps.isNotEmpty()) {
                    OutlinedButton(onClick = { vm.deleteFrameDumps() }) { Text("Supprimer les images enregistrées") }
                }
            }

            SectionCard("Confort") {
                OutlinedButton(onClick = { vm.updateSettings { it.copy(flickerWarningAcknowledged = false) } }) {
                    Text("Réafficher l'avertissement de scintillement")
                }
            }
        }
    }
}

@Composable
fun DiagnosticsScreen(vm: AppViewModel, ui: UiState) {
    val snap by vm.snapshot.collectAsStateWithLifecycle()
    val stats by vm.cameraStats.collectAsStateWithLifecycle()
    val camStatus by vm.cameraStatus.collectAsStateWithLifecycle()
    Column(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing),
    ) {
        ScreenHeader("Diagnostics", onBack = { vm.navigate(Screen.HOME) }, trailing = {
            OutlinedButton(onClick = { vm.refreshCameras() }) { Text("Relire") }
        })
        SelectionContainer {
            Column(
                Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 12.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                SectionCard("Cœur natif (libvq_ffi.so)") {
                    when (val n = ui.native) {
                        is NativeLoad.Ok -> {
                            KeyValue("Version", "${n.version.crateName} ${n.version.version}")
                            KeyValue("Interface (abi)", n.version.abi.toString())
                            KeyValue("Cible", "${n.version.targetArch} / ${n.version.targetOs} (${n.version.buildProfile})")
                            KeyValue("Profil / format", "${n.version.profile} / ${n.version.packetFormat}")
                        }
                        is NativeLoad.Failed -> Text(n.reason, color = VqColors.Error)
                        null -> Text("chargement…")
                    }
                    KeyValue("Statut thermique", "${AppViewModel.thermalName(ui.thermalStatus)} (${ui.thermalStatus})")
                    KeyValue("Stockage privé libre", Format.bytes(ui.freeBytes.takeIf { it >= 0 }))
                    KeyValue("Rotation d'affichage", "${ui.displayRotationDeg}°")
                    KeyValue("Permission CAMERA", if (ui.permissionGranted) "accordée" else "non accordée")
                }

                SectionCard("Mode réellement obtenu") {
                    KeyValue("Caméra", camStatus.cameraId ?: "—")
                    KeyValue("Phase", camStatus.phase.label)
                    KeyValue("Mode demandé", camStatus.requestedMode?.label ?: "—")
                    KeyValue("Mode obtenu", camStatus.activeMode?.label ?: "—")
                    KeyValue("Aperçu", camStatus.previewSize?.toString() ?: "—")
                    camStatus.error?.let { KeyValue("Erreur", it, VqColors.Error) }
                    camStatus.note?.let { KeyValue("Note", it, VqColors.Warning) }
                    val st = stats
                    if (st != null) {
                        val e = st.effective
                        val m = st.lastMeta
                        KeyValue("Cadence caméra mesurée", "${Format.number(st.cameraFps)} i/s (résultats de capture)")
                        KeyValue("Plage AE effective", e?.aeTargetFps?.toString() ?: "—")
                        KeyValue("Pose réelle (résultat de capture)", Format.exposure(m?.exposureNs))
                        KeyValue("ISO réel", m?.iso?.toString() ?: "—")
                        CapLines(st.cap)
                        KeyValue("Luminance moyenne (plan Y)", st.lastLuma?.let { "${Format.number(it, 0)} / 255" } ?: "—")
                        KeyValue("Durée d'image effective", Format.nanosAsMs(m?.frameDurationNs))
                        KeyValue("Rolling shutter skew", Format.nanosAsMs(m?.rollingShutterSkewNs))
                        KeyValue("Distance de mise au point", m?.focusDistanceDiopters?.let { "${Format.number(it.toDouble(), 2)} dioptries" } ?: "—")
                        KeyValue("États AE / AWB / AF", "${CamConst.aeName(m?.aeState)} / ${CamConst.awbName(m?.awbState)} / ${CamConst.afName(m?.afState)}")
                        KeyValue("Modes AE / AF", "${e?.aeMode?.let { if (it == 0) "OFF" else "ON ($it)" } ?: "—"} / ${e?.afMode?.let { CameraInfo.afModeName(it) } ?: "—"}")
                        KeyValue("Verrous AE / AWB (résultat)", "${e?.aeLock ?: "—"} / ${e?.awbLock ?: "—"}")
                        KeyValue("Réduction de bruit / contours", "${e?.noiseReductionMode?.let { CameraInfo.offFastHqName(it) } ?: "—"} / ${e?.edgeMode?.let { CameraInfo.offFastHqName(it) } ?: "—"}")
                        KeyValue("OIS / stabilisation vidéo", "${e?.oisMode?.let { if (it == 0) "OFF" else "ON" } ?: "—"} / ${e?.videoStabilizationMode?.let { CameraInfo.stabilizationName(it) } ?: "—"}")
                        KeyValue("Flash / zoom", "${e?.flashMode?.let { if (it == 0) "OFF" else "ACTIF ($it)" } ?: "—"} / ${e?.zoomRatio?.let { "×" + Format.number(it.toDouble(), 2) } ?: "—"}")
                        KeyValue("Manuel appliqué", if (st.manualApplied) "oui : ${Format.exposure(st.manualExposureNs)}, ISO ${st.manualIso}" else "non")
                        KeyValue("Rotation passée au natif", "${st.rotationDeg}°")
                        st.cropRect?.let { KeyValue("Recadrage image", it) }
                        KeyValue("Résultats de capture", st.captureResults.toString())
                        KeyValue("Échecs / tampons perdus", "${st.captureFailures} / ${st.buffersLost}")
                        KeyValue("Images acquises", st.imagesAcquired.toString())
                        KeyValue("Images abandonnées (retard)", st.imagesDroppedLate.toString())
                        KeyValue("Erreurs d'acquisition", st.acquireErrors.toString())
                        KeyValue("Images remises au natif", st.framesSubmitted.toString())
                        KeyValue("Sans métadonnées associées", st.metaUnmatched.toString())
                        KeyValue("Codes de retour", st.returnCodes.entries.joinToString { "${it.key}=${it.value}" }.ifEmpty { "—" })
                        KeyValue("Dernier appel JNI", st.lastJniCallMs?.let { "${Format.number(it, 2)} ms" } ?: "—")
                    }
                }

                snap?.let { s ->
                    SectionCard("Entonnoir (de la capture aux octets prouvés)") {
                        FunnelRowsTable(FunnelTable.rates(s), "Débit", FunnelTable.instantHeader(s))
                        FunnelRowsTable(FunnelTable.yields(s), "Rendement", FunnelTable.instantHeader(s))
                        Text(
                            FunnelTable.spans(s) + ". " + FunnelTable.legend(s),
                            style = MaterialTheme.typography.labelSmall,
                            color = VqColors.Muted,
                        )
                    }
                    SectionCard("Réception native (instantané)") {
                        val f = s.frames
                        KeyValue("État / brut", "${s.state} / ${s.rxState}")
                        KeyValue("Images traitées / verrouillées", "${f.processed} / ${f.locked}")
                        KeyValue("Sans écran / invalides", "${f.noScreen} / ${f.invalid}")
                        KeyValue("Abandonnées (occupé / file)", "${f.busyDropped} / ${f.backlogDropped}")
                        KeyValue("Paquets abandonnés (file)", f.packetsBacklogDropped.toString())
                        KeyValue("Trous / régressions d'horodatage", "${f.timestampGapFrames} / ${f.timestampRegressions}")
                        KeyValue("FPS traitement / capteur (5 s)", "${Format.number(f.fpsProcessing5s)} / ${Format.number(f.fpsCaptureSensor5s)}")
                        KeyValue("Démodulation moy. / 5 s / max", "${Format.number(f.procMsAvg, 2)} / ${Format.number(f.procMsAvg5s, 2)} / ${Format.number(f.procMsMax, 2)} ms")
                        KeyValue("Dernière image", "${f.lastWidth ?: "—"}×${f.lastHeight ?: "—"}, rotation ${f.lastRotationDeg ?: "—"}°")
                        s.lastFrameError?.let { KeyValue("Dernière image refusée", it, VqColors.Warning) }
                        val c = s.counters
                        if (c != null) {
                            KeyValue("Paquets CRC valides", c.packetsValid.toString())
                            KeyValue("Échecs RS/CRC", c.rsCrcFailures.toString())
                            KeyValue("Fragments nouveaux / doublons", "${c.fragmentsNew} / ${c.fragmentsDuplicate}")
                            KeyValue("Symboles nouveaux / doublons", "${c.symbolsNew} / ${c.symbolsDuplicate}")
                            KeyValue("Conflits fragments / symboles", "${c.fragmentConflicts} / ${c.symbolConflicts}")
                            KeyValue("Quarantaines", c.quarantines.toString())
                        }
                        s.storage?.let {
                            KeyValue("Temporaires disque", "${Format.bytes(it.tempDiskBytes)} / ${Format.bytes(it.tempDiskCap)}")
                            KeyValue("Symboles en pré-tampon", it.prebufferSymbols.toString())
                        }
                        s.process?.let {
                            KeyValue("Mémoire résidente", Format.bytes(it.rssBytes))
                            KeyValue("Temps CPU du processus", Format.duration(it.cpuTimeNs?.div(1_000_000)))
                        }
                        KeyValue("Écran : acquisitions / délai 1er accrochage", "${s.screen.lockAcquisitions} / ${Format.duration(s.screen.timeToLockMs)}")
                        KeyValue("Pose / ISO de la dernière image (natif)", "${Format.exposure(f.lastExposureNs)} / ${f.lastIso ?: "—"}")
                        s.frameDump?.let { FrameDumpLines(it) }
                        if (s.tiles.isNotEmpty()) TileTable(s.tiles)
                        s.rxCounters?.let { rc ->
                            Text("Compteurs du récepteur (vq-rx) :", style = MaterialTheme.typography.labelSmall, color = VqColors.Muted)
                            Text(
                                rc.entries.joinToString("\n") { "${it.key} = ${it.value}" },
                                fontFamily = FontFamily.Monospace,
                                style = MaterialTheme.typography.labelSmall,
                            )
                        }
                    }
                }

                for (c in ui.cameras) CameraCard(c)
                ui.camerasError?.let { Text(it, color = VqColors.Error) }
            }
        }
    }
}

/** Lignes d'état du plafonnement de pose (valeurs effectives, jamais demandées seulement). */
@Composable
fun CapLines(c: CapStatus) {
    KeyValue(
        "Plafond de pose",
        c.phase.label + (c.capNs?.let { " — ${Format.exposure(it)}" } ?: ""),
        when (c.phase) {
            CapPhase.CAPPED -> VqColors.Locked
            CapPhase.UNSUPPORTED -> VqColors.Warning
            else -> androidx.compose.ui.graphics.Color.Unspecified
        },
    )
    c.plan?.let { KeyValue("Pose / ISO imposés", "${Format.exposure(it.exposureNs)} / ${it.iso}" + if (c.isoLimited) " (ISO en butée)" else "") }
    if (c.aeExposureNs != null) KeyValue("Mesure de l'AE (pose × ISO)", "${Format.exposure(c.aeExposureNs)} × ${c.aeIso ?: "—"}")
    c.mains?.let { KeyValue("Plafond automatique", (it.hz?.let { hz -> "$hz Hz — " } ?: "") + it.reason) }
    if (c.phase == CapPhase.CAPPED) {
        KeyValue("Luminance cible / mesurée", "${Format.number(c.targetLuma, 0)} / ${Format.number(c.lastLuma, 0)}")
        KeyValue("Réajustements", c.adjustments.toString() + if (c.hold) " (régulation figée : écran accroché)" else "")
        KeyValue(
            "Pose réelle > plafond",
            "${c.resultsOverCap} sur ${c.resultsSinceSwitch} résultats",
            if (c.resultsOverCap > 0) VqColors.Warning else androidx.compose.ui.graphics.Color.Unspecified,
        )
    }
    c.note?.let { KeyValue("Note", it, VqColors.Warning) }
}

/** État de l'enregistreur d'images caméra (instantané natif). */
@Composable
fun FrameDumpLines(d: FrameDumpView) {
    KeyValue(
        "Images caméra enregistrées",
        "${d.written} écrites / ${d.queued} retenues (1 sur ${d.everyN}, max ${d.maxFrames})" + if (d.active) "" else " — arrêté",
    )
    KeyValue("Sautées : file pleine / plafond", "${d.droppedFull} / ${d.skippedCap}")
    KeyValue("Volume écrit", Format.bytes(d.bytesWritten) + if (d.limitReached) " (plafond atteint)" else "")
    d.dirName?.let { KeyValue("Dossier", "diagnostics/frames/$it") }
    d.error?.let { KeyValue("Erreur d'écriture", it, VqColors.Error) }
}

/** Compteurs cumulés par tuile : paquets valides / échecs RS (SNR au-dessus du seuil), par voie. */
@Composable
fun TileTable(tiles: List<TileView>) {
    val lanes = listOf("B", "H", "V", "D")
    Text("Par tuile, valides/échecs RS (sous le seuil SNR) :", style = MaterialTheme.typography.labelSmall, color = VqColors.Muted)
    Text(
        tiles.joinToString("\n") { t ->
            "T" + t.tile.toString().padStart(2, '0') + " " + lanes.indices.joinToString("  ") { l ->
                "${lanes[l]} ${t.valid.getOrNull(l) ?: 0}/${t.rsFail.getOrNull(l) ?: 0} (${t.lowSnr.getOrNull(l) ?: 0})"
            }
        },
        fontFamily = FontFamily.Monospace,
        style = MaterialTheme.typography.labelSmall,
    )
}

@Composable
private fun CameraCard(c: CameraInfo) {
    SectionCard(c.title) {
        KeyValue("Orientation capteur", "${c.sensorOrientation}°")
        KeyValue("Niveau matériel", CameraInfo.hardwareLevelName(c.hardwareLevel))
        KeyValue("Capacités", c.capabilities.joinToString { CameraInfo.capabilityName(it) })
        KeyValue("Matrice / zone active", "${c.pixelArray ?: "—"} / ${c.activeArray?.let { "${it.width()}×${it.height()}" } ?: "—"}")
        KeyValue("Plages AE (i/s)", c.aeFpsRanges.joinToString(" "))
        KeyValue("Exposition", c.exposureRangeNs?.let { "${Format.nanos(it.first)} à ${Format.nanos(it.second)}" } ?: "—")
        KeyValue("ISO", c.isoRange?.let { "${it.first} à ${it.second}" } ?: "—")
        KeyValue("Durée d'image max", Format.nanosAsMs(c.maxFrameDurationNs))
        KeyValue("Mise au point minimale", c.minFocusDistanceDiopters?.let { if (it == 0f) "focale fixe" else "${Format.number(it.toDouble(), 2)} dioptries (${Format.number(100.0 / it, 1)} cm)" } ?: "—")
        KeyValue("Focales", c.focalLengthsMm.joinToString { "${Format.number(it.toDouble(), 2)} mm" })
        KeyValue("Modes AF", c.afModes.joinToString { CameraInfo.afModeName(it) })
        KeyValue("Verrous AE / AWB", "${c.aeLockAvailable} / ${c.awbLockAvailable}")
        KeyValue("Régions AF max", c.maxAfRegions.toString())
        KeyValue("Stabilisation vidéo", c.videoStabilizationModes.joinToString { CameraInfo.stabilizationName(it) })
        KeyValue("OIS", c.oisModes.joinToString { if (it == 0) "OFF" else "ON" })
        KeyValue("Réduction de bruit", c.noiseReductionModes.joinToString { CameraInfo.offFastHqName(it) })
        KeyValue("Contours", c.edgeModes.joinToString { CameraInfo.offFastHqName(it) })
        KeyValue("Source d'horodatage", CameraInfo.timestampSourceName(c.timestampSource))
        KeyValue("Zoom (plage)", c.zoomRatioRange?.let { "${it.first} à ${it.second}" } ?: "—")
        KeyValue("Flash", if (c.flashAvailable) "présent (maintenu éteint)" else "absent")
        if (c.physicalCameraIds.isNotEmpty()) KeyValue("Caméras physiques", c.physicalCameraIds.joinToString())
        KeyValue("Clés de requête", "${c.requestKeys.size}")
        KeyValue("Haute vitesse (tailles)", c.highSpeedSizes.joinToString(" ").ifEmpty { "—" })
        Text("Modes candidats retenus : ${c.modes.joinToString { it.label }.ifEmpty { "aucun" }}", style = MaterialTheme.typography.bodySmall, color = VqColors.Accent)
        Text("Tailles YUV_420_888 (durée minimale d'image) :", style = MaterialTheme.typography.labelSmall, color = VqColors.Muted)
        Text(
            c.yuvSizes.joinToString("\n") { y ->
                val fps = if (y.minFrameDurationNs > 0) 1e9 / y.minFrameDurationNs else null
                "${y.size}  ${Format.nanosAsMs(y.minFrameDurationNs)}  (≤ ${Format.number(fps, 1)} i/s)"
            },
            fontFamily = FontFamily.Monospace,
            style = MaterialTheme.typography.labelSmall,
        )
    }
}
