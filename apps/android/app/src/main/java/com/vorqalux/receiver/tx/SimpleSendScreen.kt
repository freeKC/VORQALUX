package com.vorqalux.receiver.tx

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vorqalux.receiver.start.PlainText
import com.vorqalux.receiver.start.VqBrand
import kotlinx.coroutines.delay

/**
 * Parcours simple « Envoyer » (ou partage reçu) : choisir un fichier, préparation avec
 * progression, puis « zéro appui » (décision du propriétaire du 2026-12-13, [ZeroTap]) :
 * avertissement de scintillement validé une seule fois par appareil (« J'ai compris »), ensuite
 * compte à rebours de 2 s (« L'écran va scintiller », « Annuler ») et émission aux réglages par
 * défaut (écran d'émission de l'activité, bouton « Arrêter » toujours visible), avec une durée
 * estimée qui est un minimum. Aucune carte technique :
 * le détail (trame prévue, bilan, journaux) est derrière « Détails ». L'émetteur ne sait jamais
 * si le fichier est arrivé.
 */
@Composable
fun SimpleSendScreen(vm: SendViewModel, actions: SendActions) {
    val ui by vm.ui.collectAsStateWithLifecycle()
    val refusal = ui.preview?.let { TxReport.previewRefusal(it) }
    val blocker = SendTroubles.beforeStart(refusal != null, ui.reducedResolution, ui.message)
    // Fichier prêt et rien qui bloque : l'écran de sécurité vient tout seul (aucun choix entre les
    // deux). Trame prévue absente (calcul impossible) : après 2 s, on continue quand même ; le
    // contrôle du cœur au démarrage décide (un refus revient ici avec un message, donc un blocage).
    LaunchedEffect(ui.phase, ui.preview, blocker) {
        if (ui.phase != SendPhase.READY || blocker != null) return@LaunchedEffect
        if (ui.preview == null) delay(PREVIEW_WAIT_MS)
        if (vm.phase == SendPhase.READY) vm.requestStart()
    }
    Surface(Modifier.fillMaxSize(), color = VqBrand.DeepSpace) {
        Column(
            Modifier
                .fillMaxSize()
                .windowInsetsPadding(WindowInsets.safeDrawing)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextButton(onClick = actions.back) { Text("‹ ${PlainText.BACK}") }
                Text(PlainText.SEND, style = MaterialTheme.typography.titleLarge)
            }
            if (ui.libError != null) {
                Body(PlainText.TX_UNAVAILABLE)
                Wide { OutlinedButton(onClick = actions.finish, modifier = it) { Text(PlainText.FINISH) } }
                Details { Text(ui.libError ?: "", style = MaterialTheme.typography.labelSmall, fontFamily = VqBrand.Mono) }
                return@Column
            }
            when (ui.phase) {
                SendPhase.IDLE -> {
                    Body(PlainText.TX_INTRO)
                    Wide { Button(onClick = actions.pickFile, modifier = it.height(64.dp)) { Text(PlainText.CHOOSE_FILE, style = MaterialTheme.typography.titleMedium) } }
                }
                SendPhase.COPYING, SendPhase.PREPARING -> {
                    val (done, total) = if (ui.phase == SendPhase.COPYING) ui.copyDone to ui.fileSize else ui.prepDone to ui.prepTotal.takeIf { it > 0 }
                    Text(PlainText.PREPARING, style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
                    ui.fileName?.let { Body(it) }
                    val f = if (total != null && total > 0) (done.toDouble() / total).coerceIn(0.0, 1.0) else null
                    if (f != null) {
                        LinearProgressIndicator(progress = { f.toFloat() }, modifier = Modifier.fillMaxWidth().height(10.dp))
                        Text(PlainText.percent((f * 100).toInt()), style = MaterialTheme.typography.titleMedium, color = VqBrand.MutedDark)
                    } else {
                        LinearProgressIndicator(modifier = Modifier.fillMaxWidth().height(10.dp))
                    }
                    Wide { OutlinedButton(onClick = actions.cancel, modifier = it) { Text(PlainText.CANCEL) } }
                }
                SendPhase.READY -> if (blocker != null) {
                    ui.fileName?.let { Body(it) }
                    Text(blocker.advice() ?: PlainText.TX_ADVICE_OTHER, style = MaterialTheme.typography.titleMedium, color = VqBrand.Warning)
                    Wide { Button(onClick = actions.recheck, modifier = it) { Text(PlainText.RETRY) } }
                    Wide { OutlinedButton(onClick = actions.finish, modifier = it) { Text(PlainText.FINISH) } }
                    Details {
                        refusal?.let { r -> Mono("Zone refusée par la règle : $r") }
                        ui.message?.let { m -> Mono(m) }
                        ui.previewNotes.forEach { n -> Mono(n) }
                    }
                } else {
                    Text(PlainText.PREPARING, style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
                    CircularProgressIndicator(color = VqBrand.PhotonBlue)
                }
                SendPhase.WARNING -> when (ZeroTap.step(ui.consent, ui.autoInterrupted)) {
                    // Première émission sur cet appareil : avertissement à valider une fois.
                    ZeroTap.Step.SAFETY_SCREEN -> {
                        Text(PlainText.TX_SAFETY_TITLE, style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold, color = VqBrand.Warning)
                        Body(PlainText.TX_SAFETY_TEXT)
                        Body(PlainText.TX_SAFETY_HOW)
                        ui.fileName?.let { Text(it, style = MaterialTheme.typography.titleMedium) }
                        Estimate(ui)
                        Body(PlainText.TX_INSTRUCTION)
                        Wide { Button(onClick = actions.acceptConsent, modifier = it.height(56.dp)) { Text(PlainText.I_UNDERSTAND, style = MaterialTheme.typography.titleMedium) } }
                        Wide { OutlinedButton(onClick = actions.decline, modifier = it) { Text(PlainText.CANCEL) } }
                    }
                    // Accord déjà donné : compte à rebours visible, puis démarrage seul.
                    ZeroTap.Step.COUNTDOWN -> {
                        Text(PlainText.FLICKER_SOON, style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold, color = VqBrand.Warning)
                        ui.countdownS?.let { Text(PlainText.txCountdown(it), style = MaterialTheme.typography.titleLarge) }
                        ui.fileName?.let { Text(it, style = MaterialTheme.typography.titleMedium) }
                        Estimate(ui)
                        Body(PlainText.TX_INSTRUCTION)
                        Wide { OutlinedButton(onClick = actions.decline, modifier = it.height(56.dp)) { Text(PlainText.CANCEL, style = MaterialTheme.typography.titleMedium) } }
                    }
                    // Compte à rebours interrompu (arrière-plan, focus, écran) : un appui.
                    ZeroTap.Step.MANUAL -> {
                        Text(PlainText.FLICKER_SOON, style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold, color = VqBrand.Warning)
                        Body(PlainText.TX_AUTO_STOPPED)
                        ui.fileName?.let { Text(it, style = MaterialTheme.typography.titleMedium) }
                        Estimate(ui)
                        Body(PlainText.TX_INSTRUCTION)
                        Wide { Button(onClick = actions.accept, modifier = it.height(56.dp)) { Text(PlainText.START, style = MaterialTheme.typography.titleMedium) } }
                        Wide { OutlinedButton(onClick = actions.decline, modifier = it) { Text(PlainText.CANCEL) } }
                    }
                }
                SendPhase.DONE, SendPhase.FAILED -> {
                    val trouble = SendTroubles.classify(ui.stopCause, ui.message)
                    val emitted = ui.stopCause != null
                    if (emitted) {
                        Text(PlainText.TX_STOPPED, style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
                        ui.fileName?.let { Text(it, style = MaterialTheme.typography.titleMedium) }
                        Body(PlainText.TX_STOPPED_LINE)
                    }
                    trouble.advice()?.let { Text(it, style = MaterialTheme.typography.titleMedium, color = VqBrand.Warning) }
                    if (emitted) {
                        Wide { Button(onClick = actions.sendAgain, enabled = ui.fileName != null, modifier = it.height(56.dp)) { Text(PlainText.TX_SEND_AGAIN) } }
                    } else {
                        Wide { Button(onClick = actions.reset, modifier = it.height(56.dp)) { Text(PlainText.CHOOSE_FILE) } }
                    }
                    Wide { OutlinedButton(onClick = actions.finish, modifier = it) { Text(PlainText.FINISH) } }
                    Details {
                        ui.message?.let { m -> Mono(m) }
                        SendTechnicalReport(ui, actions, withButtons = false)
                    }
                }
                // Écran d'émission : rien ici (la surface, la vue sombre et la barre sont au-dessus).
                SendPhase.CALIBRATING, SendPhase.STARTING, SendPhase.EMITTING, SendPhase.STOPPING -> Unit
            }
        }
        if (ui.shareQuestion) {
            AlertDialog(
                onDismissRequest = { actions.answerShare(false) },
                text = { Text(PlainText.SHARE_BUSY) },
                confirmButton = { TextButton(onClick = { actions.answerShare(true) }) { Text(PlainText.SHARE_SEND_THIS) } },
                dismissButton = { TextButton(onClick = { actions.answerShare(false) }) { Text(PlainText.CANCEL) } },
            )
        }
    }
}

/** Durée estimée (un minimum), si la trame est connue. */
@Composable
private fun Estimate(ui: SendUi) {
    SimpleSendBar.estimateSeconds(ui)?.let { Text(PlainText.estimatedDuration(it), style = MaterialTheme.typography.bodyLarge, color = VqBrand.MutedDark) }
}

@Composable
private fun Body(text: String) {
    Text(text, style = MaterialTheme.typography.bodyLarge)
}

@Composable
private fun Mono(text: String) {
    Text(text, style = MaterialTheme.typography.labelSmall, fontFamily = VqBrand.Mono, color = VqBrand.MutedDark)
}

/** Bouton pleine largeur (bornée), centré. */
@Composable
private fun Wide(content: @Composable (Modifier) -> Unit) {
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
        content(Modifier.widthIn(max = 420.dp).fillMaxWidth())
    }
}

/** « Détails » : détail technique replié par défaut. */
@Composable
private fun Details(content: @Composable ColumnScope.() -> Unit) {
    var open by rememberSaveable { mutableStateOf(false) }
    Spacer(Modifier.height(4.dp))
    TextButton(onClick = { open = !open }) { Text(PlainText.DETAILS, color = VqBrand.MutedDark) }
    if (open) {
        SelectionContainer {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp), content = content)
        }
    }
}

/** Attente de la trame prévue avant de passer à l'écran de sécurité sans elle (ms). */
private const val PREVIEW_WAIT_MS = 2_000L

/** Texte de la barre d'émission du parcours simple : « Envoi », nom du fichier, temps écoulé. */
object SimpleSendBar {
    fun lines(fileName: String?, elapsedSeconds: Long, estimateSeconds: Long? = null): List<String> =
        listOfNotNull(PlainText.TX_SENDING, fileName?.let { PlainText.shortName(it) }, PlainText.elapsed(elapsedSeconds)) +
            (estimateSeconds?.let { PlainText.estimatedDurationShort(it) } ?: emptyList())

    /**
     * Durée estimée (secondes, un minimum) : taille du fichier et débit NET de la trame, celle
     * du démarrage si l'émission a démarré, sinon celle de la prévisualisation.
     */
    fun estimateSeconds(ui: SendUi): Long? {
        val fit = ui.started?.let { TxReport.fit(it) } ?: ui.preview?.let { TxReport.fit(it) }
        val size = ui.prepared?.let { TxReport.long(it, "file_size") } ?: ui.fileSize
        return SendEstimate.seconds(size, fit?.let { TxReport.double(it, "net_kio_s") })
    }
}

/** Textes de la vue sombre du parcours simple. */
object SimpleSendCover {
    /** Mesure de la cadence et démarrage (l'écran ne scintille pas encore). */
    fun preparing(): String = "${PlainText.PREPARING}\n${PlainText.TX_INSTRUCTION}\n${PlainText.TX_TOUCH_TO_STOP}"

    /** Arrêt en cours. */
    fun stopping(): String = PlainText.TX_STOPPED
}
