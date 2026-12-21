package com.vorqalux.receiver.ui

import android.content.ActivityNotFoundException
import android.content.Intent
import android.os.Build
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vorqalux.receiver.camera.FastCameraPhase
import com.vorqalux.receiver.core.FastDisplay
import com.vorqalux.receiver.core.FastManifest
import com.vorqalux.receiver.core.FastSnapshot
import com.vorqalux.receiver.core.Format
import com.vorqalux.receiver.core.NativeCore
import com.vorqalux.receiver.start.PlainText
import com.vorqalux.receiver.start.VqBrand
import kotlinx.coroutines.delay

/**
 * Parcours simple « Recevoir » : la caméra s'ouvre tout de suite (permission demandée la première
 * fois), aucun réglage visible (réglages par défaut de la réception rapide). Chaque fichier
 * annoncé est proposé dans le panneau : « Recevoir ce fichier ? », nom et taille, « Recevoir » ou
 * « Refuser » ; la réception ne commence qu'après « Recevoir » ; « Refuser » revient à la
 * recherche et ce fichier n'est plus proposé tant que l'écran reste ouvert ; un fichier déjà
 * accepté dont la session est conservée reprend sans question ; si la place manque, le message
 * de place remplace la question ([ConsentGate]). Puis état en trois temps (recherche, réception
 * avec pourcentage, fichier reçu), puis « Terminer ». Fichier reçu : sur Android 10 et plus, il
 * est enregistré de lui-même dans Téléchargements et « Ouvrir avec » est l'action principale
 * (« Enregistrer » en repli si la copie échoue) ; sur Android 8 et 9, « Enregistrer »
 * ([ReceivedSave]). Texte ou lien reçu (ADR 0019, reconnu par le cœur à la fin) : montré comme tel
 * ([DeliveredBody]), le fichier restant enregistré comme d'habitude. Le détail technique reste
 * derrière « Détails ».
 *
 * [onExit] : quitter l'écran (appelé une fois la session fermée, tout étant durable).
 */
@Composable
fun SimpleReceiveScreen(
    fvm: FastViewModel,
    cameraId: String?,
    camerasKnown: Boolean,
    requestCameraPermission: () -> Unit,
    openAppSettings: () -> Unit,
    onExit: () -> Unit,
) {
    val ui by fvm.ui.collectAsStateWithLifecycle()
    val snap by fvm.snapshot.collectAsStateWithLifecycle()
    val cam by fvm.cameraStatus.collectAsStateWithLifecycle()
    // Sortie demandée : gardée à travers une recréation (sinon la session se rouvrirait).
    var exiting by rememberSaveable { mutableStateOf(false) }
    // Ouverture voulue : PAS gardée à travers une recréation ; après la mort du processus, le
    // modèle est neuf (aucune session) et l'écran doit rouvrir de lui-même.
    var wantStart by remember { mutableStateOf(true) }
    var askedOnce by remember { mutableStateOf(false) }

    // Ouverture automatique : permission demandée une fois, puis session et caméra ; sortie une
    // fois la session fermée.
    LaunchedEffect(ui.phase, ui.busy, ui.permissionGranted, ui.permissionDenied, cameraId, exiting, wantStart) {
        if (ui.phase != FastPhase.SETUP || ui.busy != null) return@LaunchedEffect
        if (exiting) {
            onExit()
            return@LaunchedEffect
        }
        if (!wantStart) return@LaunchedEffect
        if (!ui.permissionGranted) {
            if (!askedOnce && !ui.permissionDenied) {
                askedOnce = true
                requestCameraPermission()
            }
            return@LaunchedEffect
        }
        if (cameraId == null) return@LaunchedEffect
        wantStart = false
        fvm.start(cameraId, simple = true)
    }
    DisposableEffect(Unit) { onDispose { fvm.setPreviewTexture(null) } }

    val leave = {
        exiting = true
        if (ui.phase != FastPhase.SETUP) fvm.leave()
    }
    BackHandler(enabled = true) { leave() }

    val s = snap
    // Un fichier qui attend l'accord n'est montré que par la question ; un fichier refusé revu
    // laisse l'écran en recherche.
    val announced = SimpleReceive.announced(
        s?.manifest != null, s?.pendingManifest?.manifestId, ui.refused,
        awaitingConsent = ui.simple && s?.state == "AWAIT_CONFIRMATION",
    )
    val manualQuestion = !ui.simple && ui.phase == FastPhase.CAPTURE && s?.state == "AWAIT_CONFIRMATION" &&
        s.pendingManifest != null && s.finalFile == null
    val stage = SimpleReceive.stage(
        phase = ui.phase,
        permissionGranted = ui.permissionGranted,
        permissionDenied = ui.permissionDenied,
        hasCamera = cameraId != null,
        camerasKnown = camerasKnown,
        busy = ui.busy != null,
        startError = ui.error != null && !wantStart,
        nativeState = s?.state,
        announced = announced,
        question = ui.question != null || manualQuestion,
        cameraError = cam.phase == FastCameraPhase.ERROR,
        passed = ui.final?.passed,
        acceptFailed = ui.acceptError != null,
    )
    val retry = {
        fvm.clearMessages()
        if (ui.phase == FastPhase.SETUP) {
            wantStart = true
        } else if (stage == SimpleRxStage.CAMERA_ERROR) {
            fvm.restartCamera()
        } else {
            // Session à refaire : fermeture (tout est durable), puis nouvelle ouverture ; le même
            // fichier revu reprend où il en était.
            wantStart = true
            fvm.leave()
        }
    }

    when (stage) {
        SimpleRxStage.CAMERA_NEEDED, SimpleRxStage.CAMERA_REFUSED, SimpleRxStage.NO_CAMERA ->
            MessagePage {
                Text(
                    when (stage) {
                        SimpleRxStage.CAMERA_NEEDED -> PlainText.RX_CAMERA_NEEDED
                        SimpleRxStage.CAMERA_REFUSED -> PlainText.RX_CAMERA_REFUSED
                        else -> PlainText.RX_NO_CAMERA
                    },
                    style = MaterialTheme.typography.titleMedium,
                    textAlign = TextAlign.Center,
                )
                if (stage != SimpleRxStage.NO_CAMERA) {
                    Button(onClick = { requestCameraPermission() }, modifier = WideButton) { Text(PlainText.RX_ALLOW_CAMERA) }
                }
                if (stage == SimpleRxStage.CAMERA_REFUSED) {
                    OutlinedButton(onClick = openAppSettings, modifier = WideButton) { Text(PlainText.RX_OPEN_SETTINGS) }
                }
                OutlinedButton(onClick = { leave() }, modifier = WideButton) { Text(PlainText.CANCEL) }
            }
        SimpleRxStage.RECEIVED, SimpleRxStage.NOT_VERIFIED -> DonePage(fvm, ui, s, stage, retry, leave)
        SimpleRxStage.FAILED -> if (ui.phase == FastPhase.SETUP) {
            MessagePage {
                Text(PlainText.RX_FAILED, style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.Center)
                Button(onClick = { retry() }, modifier = WideButton) { Text(PlainText.RETRY) }
                OutlinedButton(onClick = { leave() }, modifier = WideButton) { Text(PlainText.CANCEL) }
                DetailsBlock(fvm, ui, s)
            }
        } else {
            CameraLayout(fvm, ui, s, stage, exiting, retry, leave)
        }
        else -> CameraLayout(fvm, ui, s, stage, exiting, retry, leave)
    }

    // « Recevoir ce fichier ? » est posée dans le panneau (StatusPanel). Place insuffisante :
    // message en dialogue ; « Réessayer » rouvre la session (nouveau budget disque) une fois la
    // place libérée ; le même fichier revu reprend le message si la place manque encore. Session
    // de l'écran technique ouverte avant d'arriver ici : accord manuel.
    val q = ui.question
    if (q != null && ui.phase == FastPhase.CAPTURE && q.decision == ReceiveConsent.Decision.ASK_SPACE) {
        QuestionDialog(q.manifest, q.decision, q.freeBytes, {
            wantStart = true
            fvm.closeSpaceQuestion(q.manifest.manifestId)
        }, {
            exiting = true
            fvm.closeSpaceQuestion(q.manifest.manifestId)
        })
    } else if (manualQuestion) {
        val m = s.pendingManifest
        QuestionDialog(m, null, -1, { fvm.confirm(m.manifestId) }, { leave() })
    }
}

private val WideButton = Modifier.widthIn(max = 420.dp).fillMaxWidth()

@Composable
private fun MessagePage(content: @Composable ColumnScope.() -> Unit) {
    Column(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .verticalScroll(rememberScrollState())
            .padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
    ) {
        Spacer(Modifier.height(24.dp))
        Text(PlainText.RECEIVE, style = MaterialTheme.typography.headlineSmall, color = VqBrand.PhotonBlue)
        content()
    }
}

/** Aperçu de la caméra avec cadre de visée, et panneau d'état. */
@Composable
private fun CameraLayout(
    fvm: FastViewModel,
    ui: FastUiState,
    snap: FastSnapshot?,
    stage: SimpleRxStage,
    exiting: Boolean,
    retry: () -> Unit,
    leave: () -> Unit,
) {
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing),
    ) {
        if (maxWidth > maxHeight) {
            Row(Modifier.fillMaxSize()) {
                Viewfinder(fvm, ui, stage, Modifier.weight(1f).fillMaxHeight())
                StatusPanel(fvm, ui, snap, stage, exiting, retry, leave, Modifier.width(340.dp).fillMaxHeight())
            }
        } else {
            Column(Modifier.fillMaxSize()) {
                // Portrait : l'image de la caméra (9:16) est bornée par la hauteur de la zone ;
                // près des deux tiers de l'écran lui vont, le panneau d'état défile s'il le faut.
                Viewfinder(fvm, ui, stage, Modifier.fillMaxWidth().weight(0.64f))
                StatusPanel(fvm, ui, snap, stage, exiting, retry, leave, Modifier.fillMaxWidth().weight(0.36f))
            }
        }
    }
}

@Composable
private fun Viewfinder(fvm: FastViewModel, ui: FastUiState, stage: SimpleRxStage, modifier: Modifier) {
    BoxWithConstraints(modifier.clipToBounds().background(Color.Black)) {
        // Cadre de visée posé sur l'image de la caméra elle-même (l'aperçu montre l'image
        // entière, avec des bandes noires), en retrait de 5 % : tout ce qui est dans le cadre
        // est vu par le récepteur, l'écran émetteur doit y tenir en entier, le plus grand
        // possible. Aucun cadre tant que la taille de l'aperçu n'est pas connue.
        val cam by fvm.cameraStatus.collectAsStateWithLifecycle()
        val capturing = ui.phase == FastPhase.CAPTURE && !ui.userPaused
        val frame = cam.plan?.previewSize?.takeIf { capturing }?.let { ps ->
            val (fw, fh) = OverlayGeometry.fittedSize(
                ps.width.toDouble(), ps.height.toDouble(), cam.sensorOrientation, fvm.displayRotation,
                maxWidth.value.toDouble(), maxHeight.value.toDouble(),
            )
            val inset = minOf(fw, fh) * 0.05
            Triple(fw - 2 * inset, fh - 2 * inset, inset)
        }
        if (capturing) {
            FastCameraView(fvm, Modifier.fillMaxSize())
            if (frame != null) {
                Box(
                    Modifier
                        .align(Alignment.Center)
                        .size(frame.first.dp, frame.second.dp)
                        .border(2.dp, VqBrand.PhotonBlue.copy(alpha = 0.8f), RoundedCornerShape(12.dp)),
                )
            }
        } else {
            CircularProgressIndicator(Modifier.align(Alignment.Center), color = VqBrand.PhotonBlue)
        }
        if (stage == SimpleRxStage.SEARCHING || stage == SimpleRxStage.RECEIVING || stage == SimpleRxStage.OPENING) {
            // La consigne se pose À L'INTÉRIEUR du cadre, au-dessus de son bord bas (elle le
            // chevauchait quand le cadre descendait jusqu'en bas de la zone).
            val aimBottom = frame?.let { (maxHeight.value - it.second) / 2 + 12.0 } ?: 12.0
            Text(
                PlainText.AIM,
                Modifier
                    .align(Alignment.BottomCenter)
                    .padding(start = 12.dp, end = 12.dp, bottom = aimBottom.dp)
                    .background(Color.Black.copy(alpha = 0.65f), RoundedCornerShape(8.dp))
                    .padding(horizontal = 12.dp, vertical = 6.dp),
                color = Color.White,
                style = MaterialTheme.typography.titleMedium,
            )
        }
    }
}

@Composable
private fun StatusPanel(
    fvm: FastViewModel,
    ui: FastUiState,
    snap: FastSnapshot?,
    stage: SimpleRxStage,
    exiting: Boolean,
    retry: () -> Unit,
    leave: () -> Unit,
    modifier: Modifier,
) {
    // Horloge à 1 Hz pour les conseils (aucune mesure : seulement des délais d'affichage).
    val now by produceState(System.currentTimeMillis()) {
        while (true) {
            delay(1_000)
            value = System.currentTimeMillis()
        }
    }
    var stageSince by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(stage) { stageSince = System.currentTimeMillis() }
    // Progression en temps réel (symboles collectés), rythme et signal : ReceiveMeter.
    val meter by fvm.meterView.collectAsStateWithLifecycle()
    // Question « Recevoir ce fichier ? » en cours (la place insuffisante passe par un dialogue).
    val ask = ui.question?.takeIf { stage == SimpleRxStage.QUESTION && it.decision == ReceiveConsent.Decision.ASK && !exiting }

    Column(
        modifier
            .background(VqBrand.DeepSpace)
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        val title = when {
            exiting || ui.busy?.startsWith("Fermeture") == true -> PlainText.RX_CLOSING
            else -> when (stage) {
                SimpleRxStage.OPENING -> PlainText.RX_OPENING
                SimpleRxStage.SEARCHING -> PlainText.SEARCHING
                SimpleRxStage.QUESTION ->
                    if (ui.question?.decision == ReceiveConsent.Decision.ASK_SPACE) PlainText.RX_ASK_SPACE_TITLE else PlainText.RX_ASK_TITLE
                SimpleRxStage.RECEIVING -> PlainText.RECEIVING
                SimpleRxStage.VERIFYING -> PlainText.RX_VERIFYING
                else -> PlainText.RECEIVING
            }
        }
        Text(title, style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold, color = VqBrand.LightSurface)
        val m = snap?.manifest ?: snap?.pendingManifest
        if (ask != null) {
            // Rien ne commence avant « Recevoir » ; « Refuser » revient à la recherche.
            val am = ask.manifest
            Text(
                PlainText.rxFile(am.safeName, PlainText.size(am.fileSize)),
                style = MaterialTheme.typography.titleMedium,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
            )
            if (am.fileSize > ReceiveConsent.LARGE_BYTES) {
                Text(PlainText.RX_ASK_LARGE_LINE, style = MaterialTheme.typography.bodyMedium, color = VqBrand.MutedDark)
            }
            Button(onClick = { fvm.acceptAnnounced(am.manifestId) }, modifier = Modifier.fillMaxWidth().height(52.dp)) {
                Text(PlainText.RECEIVE, style = MaterialTheme.typography.titleMedium)
            }
            OutlinedButton(onClick = { fvm.refuseAnnounced(am.manifestId) }, modifier = Modifier.fillMaxWidth()) {
                Text(PlainText.REFUSE)
            }
        } else if (snap != null && m != null && (stage == SimpleRxStage.RECEIVING || stage == SimpleRxStage.VERIFYING ||
                stage == SimpleRxStage.CAMERA_ERROR || stage == SimpleRxStage.STORAGE_LOW)
        ) {
            Text(
                PlainText.rxFile(m.safeName, PlainText.size(m.fileSize)),
                style = MaterialTheme.typography.bodyLarge,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            // Jamais 100 % avant « Fichier reçu » ; jamais de recul (ReceiveMeter).
            val pct = if (stage == SimpleRxStage.VERIFYING) 99 else meter?.percent ?: 0
            LinearProgressIndicator(
                progress = { pct / 100f },
                modifier = Modifier.fillMaxWidth().height(10.dp),
                color = VqBrand.Verified,
            )
            Text(PlainText.percent(pct), style = MaterialTheme.typography.titleLarge, color = VqBrand.VerifiedText)
            if (stage == SimpleRxStage.RECEIVING) {
                meter?.remainingS?.let { Text(PlainText.remaining(it), style = MaterialTheme.typography.bodyLarge, color = VqBrand.MutedDark) }
            }
            val resumed = (snap.throughput.resumedVerifiedBytes ?: 0L) > 0L || snap.manifest?.resumable == true
            if (resumed) Text(PlainText.RX_RESUMED, style = MaterialTheme.typography.bodyMedium, color = VqBrand.VerifiedText)
        }
        when (stage) {
            SimpleRxStage.SEARCHING -> {
                // Fichier refusé : dit en une ligne ; tant que l'émetteur l'annonce encore et que
                // le signal arrive, le conseil « Toujours rien ? » serait faux (l'écran est bien
                // capté). Signal perdu depuis 3 s (émetteur arrêté, caméra détournée) : conseil.
                val refusedSeen = snap != null && snap.state == "AWAIT_CONFIRMATION" &&
                    snap.pendingManifest?.manifestId in ui.refused && meter?.signal != RxSignal.LOST
                if (ui.refused.isNotEmpty()) {
                    Text(PlainText.RX_REFUSED_LINE, style = MaterialTheme.typography.bodyMedium, color = VqBrand.MutedDark)
                }
                if (!refusedSeen && now - stageSince > SimpleReceive.SEARCH_HINT_MS) {
                    Text(PlainText.RX_SEARCH_HINT, style = MaterialTheme.typography.bodyMedium, color = VqBrand.Warning)
                }
            }
            SimpleRxStage.RECEIVING -> when (meter?.signal) {
                RxSignal.LOST -> Text(PlainText.RX_SIGNAL_LOST, style = MaterialTheme.typography.titleMedium, color = VqBrand.Warning)
                RxSignal.FAR -> Text(PlainText.RX_GET_CLOSER, style = MaterialTheme.typography.titleMedium, color = VqBrand.Warning)
                else -> Unit
            }
            SimpleRxStage.CAMERA_ERROR -> {
                Text(PlainText.RX_CAMERA_BUSY, style = MaterialTheme.typography.bodyMedium, color = VqBrand.Error)
                Button(onClick = { retry() }, modifier = Modifier.fillMaxWidth()) { Text(PlainText.RETRY) }
            }
            SimpleRxStage.STORAGE_LOW -> {
                Text(PlainText.RX_STORAGE_LOW, style = MaterialTheme.typography.bodyMedium, color = VqBrand.Error)
                Button(onClick = { retry() }, modifier = Modifier.fillMaxWidth()) { Text(PlainText.RETRY) }
            }
            SimpleRxStage.FAILED -> {
                Text(PlainText.RX_FAILED, style = MaterialTheme.typography.bodyMedium, color = VqBrand.Error)
                Button(onClick = { retry() }, modifier = Modifier.fillMaxWidth()) { Text(PlainText.RETRY) }
            }
            else -> Unit
        }
        // « Annuler » toujours visible (la partie déjà reçue est gardée pour une reprise).
        OutlinedButton(
            onClick = { leave() },
            enabled = !exiting,
            modifier = Modifier.fillMaxWidth(),
        ) { Text(PlainText.CANCEL) }
        DetailsBlock(fvm, ui, snap)
    }
}

@Composable
private fun DonePage(
    fvm: FastViewModel,
    ui: FastUiState,
    snap: FastSnapshot?,
    stage: SimpleRxStage,
    retry: () -> Unit,
    leave: () -> Unit,
) {
    val ff = ui.final?.finalFile ?: snap?.finalFile
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null) fvm.exportTo(uri)
    }
    val context = LocalContext.current
    var openFailed by rememberSaveable { mutableStateOf(false) }
    // Android 10 et plus : copie automatique dans Téléchargements (lancée par le modèle à la fin).
    // Session ouverte par l'écran technique (accord manuel) : pas de copie automatique, « Enregistrer ».
    val downloads = ui.simple && ui.final?.passed == true && ReceivedSave.route(Build.VERSION.SDK_INT) == ReceivedSave.Route.DOWNLOADS
    val dl = ui.download
    val content = DoneContent.of(stage, ff != null, ui.final?.passed == true, ui.delivered)
    val gestures = remember(context) { SystemGestures(context) }
    MessagePage {
        if ((content == DoneContent.TEXT || content == DoneContent.LINK) && ff != null) {
            // Texte ou lien (ADR 0019) : montré d'abord ; le fichier reste enregistré comme
            // d'habitude (Téléchargements, ou « Enregistrer » sous Android 8 et 9 et en repli).
            DeliveredBody(ui.delivered, NativeCore::nativeClassifyDelivered, gestures)
            if (downloads && dl !is DownloadState.Failed) {
                val line = if (dl is DownloadState.Saved) {
                    PlainText.rxAlsoInDownloads(dl.name)
                } else {
                    val pct = (dl as? DownloadState.Running)?.let { ReceivedSave.percent(it.phase, it.done, it.total) } ?: 0
                    "${PlainText.RX_SAVING_DOWNLOADS} ${PlainText.percent(pct)}"
                }
                Text(line, style = MaterialTheme.typography.bodyMedium, color = VqBrand.MutedDark, textAlign = TextAlign.Center)
            } else {
                Text(
                    if (dl is DownloadState.Failed) ReceivedSave.failureText(dl.failure) else PlainText.RX_KEEP_FILE_LINE,
                    style = MaterialTheme.typography.bodyMedium,
                    color = if (dl is DownloadState.Failed) VqBrand.Error else VqBrand.MutedDark,
                    textAlign = TextAlign.Center,
                )
                OutlinedButton(
                    onClick = { launcher.launch(ff.safeName) },
                    enabled = ui.export !is ExportState.Running,
                    modifier = WideButton,
                ) { Text(PlainText.SAVE) }
                ExportLine(ui.export)
            }
            OutlinedButton(onClick = { leave() }, modifier = WideButton) { Text(PlainText.FINISH) }
        } else if (stage == SimpleRxStage.RECEIVED && ff != null && downloads && dl !is DownloadState.Failed) {
            Text(PlainText.RECEIVED, style = MaterialTheme.typography.headlineMedium, fontWeight = FontWeight.Bold, color = VqBrand.VerifiedText)
            if (dl is DownloadState.Saved) {
                Text(PlainText.RX_SAVED_DOWNLOADS, style = MaterialTheme.typography.titleMedium, color = VqBrand.VerifiedText, textAlign = TextAlign.Center)
                Text(PlainText.rxFile(dl.name, PlainText.size(ff.size)), style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.Center)
                if (ReceivedSave.renamed(dl.wanted, dl.name)) {
                    Text(PlainText.rxRenamed(dl.name), style = MaterialTheme.typography.bodyMedium, color = VqBrand.MutedDark, textAlign = TextAlign.Center)
                }
                Button(
                    onClick = {
                        // Sélecteur d'applications du système, lecture accordée à l'application choisie.
                        val view = Intent(Intent.ACTION_VIEW)
                            .setDataAndType(dl.uri, dl.mimeType)
                            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                        openFailed = try {
                            context.startActivity(Intent.createChooser(view, PlainText.OPEN_WITH))
                            false
                        } catch (e: ActivityNotFoundException) {
                            true
                        } catch (e: SecurityException) {
                            true
                        }
                    },
                    modifier = WideButton.height(56.dp),
                ) { Text(PlainText.OPEN_WITH, style = MaterialTheme.typography.titleMedium) }
                if (openFailed) Text(PlainText.RX_OPEN_NONE, color = VqBrand.Error, textAlign = TextAlign.Center)
            } else {
                Text(PlainText.rxFile(ff.safeName, PlainText.size(ff.size)), style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.Center)
                Text(PlainText.RX_RECEIVED_OK, style = MaterialTheme.typography.bodyMedium, color = VqBrand.MutedDark, textAlign = TextAlign.Center)
                val pct = (dl as? DownloadState.Running)?.let { ReceivedSave.percent(it.phase, it.done, it.total) } ?: 0
                Text("${PlainText.RX_SAVING_DOWNLOADS} ${PlainText.percent(pct)}", color = VqBrand.MutedDark, textAlign = TextAlign.Center)
            }
            OutlinedButton(onClick = { leave() }, modifier = WideButton) { Text(PlainText.FINISH) }
        } else if (stage == SimpleRxStage.RECEIVED && ff != null) {
            // Android 8 et 9, ou repli après un échec de la copie dans Téléchargements : « Enregistrer ».
            Text(PlainText.RECEIVED, style = MaterialTheme.typography.headlineMedium, fontWeight = FontWeight.Bold, color = VqBrand.VerifiedText)
            Text(PlainText.rxFile(ff.safeName, PlainText.size(ff.size)), style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.Center)
            if (dl is DownloadState.Failed) {
                Text(ReceivedSave.failureText(dl.failure), style = MaterialTheme.typography.bodyMedium, color = VqBrand.Error, textAlign = TextAlign.Center)
            } else {
                Text(PlainText.RX_RECEIVED_LINE, style = MaterialTheme.typography.bodyMedium, color = VqBrand.MutedDark, textAlign = TextAlign.Center)
            }
            Button(
                onClick = { launcher.launch(ff.safeName) },
                enabled = ui.export !is ExportState.Running,
                modifier = WideButton.height(56.dp),
            ) { Text(PlainText.SAVE, style = MaterialTheme.typography.titleMedium) }
            ExportLine(ui.export)
            OutlinedButton(onClick = { leave() }, modifier = WideButton) { Text(PlainText.FINISH) }
        } else {
            Text(PlainText.RX_NOT_VERIFIED, style = MaterialTheme.typography.titleMedium, color = VqBrand.Error, textAlign = TextAlign.Center)
            Button(onClick = { retry() }, modifier = WideButton) { Text(PlainText.RETRY) }
            OutlinedButton(onClick = { leave() }, modifier = WideButton) { Text(PlainText.FINISH) }
        }
        DetailsBlock(fvm, ui, snap)
    }
}

/** État de « Enregistrer » (copie par le sélecteur de documents). */
@Composable
private fun ExportLine(export: ExportState) {
    when (export) {
        is ExportState.Idle -> Unit
        is ExportState.Running -> {
            val pct = SimpleReceive.percent(export.done, export.total) ?: 0
            Text("${PlainText.RX_SAVING} ${PlainText.percent(pct)}", color = VqBrand.MutedDark)
        }
        is ExportState.Failed -> Text(PlainText.RX_SAVE_FAILED, color = VqBrand.Error, textAlign = TextAlign.Center)
        is ExportState.Finished -> Text(
            if (export.result.verified) PlainText.RX_SAVED else PlainText.RX_SAVED_BAD,
            color = if (export.result.verified) VqBrand.VerifiedText else VqBrand.Error,
            textAlign = TextAlign.Center,
        )
    }
}

@Composable
private fun QuestionDialog(m: FastManifest, decision: ReceiveConsent.Decision?, freeBytes: Long, accept: () -> Unit, refuse: () -> Unit) {
    val size = PlainText.size(m.fileSize)
    AlertDialog(
        onDismissRequest = {},
        title = {
            Text(
                if (decision == ReceiveConsent.Decision.ASK_SPACE) PlainText.RX_ASK_SPACE_TITLE else PlainText.RX_ASK_TITLE,
            )
        },
        text = {
            Text(
                if (decision == ReceiveConsent.Decision.ASK_SPACE) {
                    PlainText.rxAskSpace(m.safeName, size, PlainText.size(ReceiveConsent.neededBytes(m.fileSize)), PlainText.size(freeBytes))
                } else {
                    PlainText.rxAskOther(m.safeName, size)
                },
            )
        },
        confirmButton = {
            TextButton(onClick = accept) {
                Text(if (decision == ReceiveConsent.Decision.ASK_SPACE) PlainText.RETRY else PlainText.RECEIVE)
            }
        },
        dismissButton = { TextButton(onClick = refuse) { Text(PlainText.CANCEL) } },
    )
}

/** « Détails » : le détail technique (non traduit en langage courant), replié par défaut. */
@Composable
private fun DetailsBlock(fvm: FastViewModel, ui: FastUiState, snap: FastSnapshot?) {
    var open by rememberSaveable { mutableStateOf(false) }
    val cam by fvm.cameraStatus.collectAsStateWithLifecycle()
    TextButton(onClick = { open = !open }) { Text(PlainText.DETAILS, color = VqBrand.MutedDark) }
    if (!open) return
    val lines = buildList {
        ui.active?.let {
            val exposure = if (cam.plan?.manualExposure == false) {
                "exposition automatique verrouillée (pose et ISO manuels indisponibles sur cette caméra)"
            } else {
                "pose ${Format.exposure(it.exposureNs)}, ISO ${it.iso}"
            }
            add("Réglages de la session : $exposure, fils ${it.frontThreads}, trace native ${if (it.nativeTrace) "oui" else "non"}")
        }
        add("Parcours simple : ${if (ui.simple) "oui (accord demandé pour chaque manifeste ; refusés pendant cette ouverture : ${ui.refused.size})" else "non"}")
        ui.question?.let { add("Question : ${it.decision} pour ${it.manifest.manifestId}") }
        add("Phase : ${ui.phase}")
        ui.busy?.let { add("En cours : $it") }
        ui.error?.let { add("Erreur : $it") }
        ui.acceptError?.let { add("Confirmation refusée : $it") }
        add("Caméra : ${cam.phase.label}${cam.error?.let { e -> " ($e)" } ?: ""}")
        cam.lockNote?.let { add("Caméra : $it") }
        snap?.let { s ->
            add("État natif : ${s.state}")
            s.error?.let { add("Erreur native : $it") }
            s.backgroundError?.let { add("Échec en arrière-plan : $it") }
            s.lastRejection?.let { add("Manifeste refusé : $it") }
            s.refusal?.let { add("Refus : $it") }
            (s.manifest ?: s.pendingManifest)?.let { m ->
                add("Manifeste : ${m.safeName}, ${Format.exactBytes(m.fileSize)}, ${m.chunkCount} chunks")
                add("SHA-256 annoncé : ${Format.groupedHex(m.fileSha256)}")
            }
            s.progress?.let { p -> add("Vérifié (Merkle) : ${Format.exactBytes(p.verifiedBytes)} ; chunks ${p.verified} / ${p.chunkCount}") }
            add("Débit utile moyen : ${Format.rate(s.throughput.verifiedBytesPerSAvg)} ; temps actif ${Format.duration(s.time.activeMs)}")
            add("États perdus : ${FastDisplay.lostStates(s.pipeline.counters)}")
        }
        ui.final?.let { f ->
            add("Bilan : ${f.status} (${f.reason})")
            f.finalFile?.sha256Reread?.let { add("SHA-256 relu sur disque : ${Format.groupedHex(it)}") }
        }
        (ui.export as? ExportState.Finished)?.let { e ->
            add("Copie : ${Format.exactBytes(e.result.bytesWritten)}, relue ${e.result.readBackSha256 ?: "-"}${e.result.readBackError?.let { r -> " ($r)" } ?: ""}")
        }
        (ui.export as? ExportState.Failed)?.let { add("Échec de la copie : ${it.message}") }
        when (val d = ui.download) {
            is DownloadState.Saved -> add(
                "Téléchargements : « ${d.name} », ${d.mimeType}, ${Format.exactBytes(d.result.bytesWritten)}, relue ${d.result.readBackSha256 ?: "-"}",
            )
            is DownloadState.Failed -> add("Téléchargements : échec ${d.failure} (${d.message})")
            else -> Unit
        }
        ui.traceName?.let { add("Trace native : $it") }
        ui.appTraceName?.let { add("Trace de mesure : $it") }
    }
    SelectionContainer {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            lines.forEach { Text(it, style = MaterialTheme.typography.labelSmall, fontFamily = VqBrand.Mono, color = VqBrand.MutedDark) }
        }
    }
}
