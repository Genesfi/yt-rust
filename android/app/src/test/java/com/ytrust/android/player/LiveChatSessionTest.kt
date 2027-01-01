package com.ytrust.android.player

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class LiveChatSessionTest {
    private data class Msg(val id: String, val offsetMs: Long?)

    @Test
    fun seekResyncAndStaleResponseGuardsUseEightSecondWindow() {
        assertFalse(shouldResetReplayChat(10_000L, 18_000L))
        assertTrue(shouldResetReplayChat(10_000L, 18_001L))
        assertTrue(shouldResetReplayChat(20_000L, 11_999L))

        assertFalse(shouldDiscardReplayResponse(30_000L, 38_000L))
        assertTrue(shouldDiscardReplayResponse(30_000L, 38_001L))
        assertTrue(shouldDiscardReplayResponse(30_000L, 21_999L))
    }

    @Test
    fun clampsPollIntervalSeparatelyForLiveAndReplay() {
        assertEquals(1_000L, clampLiveChatPollIntervalMs(200L, isReplay = false))
        assertEquals(2_500L, clampLiveChatPollIntervalMs(2_500L, isReplay = false))
        assertEquals(4_000L, clampLiveChatPollIntervalMs(9_000L, isReplay = false))

        assertEquals(1_500L, clampLiveChatPollIntervalMs(200L, isReplay = true))
        assertEquals(3_000L, clampLiveChatPollIntervalMs(3_000L, isReplay = true))
        assertEquals(4_000L, clampLiveChatPollIntervalMs(9_000L, isReplay = true))
    }

    @Test
    fun replayBufferIngestsSortsDrainsAndTracksLowWatermark() {
        val seen = LiveChatSeenIds()
        val buffer = LiveChatReplayBuffer<Msg>(idOf = { it.id }, offsetMsOf = { it.offsetMs })

        assertTrue(buffer.isBufferLow(0L))
        val dueNow = buffer.ingest(
            incoming = listOf(
                Msg("no-offset", null),
                Msg("immediate", 11_400L),
                Msg("future-late", 25_000L),
                Msg("future-early", 14_000L),
                Msg("immediate", 11_400L), // duplicate ignored
            ),
            postPosMs = 10_000L,
            seenIds = seen,
        )
        assertEquals(listOf("no-offset", "immediate"), dueNow.map { it.id })
        assertEquals(2, buffer.size)
        assertFalse(buffer.isBufferLow(10_000L))
        assertTrue(buffer.isBufferLow(17_000L))

        val firstDrain = buffer.drainDue(13_600L)
        assertEquals(listOf("future-early"), firstDrain.map { it.id })
        assertEquals(1, buffer.size)

        val secondDrain = buffer.drainDue(24_600L)
        assertEquals(listOf("future-late"), secondDrain.map { it.id })
        assertTrue(buffer.isEmpty())
    }

    @Test
    fun replayBufferEvictsFurthestFutureMessagesAndReleasesTheirIds() {
        val seen = LiveChatSeenIds()
        val buffer = LiveChatReplayBuffer<Msg>(
            idOf = { it.id },
            offsetMsOf = { it.offsetMs },
            maxPending = 2,
        )

        val due = buffer.ingest(
            incoming = listOf(
                Msg("f3", 30_000L),
                Msg("f1", 10_000L),
                Msg("f2", 20_000L),
            ),
            postPosMs = 0L,
            seenIds = seen,
        )
        assertTrue(due.isEmpty())
        assertEquals(2, buffer.size)
        assertTrue(seen.contains("f1"))
        assertTrue(seen.contains("f2"))
        assertFalse(seen.contains("f3"))

        // Re-fetching f3 later is accepted because its ID was released on eviction.
        assertTrue(seen.add("f3"))
    }
}
