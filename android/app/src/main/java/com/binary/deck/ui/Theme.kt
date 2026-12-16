package com.binary.deck.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import com.binary.deck.model.ThemeConfig

fun parseHexColor(hex: String, fallback: Color = Color(0xFF38BDF8)): Color {
    return runCatching {
        val clean = hex.trim().removePrefix("#")
        val value = clean.toLong(16)
        when (clean.length) {
            6 -> Color((0xFF000000L or value).toInt())
            8 -> Color(value.toInt())
            else -> fallback
        }
    }.getOrDefault(fallback)
}

@Composable
fun BinaryTheme(
    themeConfig: ThemeConfig,
    content: @Composable () -> Unit,
) {
    val accent = parseHexColor(themeConfig.accentHex)
    val colors = if (themeConfig.darkMode) {
        darkColorScheme(
            primary = accent,
            onPrimary = Color(0xFF081018),
            background = Color(0xFF0B0F17),
            surface = Color(0xFF131A26),
            surfaceVariant = Color(0xFF1C2536),
            onBackground = Color(0xFFF1F5F9),
            onSurface = Color(0xFFF1F5F9),
            onSurfaceVariant = Color(0xFF94A3B8),
        )
    } else {
        lightColorScheme(
            primary = accent,
            background = Color(0xFFF8FAFC),
            surface = Color(0xFFFFFFFF),
            surfaceVariant = Color(0xFFE2E8F0),
            onBackground = Color(0xFF0F172A),
            onSurface = Color(0xFF0F172A),
        )
    }

    MaterialTheme(
        colorScheme = colors,
        content = content,
    )
}
