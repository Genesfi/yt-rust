package com.ytrust.android.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

@Immutable
data class YtColors(
    val background: Color,
    val surface: Color,
    val surfaceElevated: Color,
    val surfaceVariant: Color,
    val textPrimary: Color,
    val textSecondary: Color,
    val chipSelectedBg: Color,
    val chipSelectedText: Color,
    val chipUnselectedBg: Color,
    val chipUnselectedText: Color,
    val divider: Color,
    val ytRed: Color,
    val liveRed: Color,
    val linkBlue: Color,
    val membersGreen: Color,
    val shimmerBase: Color,
    val shimmerHighlight: Color,
    val isDark: Boolean,
)

val YtDarkColors = YtColors(
    background = Color(0xFF0F0F0F),
    surface = Color(0xFF0F0F0F),
    surfaceElevated = Color(0xFF212121),
    surfaceVariant = Color(0xFF272727),
    textPrimary = Color(0xFFF1F1F1),
    textSecondary = Color(0xFFAAAAAA),
    chipSelectedBg = Color(0xFFF1F1F1),
    chipSelectedText = Color(0xFF0F0F0F),
    chipUnselectedBg = Color(0xFF272727),
    chipUnselectedText = Color(0xFFF1F1F1),
    divider = Color(0xFF2A2A2A),
    ytRed = Color(0xFFFF0033),
    liveRed = Color(0xFFCC0000),
    linkBlue = Color(0xFF3EA6FF),
    membersGreen = Color(0xFF2BA640),
    shimmerBase = Color(0xFF1F1F1F),
    shimmerHighlight = Color(0xFF2E2E2E),
    isDark = true,
)

val YtLightColors = YtColors(
    background = Color(0xFFFFFFFF),
    surface = Color(0xFFFFFFFF),
    surfaceElevated = Color(0xFFF8F8F8),
    surfaceVariant = Color(0xFFF2F2F2),
    textPrimary = Color(0xFF0F0F0F),
    textSecondary = Color(0xFF606060),
    chipSelectedBg = Color(0xFF0F0F0F),
    chipSelectedText = Color(0xFFFFFFFF),
    chipUnselectedBg = Color(0xFFF2F2F2),
    chipUnselectedText = Color(0xFF0F0F0F),
    divider = Color(0xFFE5E5E5),
    ytRed = Color(0xFFFF0033),
    liveRed = Color(0xFFCC0000),
    linkBlue = Color(0xFF065FD4),
    membersGreen = Color(0xFF107516),
    shimmerBase = Color(0xFFEAEAEA),
    shimmerHighlight = Color(0xFFF6F6F6),
    isDark = false,
)

val LocalYtColors = staticCompositionLocalOf { YtDarkColors }

private val YtTypography = Typography(
    titleLarge = TextStyle(
        fontWeight = FontWeight.Bold,
        fontSize = 20.sp,
        lineHeight = 26.sp,
        letterSpacing = (-0.2).sp,
    ),
    titleMedium = TextStyle(
        fontWeight = FontWeight.SemiBold,
        fontSize = 16.sp,
        lineHeight = 22.sp,
    ),
    titleSmall = TextStyle(
        fontWeight = FontWeight.Medium,
        fontSize = 14.sp,
        lineHeight = 19.sp,
    ),
    bodyLarge = TextStyle(
        fontWeight = FontWeight.Normal,
        fontSize = 15.sp,
        lineHeight = 20.sp,
    ),
    bodyMedium = TextStyle(
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
        lineHeight = 19.sp,
    ),
    bodySmall = TextStyle(
        fontWeight = FontWeight.Normal,
        fontSize = 12.sp,
        lineHeight = 16.sp,
    ),
    labelLarge = TextStyle(
        fontWeight = FontWeight.Medium,
        fontSize = 14.sp,
        lineHeight = 18.sp,
    ),
    labelMedium = TextStyle(
        fontWeight = FontWeight.Medium,
        fontSize = 12.sp,
        lineHeight = 16.sp,
    ),
    labelSmall = TextStyle(
        fontWeight = FontWeight.Medium,
        fontSize = 10.sp,
        lineHeight = 12.sp,
    ),
)

@Composable
fun YtRustTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit,
) {
    val ytColors = if (darkTheme) YtDarkColors else YtLightColors
    val m3Scheme = if (darkTheme) {
        darkColorScheme(
            primary = ytColors.textPrimary,
            onPrimary = ytColors.background,
            secondary = ytColors.ytRed,
            background = ytColors.background,
            onBackground = ytColors.textPrimary,
            surface = ytColors.surface,
            onSurface = ytColors.textPrimary,
            surfaceVariant = ytColors.surfaceVariant,
            onSurfaceVariant = ytColors.textSecondary,
            surfaceContainer = ytColors.surfaceElevated,
            surfaceContainerHigh = ytColors.surfaceElevated,
            outline = ytColors.divider,
        )
    } else {
        lightColorScheme(
            primary = ytColors.textPrimary,
            onPrimary = ytColors.background,
            secondary = ytColors.ytRed,
            background = ytColors.background,
            onBackground = ytColors.textPrimary,
            surface = ytColors.surface,
            onSurface = ytColors.textPrimary,
            surfaceVariant = ytColors.surfaceVariant,
            onSurfaceVariant = ytColors.textSecondary,
            surfaceContainer = ytColors.surfaceElevated,
            surfaceContainerHigh = ytColors.surfaceElevated,
            outline = ytColors.divider,
        )
    }

    CompositionLocalProvider(LocalYtColors provides ytColors) {
        MaterialTheme(
            colorScheme = m3Scheme,
            typography = YtTypography,
            content = content,
        )
    }
}

object YtTheme {
    val colors: YtColors
        @Composable get() = LocalYtColors.current
}
