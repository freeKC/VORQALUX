package com.vorqalux.receiver.tx

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vorqalux.receiver.core.Format
import com.vorqalux.receiver.start.BrandCard
import com.vorqalux.receiver.start.BrandKeyValue
import com.vorqalux.receiver.start.PlainText
import com.vorqalux.receiver.start.VqBrand

/** Actions de l'écran « Envoyer » (fournies par l'activité). */
class SendActions(
    val pickFile: () -> Unit,
    val cancel: () -> Unit,
    val requestStart: () -> Unit,
    val accept: () -> Unit,
    val decline: () -> Unit,
    val exportJournal: () -> Unit,
    val exportBilan: () -> Unit,
    val sendAgain: () -> Unit,
    val reset: () -> Unit,
    val openAdvanced: () -> Unit,
    val back: () -> Unit,
    /** Parcours simple : quitter l'écran Envoyer. */
    val finish: () -> Unit = back,
    /** Parcours simple : refaire le contrôle avant démarrage (message effacé, trame prévue recalculée). */
    val recheck: () -> Unit = {},
    /** Parcours simple : « J'ai compris » (accord mémorisé, puis démarrage). */
    val acceptConsent: () -> Unit = accept,
    /** Parcours simple : réponse à « Une émission est en cours. Arrêter et envoyer ce fichier ? ». */
    val answerShare: (Boolean) -> Unit = {},
)

@Composable
fun SendScreen(vm: SendViewModel, actions: SendActions) {
    val ui by vm.ui.collectAsStateWithLifecycle()
    Surface(Modifier.fillMaxSize(), color = VqBrand.DeepSpace) {
        Column(
            Modifier
                .fillMaxSize()
                .windowInsetsPadding(WindowInsets.safeDrawing)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextButton(onClick = actions.back) { Text("‹ Retour") }
                Text("Envoyer", style = MaterialTheme.typography.titleLarge)
            }
            ui.libError?.let { BrandCard("Émission indisponible") { Text(it, color = VqBrand.Error) } }
            when (ui.phase) {
                SendPhase.IDLE -> Idle(ui, actions)
                SendPhase.COPYING -> Progress(
                    "Copie dans le stockage privé",
                    ui.fileName,
                    ui.copyDone,
                    ui.fileSize,
                    actions.cancel,
                )
                SendPhase.PREPARING -> Progress(
                    "Préparation (SHA-256, arbre de Merkle)",
                    ui.fileName,
                    ui.prepDone,
                    ui.prepTotal.takeIf { it > 0 },
                    actions.cancel,
                )
                SendPhase.READY, SendPhase.WARNING -> Ready(ui, actions)
                SendPhase.DONE, SendPhase.FAILED -> SendTechnicalReport(ui, actions)
                // Écran d'émission : rien ici (la surface, la vue sombre et la barre sont au-dessus).
                SendPhase.CALIBRATING, SendPhase.STARTING, SendPhase.EMITTING, SendPhase.STOPPING -> Unit
            }
        }
        if (ui.phase == SendPhase.WARNING) {
            AlertDialog(
                onDismissRequest = actions.decline,
                // Texte de sécurité : dans la langue de l'interface (IND-I2-26), le reste de l'écran en français.
                title = { Text(PlainText.EXPERT_FLICKER_TITLE) },
                text = { Text(TxFlow.flickerWarning(ui.settings.fullScreen)) },
                confirmButton = { Button(onClick = actions.accept) { Text(PlainText.EXPERT_FLICKER_ACCEPT) } },
                dismissButton = { TextButton(onClick = actions.decline) { Text(PlainText.CANCEL) } },
            )
        }
    }
}

@Composable
private fun Idle(ui: SendUi, actions: SendActions) {
    BrandCard(null) {
        Text(
            "Choisissez un fichier : il sera copié dans le stockage privé de l'application, préparé, puis " +
                "montré par l'écran à une caméra (webcam d'un ordinateur avec vq-webcam-rx, ou autre " +
                "téléphone en mode Recevoir). Aucune permission de stockage n'est demandée.",
            style = MaterialTheme.typography.bodyMedium,
        )
    }
    Button(onClick = actions.pickFile, enabled = ui.libError == null, modifier = Modifier.fillMaxWidth().height(56.dp)) {
        Text("Choisir un fichier")
    }
    Settings(ui, actions)
    FramePreview(ui)
    ui.message?.let { Text(it, color = VqBrand.Error, style = MaterialTheme.typography.bodySmall) }
}

/**
 * Trame prévue AVANT le démarrage (comme l'écran Envoyer de l'application Windows) : réponse de
 * `VorqaluxSender.preview` pour la zone prévue (règle partagée de la façade) ; valeurs CALCULÉES.
 */
@Composable
private fun FramePreview(ui: SendUi) {
    BrandCard("Trame prévue") {
        val o = ui.preview
        val f = o?.let { TxReport.fit(it) }
        val refusal = o?.let { TxReport.previewRefusal(it) }
        when {
            o == null -> Text("Calcul en cours…", style = MaterialTheme.typography.bodySmall, color = VqBrand.MutedDark)
            refusal != null -> Text("Émission impossible dans cette zone : $refusal", style = MaterialTheme.typography.bodySmall, color = VqBrand.Error)
            f != null -> {
                TxReport.fitLines(f).forEach { (k, v) -> BrandKeyValue(k, v) }
                TxReport.fitTypes(f).forEach {
                    Text("• $it", style = MaterialTheme.typography.bodySmall, fontFamily = VqBrand.Mono)
                }
                val fallbacks = TxReport.fallbacks(f)
                if (fallbacks.isEmpty()) {
                    Text("Réglages demandés gardés tels quels.", style = MaterialTheme.typography.bodySmall, color = VqBrand.MutedDark)
                } else {
                    Text("Replis de la règle", style = MaterialTheme.typography.labelMedium, color = VqBrand.Warning)
                    fallbacks.forEach { Text("• $it", style = MaterialTheme.typography.bodySmall, color = VqBrand.Warning) }
                }
            }
        }
        ui.previewNotes.forEach { Text(it, style = MaterialTheme.typography.bodySmall, color = VqBrand.MutedDark) }
    }
}

@Composable
private fun Settings(ui: SendUi, actions: SendActions) {
    BrandCard("Réglages de l'émission") {
        Text(ui.settings.summary(), style = MaterialTheme.typography.bodySmall, fontFamily = VqBrand.Mono)
        Text(
            "Profil rapide FF1 / FF1-H, EXPÉRIMENTAL. Défauts : émission pour une webcam, type robuste c6:0.",
            style = MaterialTheme.typography.bodySmall,
            color = VqBrand.MutedDark,
        )
        TextButton(onClick = actions.openAdvanced) { Text("Mode avancé") }
    }
}

@Composable
private fun Progress(title: String, name: String?, done: Long, total: Long?, cancel: () -> Unit) {
    BrandCard(title) {
        Text(name ?: "-", style = MaterialTheme.typography.bodyMedium, fontFamily = VqBrand.Mono)
        val f = if (total != null && total > 0) (done.toDouble() / total).toFloat().coerceIn(0f, 1f) else null
        if (f != null) {
            LinearProgressIndicator(progress = { f }, modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp))
        } else {
            LinearProgressIndicator(modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp))
        }
        Text("${Format.bytes(done)} / ${Format.bytes(total)}", style = MaterialTheme.typography.bodySmall, color = VqBrand.MutedDark)
        OutlinedButton(onClick = cancel) { Text("Annuler") }
    }
}

@Composable
private fun Ready(ui: SendUi, actions: SendActions) {
    val p = ui.prepared
    BrandCard("Fichier prêt") {
        BrandKeyValue("Nom", p?.let { TxReport.string(it, "file_name") } ?: ui.fileName ?: "-")
        BrandKeyValue("Taille", Format.bytes(p?.let { TxReport.long(it, "file_size") }))
        BrandKeyValue("SHA-256", p?.let { TxReport.string(it, "file_sha256") }?.take(16)?.plus("…") ?: "-")
        BrandKeyValue("Chunks", p?.let { TxReport.long(it, "chunk_count") }?.toString() ?: "-")
    }
    Settings(ui, actions)
    FramePreview(ui)
    BrandCard("Avant de démarrer") {
        val s = ui.settings
        val orientation = if (s.portrait) "PORTRAIT" else "PAYSAGE"
        Text(
            (
                if (s.fullScreen) {
                    "Le téléphone passera en plein écran $orientation sans habillage, luminosité au maximum. "
                } else {
                    "Le téléphone passera en $orientation, luminosité au maximum ; la trame occupe la zone sous " +
                        "l'habillage, à côté de la barre « Arrêter ». "
                }
                ) +
                "Posez-le stable, écran face à la caméra, à 30 cm environ (valeur de départ). " +
                (if (s.fullScreen) "Un appui n'importe où" else "Le bouton « Arrêter » ou un appui n'importe où") +
                " arrête l'émission ; elle tourne en boucle jusque-là. La taille de la trame est fixe : un " +
                "changement de taille de fenêtre (écran partagé, pliage) arrête l'émission.",
            style = MaterialTheme.typography.bodySmall,
        )
    }
    // Zone refusée par la règle (prévisualisation) : démarrage impossible, motif affiché.
    val refused = ui.preview?.let { TxReport.previewRefusal(it) } != null
    ui.message?.let { Text(it, color = VqBrand.Warning, style = MaterialTheme.typography.bodySmall) }
    Button(onClick = actions.requestStart, enabled = !refused, modifier = Modifier.fillMaxWidth().height(56.dp)) {
        Text(if (refused) "Démarrage impossible : zone refusée (voir « Trame prévue »)" else "Démarrer l'émission")
    }
    OutlinedButton(onClick = actions.reset, modifier = Modifier.fillMaxWidth()) { Text("Choisir un autre fichier") }
}

/** Bilan technique de l'émission (écran technique ; « Détails » du parcours simple). */
@Composable
internal fun SendTechnicalReport(ui: SendUi, actions: SendActions, withButtons: Boolean = true) {
    ui.message?.let {
        BrandCard(if (ui.phase == SendPhase.FAILED) "Échec" else "Remarque") { Text(it, color = VqBrand.Warning) }
    }
    ui.report?.let { r ->
        BrandCard("Bilan de l'émission") {
            TxReport.reportLines(r).forEach { (k, v) -> BrandKeyValue(k, v) }
            TxReport.fit(r)?.let { f ->
                TxReport.fitLines(f).forEach { (k, v) -> BrandKeyValue(k, v) }
                TxReport.fitTypes(f).forEach {
                    Text("• $it", style = MaterialTheme.typography.bodySmall, fontFamily = VqBrand.Mono)
                }
            }
            ui.androidStats?.let { s ->
                BrandKeyValue("Rappels de rafraîchissement en retard", s.lateCallbacks.toString())
                BrandKeyValue("Échecs de dessin", s.drawFailures.toString())
                BrandKeyValue("Copie d'un état (max)", TxCadence.formatMs(s.fillMsMax))
            }
            val warnings = TxReport.strings(r, "warnings")
            if (warnings.isNotEmpty()) {
                Text("Avertissements", style = MaterialTheme.typography.labelMedium, color = VqBrand.Warning)
                warnings.forEach { Text("• $it", style = MaterialTheme.typography.bodySmall) }
            }
            Text(
                "Côté émetteur seulement : l'émetteur est aveugle, ce bilan ne dit rien de la réception.",
                style = MaterialTheme.typography.bodySmall,
                color = VqBrand.MutedDark,
            )
        }
    }
    ui.started?.let { s -> Text(TxReport.startLine(s), style = MaterialTheme.typography.bodySmall, fontFamily = VqBrand.Mono, color = VqBrand.MutedDark) }
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        OutlinedButton(onClick = actions.exportJournal, enabled = ui.journal != null) { Text("Exporter le journal") }
        OutlinedButton(onClick = actions.exportBilan, enabled = ui.bilan != null) { Text("Exporter le bilan") }
    }
    if (!withButtons) return
    Button(onClick = actions.sendAgain, enabled = ui.fileName != null, modifier = Modifier.fillMaxWidth()) { Text("Envoyer à nouveau") }
    OutlinedButton(onClick = actions.reset, modifier = Modifier.fillMaxWidth()) { Text("Choisir un autre fichier") }
}
