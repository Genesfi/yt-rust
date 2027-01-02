package com.ytrust.android.player

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PlaybackBufferingTrackerTest {

    @Test
    fun ignoresBufferingAndClearsStateDuringSeekGrace() {
        val tracker = PlaybackBufferingTracker()
        assertTrue(
            tracker.onPlaybackStateChanged(
                isBuffering = true,
                inSeekGrace = false,
                hasStartedPlayback = true,
                positionMs = 5_000L,
                nowElapsedMs = 1_000L,
            ),
        )
        assertEquals(1_000L, tracker.bufferingStartedElapsedMs)
        assertEquals(1, tracker.recentRebufferCount)

        // Buffering during seek grace clears start timestamp without adding a rebuffer.
        assertFalse(
            tracker.onPlaybackStateChanged(
                isBuffering = true,
                inSeekGrace = true,
                hasStartedPlayback = true,
                positionMs = 15_000L,
                nowElapsedMs = 2_000L,
            ),
        )
        assertEquals(0L, tracker.bufferingStartedElapsedMs)
        assertEquals(1, tracker.recentRebufferCount)

        // Watchdog during seek grace clears the rebuffer window completely.
        val action = tracker.evaluateWatchdog(
            isBuffering = true,
            inSeekGrace = true,
            isLive = false,
            positionMs = 15_000L,
            bufferedPositionMs = 15_000L,
            canRecoverFresh = true,
            autoStepDownCount = 0,
            nowElapsedMs = 2_500L,
        )
        assertEquals(BufferingWatchdogAction.None, action)
        assertEquals(0L, tracker.bufferingStartedElapsedMs)
        assertEquals(0, tracker.recentRebufferCount)
    }

    @Test
    fun tracksStartupBufferingWithoutCountingAsRebuffer() {
        val tracker = PlaybackBufferingTracker()
        assertFalse(
            tracker.onPlaybackStateChanged(
                isBuffering = true,
                inSeekGrace = false,
                hasStartedPlayback = false,
                positionMs = 0L,
                nowElapsedMs = 500L,
            ),
        )
        assertEquals(500L, tracker.bufferingStartedElapsedMs)
        assertEquals(0, tracker.recentRebufferCount)

        // Before threshold -> no action.
        assertEquals(
            BufferingWatchdogAction.None,
            tracker.evaluateWatchdog(
                isBuffering = true,
                inSeekGrace = false,
                isLive = false,
                positionMs = 0L,
                bufferedPositionMs = 0L,
                canRecoverFresh = true,
                autoStepDownCount = 0,
                nowElapsedMs = 500L + STARTUP_STALL_THRESHOLD_MS - 1L,
            ),
        )

        // At threshold -> RecoverStream and resets bufferingStartedElapsedMs to now.
        val action = tracker.evaluateWatchdog(
            isBuffering = true,
            inSeekGrace = false,
            isLive = false,
            positionMs = 0L,
            bufferedPositionMs = 0L,
            canRecoverFresh = true,
            autoStepDownCount = 0,
            nowElapsedMs = 500L + STARTUP_STALL_THRESHOLD_MS,
        )
        assertEquals(
            BufferingWatchdogAction.Stall(
                stalledForMs = STARTUP_STALL_THRESHOLD_MS,
                plan = BufferingRecoveryPlan.RecoverStream,
            ),
            action,
        )
        assertEquals(500L + STARTUP_STALL_THRESHOLD_MS, tracker.bufferingStartedElapsedMs)
    }

    @Test
    fun triggersRebufferBurstWithinWindowAndPrunesOldEvents() {
        val tracker = PlaybackBufferingTracker()
        // Old event outside the 25s sliding window should be pruned.
        tracker.onPlaybackStateChanged(true, false, true, 10_000L, 1_000L)
        tracker.onPlaybackStateChanged(false, false, true, 10_000L, 2_000L)

        // Four rebuffers starting at 30_000L prune the 1_000L event and hit REBUFFER_BURST_COUNT.
        tracker.onPlaybackStateChanged(true, false, true, 20_000L, 30_000L)
        tracker.onPlaybackStateChanged(false, false, true, 20_000L, 31_000L)
        assertEquals(1, tracker.recentRebufferCount)

        tracker.onPlaybackStateChanged(true, false, true, 21_000L, 32_000L)
        tracker.onPlaybackStateChanged(false, false, true, 21_000L, 33_000L)
        tracker.onPlaybackStateChanged(true, false, true, 22_000L, 34_000L)
        tracker.onPlaybackStateChanged(false, false, true, 22_000L, 35_000L)
        tracker.onPlaybackStateChanged(true, false, true, 23_000L, 36_000L)
        tracker.onPlaybackStateChanged(false, false, true, 23_000L, 37_000L)
        assertEquals(REBUFFER_BURST_COUNT, tracker.recentRebufferCount)

        // Live stream does not trigger burst recovery and keeps events untouched.
        assertEquals(
            BufferingWatchdogAction.None,
            tracker.evaluateWatchdog(
                isBuffering = false,
                inSeekGrace = false,
                isLive = true,
                positionMs = 23_000L,
                bufferedPositionMs = 25_000L,
                canRecoverFresh = true,
                autoStepDownCount = 0,
                nowElapsedMs = 38_000L,
            ),
        )
        assertEquals(REBUFFER_BURST_COUNT, tracker.recentRebufferCount)

        // VOD triggers burst recovery and clears the window.
        val action = tracker.evaluateWatchdog(
            isBuffering = false,
            inSeekGrace = false,
            isLive = false,
            positionMs = 23_000L,
            bufferedPositionMs = 25_000L,
            canRecoverFresh = true,
            autoStepDownCount = 0,
            nowElapsedMs = 38_000L,
        )
        assertEquals(
            BufferingWatchdogAction.RebufferBurst(
                plan = BufferingRecoveryPlan.StepDownThenRecover(canRecoverFresh = true),
            ),
            action,
        )
        assertEquals(0, tracker.recentRebufferCount)
    }

    @Test
    fun detectsStuckBufferingAfterNetworkSwitch() {
        assertTrue(isStuckBufferingAfterNetworkSwitch(true, 10_000L, 10_250L))
        assertFalse(isStuckBufferingAfterNetworkSwitch(true, 10_000L, 10_251L))
        assertFalse(isStuckBufferingAfterNetworkSwitch(false, 10_000L, 10_000L))
    }

    @Test
    fun resetClearsTimestampAndRebufferHistory() {
        val tracker = PlaybackBufferingTracker()
        tracker.onPlaybackStateChanged(true, false, true, 5_000L, 1_000L)
        assertEquals(1_000L, tracker.bufferingStartedElapsedMs)
        assertEquals(1, tracker.recentRebufferCount)

        tracker.reset()
        assertEquals(0L, tracker.bufferingStartedElapsedMs)
        assertEquals(0, tracker.recentRebufferCount)
    }
}
