package com.ytrust.android.player

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class LiveChatSeenIdsTest {
    private data class Msg(val id: String, val offsetMs: Long? = null)

    @Test(expected = IllegalArgumentException::class)
    fun rejectsNonPositiveCapacity() {
        LiveChatSeenIds(maxSize = 0)
    }

    @Test
    fun deduplicatesOverlappingPagesAndEvictsOldestFifo() {
        val seen = LiveChatSeenIds(maxSize = 4)

        assertTrue(seen.add("m1"))
        assertTrue(seen.add("m2"))
        assertTrue(seen.add("m3"))
        // Overlapping poll delivers m2 and m3 again plus m4.
        assertFalse(seen.add("m2"))
        assertFalse(seen.add("m3"))
        assertTrue(seen.add("m4"))
        assertEquals(4, seen.size)

        // Adding m5 evicts m1 (oldest inserted), keeping m2..m4.
        assertTrue(seen.add("m5"))
        assertEquals(4, seen.size)
        assertFalse(seen.contains("m1"))
        assertTrue(seen.contains("m2"))
        assertTrue(seen.contains("m3"))
        assertTrue(seen.contains("m4"))
        assertTrue(seen.contains("m5"))
        // m1 can be accepted again only after eviction beyond the window.
        assertTrue(seen.add("m1"))
        assertFalse(seen.contains("m2"))
    }

    @Test
    fun reconnectRetainsVisibleIdsAndRejectsRedeliveries() {
        val visible = (1..250).map { Msg("live-$it") }
        // Simulate closing and reopening chat (reset = false seeds from visible messages).
        val seen = LiveChatSeenIds().apply {
            seed(visible.map { it.id })
        }
        assertEquals(250, seen.size)

        val reconnectPage = visible.takeLast(40) + (251..260).map { Msg("live-$it") }
        val fresh = reconnectPage.filter { seen.add(it.id) }
        assertEquals((251..260).map { Msg("live-$it") }, fresh)

        val merged = appendUniqueChatMessages(visible, fresh) { it.id }
        assertEquals(250, merged.size)
        assertEquals(merged.size, merged.map { it.id }.toSet().size)
        assertEquals("live-11", merged.first().id)
        assertEquals("live-260", merged.last().id)
    }

    @Test
    fun chatModeSwitchAndVideoSwitchStartCleanly() {
        val topChatSeen = LiveChatSeenIds()
        assertTrue(topChatSeen.add("shared-msg-1"))
        assertTrue(topChatSeen.add("shared-msg-2"))
        assertFalse(topChatSeen.add("shared-msg-1"))

        // Switching chat view option (reset = true) or switching videos creates a fresh set.
        val liveChatSeen = LiveChatSeenIds()
        assertEquals(0, liveChatSeen.size)
        assertTrue(liveChatSeen.add("shared-msg-1"))
        assertTrue(liveChatSeen.add("shared-msg-2"))
    }

    @Test
    fun replaySeekClearsAndTrimmedFutureIdsBecomeEligibleAgain() {
        val seen = LiveChatSeenIds()
        val pendingReplay = mutableListOf<Msg>()
        val total = MAX_LIVE_CHAT_REPLAY_PENDING + 50

        for (i in 0 until total) {
            val m = Msg("replay-$i", offsetMs = i * 100L)
            if (seen.add(m.id)) {
                pendingReplay += m
            }
        }
        pendingReplay.sortBy { it.offsetMs ?: 0L }
        val dropped = pendingReplay.subList(MAX_LIVE_CHAT_REPLAY_PENDING, pendingReplay.size)
        val droppedIds = dropped.map { it.id }
        dropped.forEach { seen.remove(it.id) }
        dropped.clear()

        assertEquals(MAX_LIVE_CHAT_REPLAY_PENDING, seen.size)
        // Trimmed future messages can be re-fetched when playback reaches them.
        assertTrue(droppedIds.all { !seen.contains(it) })
        assertTrue(seen.add(droppedIds.first()))

        // Replay seek clears both pendingReplay and seenIds.
        pendingReplay.clear()
        seen.clear()
        assertEquals(0, seen.size)
        assertTrue(seen.add("replay-0"))
    }

    @Test
    fun simulatesOneHundredThousandUniqueMessagesWithBoundedRetention() {
        val seen = LiveChatSeenIds()
        var visible = emptyList<Msg>()
        val pageSize = 50
        val overlap = 10
        val totalUnique = 100_000
        var maxRetained = 0
        var nextId = 0

        while (nextId < totalUnique) {
            val pageStart = (nextId - overlap).coerceAtLeast(0)
            val pageEnd = (nextId + pageSize).coerceAtMost(totalUnique)
            val page = (pageStart until pageEnd).map { Msg("ChwKGkNJe${it}ABCDEFGHIJKL") }
            val fresh = page.filter { seen.add(it.id) }
            // Overlapping tail messages must never slip through.
            val expectedFreshCount = pageEnd - nextId
            assertEquals(expectedFreshCount, fresh.size)

            visible = appendUniqueChatMessages(visible, fresh) { it.id }
            assertTrue(visible.size <= MAX_LIVE_CHAT_VISIBLE_MESSAGES)
            assertEquals(visible.size, visible.map { it.id }.toSet().size)

            if (seen.size > maxRetained) maxRetained = seen.size
            assertTrue(seen.size <= LiveChatSeenIds.MAX_CAPACITY)
            nextId = pageEnd
        }

        assertEquals(LiveChatSeenIds.MAX_CAPACITY, maxRetained)
        assertEquals(LiveChatSeenIds.MAX_CAPACITY, seen.size)
        assertEquals(MAX_LIVE_CHAT_VISIBLE_MESSAGES, visible.size)
        assertEquals(visible.size, visible.map { it.id }.toSet().size)
        assertEquals("ChwKGkNJe${totalUnique - 1}ABCDEFGHIJKL", visible.last().id)
    }

    @Test
    fun appendUniqueChatMessagesProtectsVisibleKeysAfterSmallWindowEviction() {
        val existing = (1..250).map { Msg("m-$it") }
        val incoming = listOf(Msg("m-1"), Msg("m-250"), Msg("m-251"), Msg("m-251"))

        val merged = appendUniqueChatMessages(existing, incoming) { it.id }
        assertEquals(250, merged.size)
        assertEquals(250, merged.map { it.id }.toSet().size)
        assertEquals("m-2", merged.first().id)
        assertEquals("m-251", merged.last().id)
    }
}
