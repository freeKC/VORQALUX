package com.vorqalux.receiver.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

/** Couleurs d'état (carte des chunks, voies, alertes). */
object VqColors {
    val Background = Color(0xFF0E1116)
    val Surface = Color(0xFF171B22)
    val SurfaceHigh = Color(0xFF212733)
    val Accent = Color(0xFF7CC4FF)
    val Verified = Color(0xFF43A047)
    val Partial = Color(0xFFFFB300)
    val Decoding = Color(0xFFFFE082)
    val Missing = Color(0xFF3A404B)
    val Quarantine = Color(0xFFE53935)
    val Warning = Color(0xFFFFB74D)
    val Error = Color(0xFFFF6E6E)
    val Muted = Color(0xFF9AA5B4)
    val Locked = Color(0xFF4CE07A)
}

private val scheme = darkColorScheme(
    primary = VqColors.Accent,
    onPrimary = Color(0xFF00213A),
    primaryContainer = Color(0xFF1C3D5A),
    onPrimaryContainer = Color(0xFFD2E8FF),
    secondary = Color(0xFFB4C8DC),
    onSecondary = Color(0xFF1E2A36),
    secondaryContainer = Color(0xFF263241),
    onSecondaryContainer = Color(0xFFD6E4F2),
    tertiary = Color(0xFF9BD3B0),
    background = VqColors.Background,
    onBackground = Color(0xFFE6EAF0),
    surface = VqColors.Surface,
    onSurface = Color(0xFFE6EAF0),
    surfaceVariant = VqColors.SurfaceHigh,
    onSurfaceVariant = Color(0xFFC3CBD6),
    surfaceContainer = VqColors.Surface,
    surfaceContainerHigh = VqColors.SurfaceHigh,
    error = VqColors.Error,
)

@Composable
fun VqTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = scheme, content = content)
}
