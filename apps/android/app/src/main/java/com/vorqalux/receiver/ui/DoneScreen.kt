package com.vorqalux.receiver.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vorqalux.receiver.core.Format

/**
 * Écran « Fichier vérifié » : affiché uniquement quand le cœur natif a publié le fichier après
 * SHA-256 complet égal au manifeste (`final_file` non nul). Export via SAF, avec relecture et
 * SHA-256 de la copie ; la copie interne est conservée tant que l'utilisateur ne la supprime pas.
 */
@Composable
fun DoneScreen(vm: AppViewModel, ui: UiState) {
    val snap by vm.snapshot.collectAsStateWithLifecycle()
    var confirmDelete by remember { mutableStateOf(false) }
    val ff = snap?.finalFile
    val manifestSha = snap?.manifest?.fileSha256
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null) vm.exportTo(uri)
    }
    Column(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing),
    ) {
        ScreenHeader("Réception", onBack = { vm.leaveCapture() })
        Column(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            ui.busy?.let { Text(it, color = VqColors.Partial) }
            ui.engineError?.let { Text(it, color = VqColors.Error) }
            if (snap == null || ff == null || snap?.state != "COMPLETE") {
                // Jamais « fichier reçu » avant le SHA-256 final.
                Text("Vérification en cours…", style = MaterialTheme.typography.titleLarge)
                StateChip(snap?.state)
                return@Column
            }
            Text("Fichier vérifié", style = MaterialTheme.typography.headlineMedium, color = VqColors.Verified, fontWeight = FontWeight.Bold)
            SectionCard(ff.safeName) {
                KeyValue("Taille", "${Format.bytes(ff.size)} (${Format.exactBytes(ff.size)})")
                Text("SHA-256 (fichier complet, égal au manifeste) :", style = MaterialTheme.typography.labelSmall, color = VqColors.Muted)
                SelectionContainer {
                    Text(Format.groupedHex(ff.sha256), fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodySmall)
                }
                if (manifestSha != null && !manifestSha.equals(ff.sha256, true)) {
                    Text("Incohérence d'empreinte : ne pas utiliser ce fichier.", color = VqColors.Error)
                }
                // Mesures de cette ouverture seulement : absentes pour une session rouverte déjà complète.
                if ((snap?.throughput?.opticalVerifiedBytes ?: 0L) > 0L) {
                    KeyValue("Temps actif (cette réception)", Format.duration(snap?.time?.sessionActiveMs))
                    KeyValue("Débit utile moyen", Format.rate(snap?.throughput?.verifiedBytesPerSAvg))
                }
                Text(
                    "Le fichier est dans le stockage privé de l'application. Il n'est ni ouvert ni exécuté automatiquement.",
                    style = MaterialTheme.typography.labelSmall,
                    color = VqColors.Muted,
                )
            }
            Button(
                onClick = { launcher.launch(ff.safeName) },
                enabled = ui.export !is ExportState.Running,
                modifier = Modifier.fillMaxWidth(),
            ) { Text("Enregistrer…") }

            when (val e = ui.export) {
                is ExportState.Idle -> Unit
                is ExportState.Running -> {
                    Text("${e.phase.replaceFirstChar { it.uppercase() }} : ${Format.bytes(e.done)} / ${Format.bytes(e.total)}")
                    LinearProgressIndicator(
                        progress = { if (e.total > 0) (e.done.toDouble() / e.total).toFloat() else 0f },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                is ExportState.Failed -> Text("Échec de l'enregistrement : ${e.message}", color = VqColors.Error)
                is ExportState.Finished -> SectionCard("Copie") {
                    val r = e.result
                    KeyValue("Octets écrits", Format.exactBytes(r.bytesWritten))
                    KeyValue("SHA-256 lu à la source", Format.groupedHex(r.sourceSha256), mono = true)
                    KeyValue("SHA-256 relu à la destination", r.readBackSha256?.let { Format.groupedHex(it) } ?: "-", mono = true)
                    if (r.verified) {
                        Text("Copie vérifiée : relecture identique au SHA-256 du manifeste.", color = VqColors.Verified)
                    } else if (r.readBackError != null) {
                        Text("Copie écrite mais non vérifiable : ${r.readBackError}", color = VqColors.Warning)
                    } else {
                        Text("La copie NE correspond PAS : ne pas l'utiliser, réessayer l'enregistrement.", color = VqColors.Error)
                    }
                }
            }
            val verifiedCopy = (ui.export as? ExportState.Finished)?.result?.verified == true
            OutlinedButton(onClick = { confirmDelete = true }, modifier = Modifier.fillMaxWidth()) {
                Text("Supprimer la copie interne et la session")
            }
            if (!verifiedCopy) {
                Text(
                    "Conseil : enregistrez d'abord le fichier et attendez la copie vérifiée avant de supprimer la copie interne.",
                    style = MaterialTheme.typography.labelSmall,
                    color = VqColors.Muted,
                )
            }
            OutlinedButton(onClick = { vm.leaveCapture() }, modifier = Modifier.fillMaxWidth()) { Text("Retour à l'accueil") }
            MessageLine(ui)

            if (confirmDelete) {
                val id = snap?.manifest?.manifestId
                AlertDialog(
                    onDismissRequest = { confirmDelete = false },
                    title = { Text("Supprimer la copie interne ?") },
                    text = {
                        Text(
                            if (verifiedCopy) "La copie enregistrée a été vérifiée. La session et le fichier interne seront effacés."
                            else "AUCUNE copie vérifiée n'a été faite : le fichier reçu sera définitivement perdu.",
                            color = if (verifiedCopy) MaterialTheme.colorScheme.onSurface else VqColors.Error,
                        )
                    },
                    confirmButton = {
                        TextButton(onClick = {
                            confirmDelete = false
                            if (id != null) vm.deleteSession(id)
                        }) { Text("Supprimer", color = VqColors.Error) }
                    },
                    dismissButton = { TextButton(onClick = { confirmDelete = false }) { Text("Annuler") } },
                )
            }
        }
    }
}
