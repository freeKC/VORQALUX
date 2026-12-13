package com.vorqalux.receiver.start

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

/**
 * Kit graphique VORQALUX v1 (`assets/palette.json`, `assets/CHARTE.md`) pour les nouveaux écrans
 * (accueil, envoi, mode avancé) ; les écrans du récepteur gardent leur thème (application
 * progressive). Typographie : pile système (sans-serif), valeurs en monospace système.
 */
object VqBrand {
    val DeepSpace = Color(0xFF071827)
    val PhotonBlue = Color(0xFF43DDFF)
    val Spectrum = Color(0xFF9274FF)
    val Verified = Color(0xFF259D7D)

    /** Petits textes de réussite sur fond sombre (charte). */
    val VerifiedText = Color(0xFF59D5B0)
    val MutedDark = Color(0xFFA6BBD0)
    val Warning = Color(0xFFD99A45)
    val LightSurface = Color(0xFFF1F5F9)

    /** Surface de carte : Deep Space éclairci (fond sobre). */
    val Card = Color(0xFF0D2236)
    val Error = Color(0xFFFF8A80)
    val Mono = FontFamily.Monospace

    val scheme = darkColorScheme(
        primary = PhotonBlue,
        onPrimary = DeepSpace,
        primaryContainer = Color(0xFF0F3A52),
        onPrimaryContainer = LightSurface,
        secondary = Spectrum,
        onSecondary = DeepSpace,
        tertiary = Verified,
        background = DeepSpace,
        onBackground = LightSurface,
        surface = DeepSpace,
        onSurface = LightSurface,
        surfaceVariant = Card,
        onSurfaceVariant = MutedDark,
        surfaceContainer = Card,
        surfaceContainerHigh = Color(0xFF12304A),
        error = Error,
    )
}

@Composable
fun VqBrandTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = VqBrand.scheme, content = content)
}

/** Carte titrée. */
@Composable
fun BrandCard(title: String?, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Card(
        modifier = modifier.fillMaxWidth(),
        colors = CardDefaults.cardColors(containerColor = VqBrand.Card),
    ) {
        Column(Modifier.padding(16.dp)) {
            if (title != null) Text(title, style = MaterialTheme.typography.titleMedium, color = VqBrand.PhotonBlue)
            content()
        }
    }
}

/** Ligne clé : valeur (valeur en monospace). */
@Composable
fun BrandKeyValue(key: String, value: String) {
    Row(Modifier.fillMaxWidth().padding(vertical = 2.dp)) {
        Text(key, Modifier.weight(0.45f), style = MaterialTheme.typography.bodySmall, color = VqBrand.MutedDark)
        Text(value, Modifier.weight(0.55f), style = MaterialTheme.typography.bodySmall, fontFamily = VqBrand.Mono, textAlign = TextAlign.End)
    }
}
