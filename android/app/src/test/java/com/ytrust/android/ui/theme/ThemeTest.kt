package com.ytrust.android.ui.theme

import androidx.compose.ui.graphics.Color
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ThemeTest {

    @Test
    fun themeModeCyclesThroughDarkOledLightSystem() {
        assertEquals("oled", nextThemeMode("dark"))
        assertEquals("light", nextThemeMode("oled"))
        assertEquals("system", nextThemeMode("light"))
        assertEquals("dark", nextThemeMode("system"))
        assertEquals("dark", nextThemeMode("unknown"))
    }

    @Test
    fun oledAndDarkModesAlwaysResolveAsDark() {
        assertTrue(isDarkThemeMode("dark", systemDark = false))
        assertTrue(isDarkThemeMode("oled", systemDark = false))
        assertFalse(isDarkThemeMode("light", systemDark = true))
        assertTrue(isDarkThemeMode("system", systemDark = true))
        assertFalse(isDarkThemeMode("system", systemDark = false))
    }

    @Test
    fun oledPaletteUsesPureBlackAndAppliesSelectedAccent() {
        val oled = resolveThemeColors(
            darkTheme = true,
            oledTheme = true,
            accentKey = YtAccentPreset.Emerald.key,
        )
        assertEquals(Color(0xFF000000), oled.background)
        assertEquals(Color(0xFF000000), oled.surface)
        assertEquals(YtAccentPreset.Emerald.darkColor, oled.linkBlue)
        assertEquals(Color.Black, oled.onAccent)
        assertTrue(oled.isDark)

        val light = resolveThemeColors(
            darkTheme = false,
            oledTheme = true,
            accentKey = YtAccentPreset.Violet.key,
        )
        assertEquals(YtLightColors.background, light.background)
        assertEquals(YtAccentPreset.Violet.lightColor, light.linkBlue)
        assertEquals(Color.White, light.onAccent)
        assertFalse(light.isDark)

        val fallback = resolveThemeColors(
            darkTheme = true,
            oledTheme = false,
            accentKey = "missing-key",
        )
        assertEquals(YtDarkColors.background, fallback.background)
        assertEquals(YtAccentPreset.Default.darkColor, fallback.linkBlue)
    }
}
