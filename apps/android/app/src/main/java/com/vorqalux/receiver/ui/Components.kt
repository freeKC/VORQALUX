package com.vorqalux.receiver.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.vorqalux.receiver.core.ChunkMapView
import com.vorqalux.receiver.core.Format
import com.vorqalux.receiver.core.FunnelRow
import com.vorqalux.receiver.core.LaneView
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.sqrt

/** Libellé et couleur d'un état natif (DOSSIER §8.1). */
fun stateLabel(state: String?): String = when (state) {
    "SEARCHING" -> "Recherche de l'écran"
    "MANIFEST_PENDING" -> "Lecture du manifeste"
    "AWAIT_CONFIRMATION" -> "Confirmation requise"
    "RECEIVING" -> "Réception"
    "FINAL_VERIFY" -> "Vérification SHA-256 finale"
    "COMPLETE" -> "Fichier vérifié"
    "PAUSED" -> "En pause"
    "LOST" -> "Écran perdu"
    "LOW_STORAGE" -> "Stockage insuffisant"
    "THERMAL" -> "Surchauffe"
    "ERROR" -> "Erreur"
    null -> "-"
    else -> state
}

fun stateColor(state: String?): Color = when (state) {
    "RECEIVING" -> VqColors.Accent
    "COMPLETE" -> VqColors.Verified
    "FINAL_VERIFY", "AWAIT_CONFIRMATION", "MANIFEST_PENDING" -> VqColors.Partial
    "LOST", "PAUSED", "LOW_STORAGE", "THERMAL" -> VqColors.Warning
    "ERROR" -> VqColors.Error
    else -> VqColors.Muted
}

@Composable
fun StateChip(state: String?, modifier: Modifier = Modifier) {
    val c = stateColor(state)
    Row(
        modifier
            .clip(RoundedCornerShape(50))
            .background(c.copy(alpha = 0.18f))
            .padding(horizontal = 10.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(8.dp).clip(RoundedCornerShape(50)).background(c))
        Spacer(Modifier.width(6.dp))
        Text(stateLabel(state), color = c, style = MaterialTheme.typography.labelLarge)
    }
}

@Composable
fun SectionCard(title: String, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = RoundedCornerShape(12.dp),
        color = MaterialTheme.colorScheme.surface,
    ) {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(title, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary)
            content()
        }
    }
}

@Composable
fun KeyValue(key: String, value: String, valueColor: Color = Color.Unspecified, mono: Boolean = false) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(key, style = MaterialTheme.typography.bodySmall, color = VqColors.Muted, modifier = Modifier.weight(0.48f))
        Spacer(Modifier.width(8.dp))
        Text(
            value,
            style = MaterialTheme.typography.bodySmall,
            color = valueColor,
            fontFamily = if (mono) FontFamily.Monospace else null,
            modifier = Modifier.weight(0.52f),
        )
    }
}

fun chunkColor(c: Char): Color = when (c) {
    'V' -> VqColors.Verified
    'P' -> VqColors.Partial
    'D' -> VqColors.Decoding
    'Q' -> VqColors.Quarantine
    else -> VqColors.Missing
}

/** Carte des chunks : une cellule par caractère de `worst` (≤ 512), grille proche du carré. */
@Composable
fun ChunkMap(map: ChunkMapView, modifier: Modifier = Modifier) {
    val n = map.worst.length
    if (n == 0) {
        Text("Carte des chunks : -", style = MaterialTheme.typography.bodySmall, color = VqColors.Muted)
        return
    }
    val cols = max(1, ceil(sqrt(n * 4.0)).toInt()).coerceAtMost(64)
    val rows = ceil(n / cols.toDouble()).toInt()
    Column(modifier) {
        Canvas(
            Modifier
                .fillMaxWidth()
                .height((rows * 10).coerceIn(10, 160).dp),
        ) {
            val cw = size.width / cols
            val ch = size.height / rows
            val gap = if (cw > 4f) 1f else 0f
            for (i in 0 until n) {
                val r = i / cols
                val c = i % cols
                drawRect(
                    color = chunkColor(map.worst[i]),
                    topLeft = Offset(c * cw, r * ch),
                    size = Size(cw - gap, ch - gap),
                )
            }
        }
        Spacer(Modifier.height(4.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Legend(VqColors.Verified, "vérifié")
            Legend(VqColors.Partial, "partiel")
            Legend(VqColors.Decoding, "décodage")
            Legend(VqColors.Missing, "manquant")
            Legend(VqColors.Quarantine, "quarantaine")
        }
        if (map.chunksPerCell > 1) {
            Text(
                "${map.cells} cellules, ${map.chunksPerCell} chunks par cellule (pire état affiché)",
                style = MaterialTheme.typography.labelSmall,
                color = VqColors.Muted,
            )
        }
    }
}

@Composable
private fun Legend(c: Color, label: String) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(8.dp).background(c))
        Spacer(Modifier.width(3.dp))
        Text(label, fontSize = 10.sp, color = VqColors.Muted)
    }
}

/** Voies B/H/V/D : activité, taux de CRC (5 s), paquets valides par seconde, SNR. */
@Composable
fun LaneTable(lanes: List<LaneView>) {
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Row(Modifier.fillMaxWidth()) {
            Header("Voie", 0.14f)
            Header("Active", 0.16f)
            Header("CRC 5 s", 0.22f)
            Header("Paquets/s", 0.24f)
            Header("SNR", 0.24f)
        }
        for (l in lanes) {
            val c = if (l.active) VqColors.Locked else VqColors.Muted
            Row(Modifier.fillMaxWidth()) {
                Cell(l.lane, 0.14f, c, bold = true)
                Cell(if (l.active) "oui" else "non", 0.16f, c)
                Cell(Format.percent(l.crcRate5s, 0), 0.22f)
                Cell(Format.number(l.packetsValidPerS5s, 1), 0.24f)
                Cell(Format.number(l.snr, 1), 0.24f)
            }
        }
    }
}

/** Tableau « Entonnoir » : étage, cumul natif, débit instantané (fenêtre `instantHeader`), débit moyen. */
@Composable
fun FunnelRowsTable(rows: List<FunnelRow>, first: String, instantHeader: String) {
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Row(Modifier.fillMaxWidth()) {
            Header(first, 0.34f)
            Header("Cumul", 0.26f)
            Header(instantHeader, 0.20f)
            Header("Moyen", 0.20f)
        }
        for (r in rows) {
            Row(Modifier.fillMaxWidth()) {
                Text(r.label, Modifier.weight(0.34f), style = MaterialTheme.typography.bodySmall, color = VqColors.Muted)
                Cell(r.cumul, 0.26f)
                Cell(r.instant, 0.20f)
                Cell(r.average, 0.20f)
            }
        }
    }
}

@Composable
private fun androidx.compose.foundation.layout.RowScope.Header(t: String, w: Float) {
    Text(t, Modifier.weight(w), style = MaterialTheme.typography.labelSmall, color = VqColors.Muted)
}

@Composable
private fun androidx.compose.foundation.layout.RowScope.Cell(t: String, w: Float, c: Color = Color.Unspecified, bold: Boolean = false) {
    Text(
        t,
        Modifier.weight(w),
        style = MaterialTheme.typography.bodySmall,
        color = c,
        fontWeight = if (bold) FontWeight.Bold else null,
        fontFamily = FontFamily.Monospace,
    )
}
