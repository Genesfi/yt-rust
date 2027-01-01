package com.ytrust.android.player

internal const val MAX_BEHIND_LIVE_WINDOW_RETRIES = 3
internal const val MAX_CONSECUTIVE_AUTOPLAY_SKIPS = 5
internal const val STARTUP_STALL_THRESHOLD_MS = 10_000L
internal const val MID_STREAM_STALL_THRESHOLD_MS = 9_000L
internal const val BUFFER_DESYNC_AHEAD_MS = 2_000L
internal const val REBUFFER_BURST_COUNT = 4
internal const val STREAM_UNAVAILABLE_MESSAGE = "Stream unavailable. Retry to resume."

/**
 * Pure input snapshot for player error recovery decisions.
 * Keeps Media3/Android dependencies out of [decidePlayerErrorAction].
 */
internal data class PlayerErrorContext(
    val errorCode: Int,
    val errorCodeName: String,
    val errorMessage: String,
    val isBehindLiveWindow: Boolean,
    val behindLiveWindowRetries: Int,
    val canRecoverFresh: Boolean,
    val httpStatusCode: Int?,
    val isLocalProxy: Boolean,
    val isLive: Boolean,
    val hasHlsUrl: Boolean,
    val alreadyOnHls: Boolean,
    val playingLiveDvrDash: Boolean,
    val isIosClient: Boolean,
    val isDirectTvSource: Boolean,
    val directRetryAttempted: Boolean,
    val hasActiveProxyUrls: Boolean,
    val hasSelectedQualityOption: Boolean,
    val autoplayCandidate: Boolean,
    val autoplayEnabled: Boolean,
    val consecutiveAutoplaySkips: Int,
    val isUnplayableOrMembers: Boolean,
)

internal sealed interface PlayerErrorDecision {
    data object RetryBehindLiveWindow : PlayerErrorDecision
    data object FallbackLiveDvrToHls : PlayerErrorDecision
    data object FallbackToAutoHls : PlayerErrorDecision
    data object RetryDirectMedia3 : PlayerErrorDecision
    data class RecoverStream(
        val forceFallback: Boolean,
        val directIosDenied: Boolean = false,
    ) : PlayerErrorDecision
    data object AdvanceAutoplay : PlayerErrorDecision
    data class ShowError(val message: String) : PlayerErrorDecision
}

/**
 * Decides how [YtPlayerController] should react to a playback error while
 * preventing infinite retry loops, preserving manual quality where possible,
 * and refusing to skip the current video when all sources are exhausted.
 */
internal fun decidePlayerErrorAction(ctx: PlayerErrorContext): PlayerErrorDecision {
    if (ctx.isBehindLiveWindow) {
        if (ctx.behindLiveWindowRetries < MAX_BEHIND_LIVE_WINDOW_RETRIES) {
            return PlayerErrorDecision.RetryBehindLiveWindow
        }
        if (ctx.canRecoverFresh) {
            return PlayerErrorDecision.RecoverStream(forceFallback = false)
        }
    }

    // Media3 groups I/O errors in 2xxx and parser errors in 3xxx.
    val streamFailure = ctx.errorCode in 2000..3999

    return when {
        ctx.playingLiveDvrDash && ctx.hasHlsUrl -> {
            PlayerErrorDecision.FallbackLiveDvrToHls
        }

        ctx.hasHlsUrl && !ctx.alreadyOnHls -> {
            PlayerErrorDecision.FallbackToAutoHls
        }

        ctx.isLocalProxy &&
            ctx.httpStatusCode == 403 &&
            !ctx.isLive &&
            !ctx.hasHlsUrl &&
            ctx.isIosClient &&
            !ctx.directRetryAttempted &&
            ctx.hasActiveProxyUrls -> {
            when {
                ctx.hasSelectedQualityOption -> PlayerErrorDecision.RetryDirectMedia3
                ctx.canRecoverFresh -> PlayerErrorDecision.RecoverStream(forceFallback = true)
                else -> PlayerErrorDecision.ShowError(STREAM_UNAVAILABLE_MESSAGE)
            }
        }

        ctx.isDirectTvSource && ctx.httpStatusCode == 403 -> {
            PlayerErrorDecision.ShowError(STREAM_UNAVAILABLE_MESSAGE)
        }

        ctx.canRecoverFresh && streamFailure -> {
            val directIosDenied = !ctx.isLocalProxy &&
                ctx.httpStatusCode == 403 &&
                ctx.directRetryAttempted &&
                ctx.isIosClient &&
                !ctx.isLive &&
                !ctx.hasHlsUrl
            PlayerErrorDecision.RecoverStream(
                forceFallback = true,
                directIosDenied = directIosDenied,
            )
        }

        ctx.autoplayCandidate &&
            ctx.autoplayEnabled &&
            ctx.consecutiveAutoplaySkips < MAX_CONSECUTIVE_AUTOPLAY_SKIPS &&
            ctx.isUnplayableOrMembers -> {
            PlayerErrorDecision.AdvanceAutoplay
        }

        else -> {
            PlayerErrorDecision.ShowError("Playback error: ${ctx.errorMessage}")
        }
    }
}

/**
 * Ordered recovery plan for prolonged buffering stalls or repeated rebuffer bursts.
 * Evaluated lazily by the caller so quality step-down only runs if earlier steps do not.
 */
internal sealed interface BufferingRecoveryPlan {
    data object None : BufferingRecoveryPlan
    data object RecoverStream : BufferingRecoveryPlan
    data class StepDownThenRecover(
        val canRecoverFresh: Boolean,
        val minQualityClass: UInt = 480u,
        val fallbackMinQualityClass: UInt = 360u,
    ) : BufferingRecoveryPlan
    data class StepDownOnly(val minQualityClass: UInt = 360u) : BufferingRecoveryPlan
}

internal fun stallThresholdMsFor(positionMs: Long): Long {
    return if (positionMs == 0L) STARTUP_STALL_THRESHOLD_MS else MID_STREAM_STALL_THRESHOLD_MS
}

internal fun decideBufferingStallPlan(
    isLive: Boolean,
    stalledForMs: Long,
    positionMs: Long,
    bufferedAheadMs: Long,
    canRecoverFresh: Boolean,
    autoStepDownCount: Int,
): BufferingRecoveryPlan {
    if (isLive || stalledForMs < stallThresholdMsFor(positionMs)) {
        return BufferingRecoveryPlan.None
    }
    if (canRecoverFresh && (positionMs == 0L || bufferedAheadMs >= BUFFER_DESYNC_AHEAD_MS || autoStepDownCount >= 1)) {
        // Startup stall, PTS/buffer desync, or repeated stall -> switch source
        // instead of stepping the same throttled stream down to 240p/144p.
        return BufferingRecoveryPlan.RecoverStream
    }
    if (autoStepDownCount < 1) {
        return BufferingRecoveryPlan.StepDownThenRecover(canRecoverFresh = canRecoverFresh)
    }
    return if (canRecoverFresh) {
        BufferingRecoveryPlan.RecoverStream
    } else {
        BufferingRecoveryPlan.StepDownOnly()
    }
}

internal fun decideRebufferBurstPlan(
    isLive: Boolean,
    recentRebufferCount: Int,
    canRecoverFresh: Boolean,
    autoStepDownCount: Int,
): BufferingRecoveryPlan {
    if (isLive || recentRebufferCount < REBUFFER_BURST_COUNT) {
        return BufferingRecoveryPlan.None
    }
    if (autoStepDownCount < 1) {
        return BufferingRecoveryPlan.StepDownThenRecover(canRecoverFresh = canRecoverFresh)
    }
    return if (canRecoverFresh) {
        BufferingRecoveryPlan.RecoverStream
    } else {
        BufferingRecoveryPlan.StepDownOnly()
    }
}
