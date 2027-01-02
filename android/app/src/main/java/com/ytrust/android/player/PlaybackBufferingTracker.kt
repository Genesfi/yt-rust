package com.ytrust.android.player

internal const val REBUFFER_WINDOW_MS = 25_000L
internal const val NETWORK_SWITCH_PROGRESS_TOLERANCE_MS = 250L

internal sealed interface BufferingWatchdogAction {
    data object None : BufferingWatchdogAction
    data class Stall(
        val stalledForMs: Long,
        val plan: BufferingRecoveryPlan,
    ) : BufferingWatchdogAction
    data class RebufferBurst(
        val plan: BufferingRecoveryPlan,
    ) : BufferingWatchdogAction
}

/**
 * Pure state machine tracking buffering duration and sliding-window rebuffer bursts,
 * free of Media3 and Android framework dependencies so transitions can be unit-tested.
 */
internal class PlaybackBufferingTracker {
    var bufferingStartedElapsedMs: Long = 0L
        private set

    private val recentRebuffersElapsed = ArrayDeque<Long>()

    val recentRebufferCount: Int
        get() = recentRebuffersElapsed.size

    fun reset() {
        bufferingStartedElapsedMs = 0L
        recentRebuffersElapsed.clear()
    }

    /**
     * Records a `Player.STATE_BUFFERING` transition.
     * Returns `true` when this event counts as a genuine mid-playback rebuffer.
     */
    fun onPlaybackStateChanged(
        isBuffering: Boolean,
        inSeekGrace: Boolean,
        hasStartedPlayback: Boolean,
        positionMs: Long,
        nowElapsedMs: Long,
    ): Boolean {
        if (!isBuffering) {
            bufferingStartedElapsedMs = 0L
            return false
        }
        if (inSeekGrace) {
            bufferingStartedElapsedMs = 0L
            return false
        }
        if (bufferingStartedElapsedMs == 0L) {
            bufferingStartedElapsedMs = nowElapsedMs
        }
        if (hasStartedPlayback && positionMs > 0L) {
            recentRebuffersElapsed.addLast(nowElapsedMs)
            while (
                recentRebuffersElapsed.isNotEmpty() &&
                nowElapsedMs - recentRebuffersElapsed.first() > REBUFFER_WINDOW_MS
            ) {
                recentRebuffersElapsed.removeFirst()
            }
            return true
        }
        return false
    }

    /**
     * Evaluates stall and rebuffer-burst recovery rules on each watchdog tick.
     */
    fun evaluateWatchdog(
        isBuffering: Boolean,
        inSeekGrace: Boolean,
        isLive: Boolean,
        positionMs: Long,
        bufferedPositionMs: Long,
        canRecoverFresh: Boolean,
        autoStepDownCount: Int,
        nowElapsedMs: Long,
    ): BufferingWatchdogAction {
        if (inSeekGrace) {
            reset()
            return BufferingWatchdogAction.None
        }
        if (isBuffering && bufferingStartedElapsedMs > 0L) {
            val stalledForMs = nowElapsedMs - bufferingStartedElapsedMs
            val plan = decideBufferingStallPlan(
                isLive = isLive,
                stalledForMs = stalledForMs,
                positionMs = positionMs,
                bufferedAheadMs = bufferedPositionMs - positionMs,
                canRecoverFresh = canRecoverFresh,
                autoStepDownCount = autoStepDownCount,
            )
            if (plan != BufferingRecoveryPlan.None) {
                bufferingStartedElapsedMs = nowElapsedMs
                return BufferingWatchdogAction.Stall(stalledForMs = stalledForMs, plan = plan)
            }
            return BufferingWatchdogAction.None
        }
        if (recentRebuffersElapsed.size >= REBUFFER_BURST_COUNT && !isLive) {
            val plan = decideRebufferBurstPlan(
                isLive = false,
                recentRebufferCount = recentRebuffersElapsed.size,
                canRecoverFresh = canRecoverFresh,
                autoStepDownCount = autoStepDownCount,
            )
            recentRebuffersElapsed.clear()
            return BufferingWatchdogAction.RebufferBurst(plan = plan)
        }
        return BufferingWatchdogAction.None
    }
}

internal fun isStuckBufferingAfterNetworkSwitch(
    isBuffering: Boolean,
    beforePositionMs: Long,
    afterPositionMs: Long,
): Boolean {
    return isBuffering && afterPositionMs <= beforePositionMs + NETWORK_SWITCH_PROGRESS_TOLERANCE_MS
}
