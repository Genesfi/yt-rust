package com.ytrust.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ContentFilterPolicyTest {

    @Test
    fun parsesAndDeduplicatesSpoilerKeywords() {
        val parsed = parseSpoilerKeywords("  Ending , finale\nSPOILER, ending , ,  ")
        assertEquals(listOf("Ending", "finale", "SPOILER"), parsed)
        assertEquals("Ending, finale, SPOILER", formatSpoilerKeywords(parsed))
        assertTrue(parseSpoilerKeywords("  , \n ").isEmpty())
    }

    @Test
    fun hidesShortsOnlyWhenEnabledAndRespected() {
        val hideOn = ContentFilterSettings(hideShorts = true)
        assertTrue(shouldHideVideo("Funny cat", isShort = true, settings = hideOn, respectHideShorts = true))
        assertFalse(shouldHideVideo("Funny cat", isShort = true, settings = hideOn, respectHideShorts = false))
        assertFalse(shouldHideVideo("Full documentary", isShort = false, settings = hideOn, respectHideShorts = true))

        val hideOff = ContentFilterSettings(hideShorts = false)
        assertFalse(shouldHideVideo("Funny cat", isShort = true, settings = hideOff, respectHideShorts = true))
    }

    @Test
    fun matchesSpoilerKeywordsCaseInsensitively() {
        val settings = ContentFilterSettings(
            hideShorts = false,
            spoilerKeywords = listOf("Final Boss", "ending"),
        )
        assertTrue(shouldHideVideo("Beating the final boss!", isShort = false, settings = settings))
        assertTrue(shouldHideVideo("Movie ENDING Explained", isShort = false, settings = settings))
        assertFalse(shouldHideVideo("Gameplay trailer", isShort = false, settings = settings))
    }
}
