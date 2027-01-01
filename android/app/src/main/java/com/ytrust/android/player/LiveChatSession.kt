package com.ytrust.android.player

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlin.math.abs

internal const val LIVE_CHAT_SEEK_RESYNC_MS = 8_000L
internal const val LIVE_CHAT_REPLAY_DRAIN_LEAD_MS = 500L
internal const val LIVE_CHAT_REPLAY_IMMEDIATE_LEAD_MS = 1_500L
internal const val LIVE_CHAT_REPLAY_PREFETCH_AHEAD_MS = 8_000L
internal const val LIVE_CHAT_REPLAY_LOOP_DELAY_MS = 500L
internal const val LIVE_CHAT_ERROR_RETRY_DELAY_MS = 3_000L

internal fun shouldResetReplayChat(previousPosMs: Long, currentPosMs: Long): Boolean {
    return abs(currentPosMs - previousPosMs) > LIVE_CHAT_SEEK_RESYNC_MS
}

internal fun shouldDiscardReplayResponse(requestPosMs: Long, postPosMs: Long): Boolean {
    return abs(postPosMs - requestPosMs) > LIVE_CHAT_SEEK_RESYNC_MS
}

internal fun clampLiveChatPollIntervalMs(rawMs: Long, isReplay: Boolean): Long {
    val minMs = if (isReplay) 1_500L else 1_000L
    return rawMs.coerceIn(minMs, 4_000L)
}

/**
 * Pure replay chat buffer that tracks seek resync, due message draining,
 * out-of-order sorting, and bounded pending capacity (removing evicted IDs
 * from [LiveChatSeenIds] so seeking back can reload them cleanly).
 */
internal class LiveChatReplayBuffer<T>(
    private val idOf: (T) -> String,
    private val offsetMsOf: (T) -> Long?,
    private val maxPending: Int = MAX_LIVE_CHAT_REPLAY_PENDING,
) {
    private val pending = mutableListOf<T>()

    val size: Int
        get() = pending.size

    fun isEmpty(): Boolean = pending.isEmpty()

    fun clear() {
        pending.clear()
    }

    fun isBufferLow(currentPosMs: Long): Boolean {
        val furthestPendingMs = pending.lastOrNull()?.let(offsetMsOf) ?: return true
        return currentPosMs + LIVE_CHAT_REPLAY_PREFETCH_AHEAD_MS >= furthestPendingMs
    }

    fun drainDue(currentPosMs: Long): List<T> {
        if (pending.isEmpty()) return emptyList()
        val cutoffMs = currentPosMs + LIVE_CHAT_REPLAY_DRAIN_LEAD_MS
        var dueCount = 0
        while (dueCount < pending.size) {
            val msgOff = offsetMsOf(pending[dueCount]) ?: 0L
            if (msgOff <= cutoffMs) dueCount++ else break
        }
        if (dueCount == 0) return emptyList()
        val due = pending.subList(0, dueCount).toList()
        pending.subList(0, dueCount).clear()
        return due
    }

    fun ingest(
        incoming: List<T>,
        postPosMs: Long,
        seenIds: LiveChatSeenIds,
    ): List<T> {
        val immediateCutoffMs = postPosMs + LIVE_CHAT_REPLAY_IMMEDIATE_LEAD_MS
        val dueNow = mutableListOf<T>()
        var addedPending = false
        for (msg in incoming) {
            if (!seenIds.add(idOf(msg))) continue
            val off = offsetMsOf(msg)
            if (off == null || off <= immediateCutoffMs) {
                dueNow += msg
            } else {
                pending += msg
                addedPending = true
            }
        }
        if (addedPending) {
            pending.sortBy { offsetMsOf(it) ?: 0L }
            if (pending.size > maxPending) {
                val dropped = pending.subList(maxPending, pending.size)
                dropped.forEach { seenIds.remove(idOf(it)) }
                dropped.clear()
            }
        }
        return dueNow
    }
}

/**
 * Owns the single active live/replay chat polling coroutine so player lifecycle
 * code only calls [start] and [cancel], while [CancellationException] is always
 * rethrown instead of writing a spurious error or sleeping after cancellation.
 */
internal class LiveChatPoller(
    private val scope: CoroutineScope,
) {
    private var job: Job? = null

    val isActive: Boolean
        get() = job?.isActive == true

    fun cancel() {
        job?.cancel()
        job = null
    }

    fun start(block: suspend CoroutineScope.() -> Unit) {
        job?.cancel()
        job = scope.launch {
            block()
        }
    }
}

internal suspend fun <T> runLiveChatRequest(
    onError: (String) -> Unit,
    block: suspend () -> T,
): T? {
    return try {
        block()
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        onError(e.message ?: "Live chat unavailable")
        null
    }
}
