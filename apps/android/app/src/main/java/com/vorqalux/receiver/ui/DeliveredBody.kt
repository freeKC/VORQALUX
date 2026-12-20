package com.vorqalux.receiver.ui

import android.os.Build
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.vorqalux.receiver.start.PlainText
import com.vorqalux.receiver.start.VqBrand

private val PanelWidth = Modifier.widthIn(max = 560.dp).fillMaxWidth()
private val ActionWidth = Modifier.widthIn(max = 420.dp).fillMaxWidth()

/**
 * Haut de l'écran de fin d'un texte ou d'un lien reçu (ADR 0019 § 2), posé dans la colonne de
 * l'écran de fin (l'enregistrement du fichier, « Terminer » et « Détails » viennent après) :
 *
 * - texte : « Texte reçu », le RENDU du cœur ([Delivered.Text.display]), dont au plus
 *   [displayMax] caractères sont montrés (règle d'écran, [DeliveredContent.DISPLAY_MAX]) dans une
 *   zone défilante en lecture seule, « Copier » et « Partager » (texte reçu entier, tel quel) ;
 * - lien : « Lien reçu », le site (hôte rendu par le cœur) seul sur sa ligne, l'adresse complète,
 *   « Ouvrir le lien » (nouvelle validation par le cœur dans le geste) et « Copier l'adresse ».
 *
 * Aucun effet ici : les boutons viennent de [DeliveredTap.actions] et chaque geste passe par
 * [DeliveredTap.perform], appelé SEULEMENT dans un `onClick`, avec les effets du système injectés
 * ([gestures]). Aucun effet de composition dans ce fichier (essai `DeliveredContentTest`). Aucun aperçu,
 * aucune requête réseau, aucun expéditeur nommé. [core] : `NativeCore::nativeClassifyDelivered`.
 */
@Composable
fun ColumnScope.DeliveredBody(
    delivered: Delivered,
    core: (String, ByteArray) -> String,
    gestures: DeliveredGestures,
    displayMax: Int = DeliveredContent.DISPLAY_MAX,
) {
    var copied by rememberSaveable(delivered) { mutableStateOf(false) }
    var problem by rememberSaveable(delivered) { mutableStateOf<String?>(null) }
    val title = Modifier.semantics { heading() }
    when (delivered) {
        is Delivered.Text -> {
            Text(
                PlainText.RX_TEXT_TITLE, title, style = MaterialTheme.typography.headlineMedium,
                fontWeight = FontWeight.Bold, color = VqBrand.VerifiedText,
            )
            val (part, cut) = remember(delivered.display, displayMax) { DeliveredContent.shown(delivered.display, displayMax) }
            Box(
                PanelWidth
                    .heightIn(max = 360.dp)
                    .background(VqBrand.Card, RoundedCornerShape(12.dp))
                    .border(1.dp, VqBrand.MutedDark.copy(alpha = 0.4f), RoundedCornerShape(12.dp))
                    .verticalScroll(rememberScrollState())
                    .padding(16.dp),
            ) {
                Text(part, style = MaterialTheme.typography.bodyLarge, color = VqBrand.LightSurface)
            }
            if (cut) {
                Text(PlainText.RX_TEXT_LONG, style = MaterialTheme.typography.bodyMedium, color = VqBrand.MutedDark, textAlign = TextAlign.Center)
            }
        }
        is Delivered.Link -> {
            Text(
                PlainText.RX_LINK_TITLE, title, style = MaterialTheme.typography.headlineMedium,
                fontWeight = FontWeight.Bold, color = VqBrand.VerifiedText,
            )
            Text(PlainText.RX_LINK_SITE, style = MaterialTheme.typography.labelLarge, color = VqBrand.MutedDark)
            // Hôte seul sur sa ligne, en entier (jamais tronqué).
            Text(
                delivered.host, PanelWidth, style = MaterialTheme.typography.headlineSmall,
                fontWeight = FontWeight.Bold, color = VqBrand.LightSurface, textAlign = TextAlign.Center,
            )
            Text(PlainText.RX_LINK_ADDRESS, style = MaterialTheme.typography.labelLarge, color = VqBrand.MutedDark)
            Text(
                delivered.url,
                PanelWidth
                    .background(VqBrand.Card, RoundedCornerShape(12.dp))
                    .padding(12.dp),
                style = MaterialTheme.typography.bodyLarge, fontFamily = VqBrand.Mono, color = VqBrand.LightSurface,
                textAlign = TextAlign.Center,
            )
            Text(PlainText.RX_LINK_CHECK, style = MaterialTheme.typography.bodyMedium, color = VqBrand.MutedDark, textAlign = TextAlign.Center)
        }
        Delivered.File -> Unit
    }
    for (action in DeliveredTap.actions(delivered)) {
        if (action.primary) {
            Button(
                onClick = { DeliveredTap.perform(action, delivered, core, gestures).let { copied = it.copied; problem = it.problem } },
                modifier = ActionWidth.height(56.dp),
            ) { Text(action.label, style = MaterialTheme.typography.titleMedium) }
        } else {
            OutlinedButton(
                onClick = { DeliveredTap.perform(action, delivered, core, gestures).let { copied = it.copied; problem = it.problem } },
                modifier = ActionWidth.heightIn(min = 48.dp),
            ) { Text(action.label) }
        }
    }
    // Messages annoncés par la lecture d'écran (région vivante polie). Android 13 et plus
    // confirme lui-même la copie ; avant, un mot suffit.
    val polite = Modifier.semantics { liveRegion = LiveRegionMode.Polite }
    if (copied && Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
        Text(PlainText.COPIED, polite, color = VqBrand.VerifiedText, textAlign = TextAlign.Center)
    }
    problem?.let { Text(it, polite, color = VqBrand.Error, textAlign = TextAlign.Center) }
}
