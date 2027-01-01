package com.ytrust.android.player

import org.junit.Assert.assertEquals
import org.junit.Test

class PlaybackRecoveryPolicyTest {
    private fun baseError(
        errorCode: Int = 2004,
        errorCodeName: String = "ERROR_CODE_IO_BAD_HTTP_STATUS",
        errorMessage: String = "Bad HTTP status",
        isBehindLiveWindow: Boolean = false,
        behindLiveWindowRetries: Int = 0,
        canRecoverFresh: Boolean = true,
        httpStatusCode: Int? = null,
        isLocalProxy: Boolean = false,
        isLive: Boolean = false,
        hasHlsUrl: Boolean = false,
        alreadyOnHls: Boolean = false,
        playingLiveDvrDash: Boolean = false,
        isIosClient: Boolean = false,
        isDirectTvSource: Boolean = false,
        directRetryAttempted: Boolean = false,
        hasActiveProxyUrls: Boolean = false,
        hasSelectedQualityOption: Boolean = true,
        autoplayCandidate: Boolean = false,
        autoplayEnabled: Boolean = false,
        consecutiveAutoplaySkips: Int = 0,
        isUnplayableOrMembers: Boolean = false,
    ) = PlayerErrorContext(
        errorCode = errorCode,
        errorCodeName = errorCodeName,
        errorMessage = errorMessage,
        isBehindLiveWindow = isBehindLiveWindow,
        behindLiveWindowRetries = behindLiveWindowRetries,
        canRecoverFresh = canRecoverFresh,
        httpStatusCode = httpStatusCode,
        isLocalProxy = isLocalProxy,
        isLive = isLive,
        hasHlsUrl = hasHlsUrl,
        alreadyOnHls = alreadyOnHls,
        playingLiveDvrDash = playingLiveDvrDash,
        isIosClient = isIosClient,
        isDirectTvSource = isDirectTvSource,
        directRetryAttempted = directRetryAttempted,
        hasActiveProxyUrls = hasActiveProxyUrls,
        hasSelectedQualityOption = hasSelectedQualityOption,
        autoplayCandidate = autoplayCandidate,
        autoplayEnabled = autoplayEnabled,
        consecutiveAutoplaySkips = consecutiveAutoplaySkips,
        isUnplayableOrMembers = isUnplayableOrMembers,
    )

    @Test
    fun behindLiveWindowRetriesThreeTimesThenRecoversWithoutForceFallback() {
        for (attempt in 0 until MAX_BEHIND_LIVE_WINDOW_RETRIES) {
            assertEquals(
                PlayerErrorDecision.RetryBehindLiveWindow,
                decidePlayerErrorAction(
                    baseError(
                        errorCode = 1002,
                        isLive = true,
                        isBehindLiveWindow = true,
                        behindLiveWindowRetries = attempt,
                    ),
                ),
            )
        }
        assertEquals(
            PlayerErrorDecision.RecoverStream(forceFallback = false),
            decidePlayerErrorAction(
                baseError(
                    errorCode = 1002,
                    isLive = true,
                    isBehindLiveWindow = true,
                    behindLiveWindowRetries = MAX_BEHIND_LIVE_WINDOW_RETRIES,
                    canRecoverFresh = true,
                ),
            ),
        )
        assertEquals(
            PlayerErrorDecision.ShowError("Playback error: Bad HTTP status"),
            decidePlayerErrorAction(
                baseError(
                    errorCode = 1002,
                    isLive = true,
                    isBehindLiveWindow = true,
                    behindLiveWindowRetries = MAX_BEHIND_LIVE_WINDOW_RETRIES,
                    canRecoverFresh = false,
                ),
            ),
        )
    }

    @Test
    fun liveDvrDashFallsBackToHlsBeforeGenericHlsBranch() {
        assertEquals(
            PlayerErrorDecision.FallbackLiveDvrToHls,
            decidePlayerErrorAction(
                baseError(
                    isLive = true,
                    playingLiveDvrDash = true,
                    hasHlsUrl = true,
                    alreadyOnHls = true,
                ),
            ),
        )
    }

    @Test
    fun nonHlsFallsBackToAutoHlsOnce() {
        assertEquals(
            PlayerErrorDecision.FallbackToAutoHls,
            decidePlayerErrorAction(baseError(hasHlsUrl = true, alreadyOnHls = false)),
        )
        assertEquals(
            PlayerErrorDecision.RecoverStream(forceFallback = true),
            decidePlayerErrorAction(baseError(hasHlsUrl = true, alreadyOnHls = true)),
        )
    }

    @Test
    fun localProxyIos403RetriesDirectOnceThenSignalsDirectIosDenied() {
        assertEquals(
            PlayerErrorDecision.RetryDirectMedia3,
            decidePlayerErrorAction(
                baseError(
                    isLocalProxy = true,
                    httpStatusCode = 403,
                    isIosClient = true,
                    hasActiveProxyUrls = true,
                    directRetryAttempted = false,
                    hasSelectedQualityOption = true,
                ),
            ),
        )
        assertEquals(
            PlayerErrorDecision.RecoverStream(forceFallback = true),
            decidePlayerErrorAction(
                baseError(
                    isLocalProxy = true,
                    httpStatusCode = 403,
                    isIosClient = true,
                    hasActiveProxyUrls = true,
                    directRetryAttempted = false,
                    hasSelectedQualityOption = false,
                    canRecoverFresh = true,
                ),
            ),
        )
        assertEquals(
            PlayerErrorDecision.ShowError(STREAM_UNAVAILABLE_MESSAGE),
            decidePlayerErrorAction(
                baseError(
                    isLocalProxy = true,
                    httpStatusCode = 403,
                    isIosClient = true,
                    hasActiveProxyUrls = true,
                    directRetryAttempted = false,
                    hasSelectedQualityOption = false,
                    canRecoverFresh = false,
                ),
            ),
        )
        assertEquals(
            PlayerErrorDecision.RecoverStream(forceFallback = true, directIosDenied = true),
            decidePlayerErrorAction(
                baseError(
                    isLocalProxy = false,
                    httpStatusCode = 403,
                    isIosClient = true,
                    directRetryAttempted = true,
                    canRecoverFresh = true,
                ),
            ),
        )
    }

    @Test
    fun directTv403StopsWithoutLoopingOrAdvancingQueue() {
        assertEquals(
            PlayerErrorDecision.ShowError(STREAM_UNAVAILABLE_MESSAGE),
            decidePlayerErrorAction(
                baseError(
                    isDirectTvSource = true,
                    httpStatusCode = 403,
                    autoplayCandidate = true,
                    autoplayEnabled = true,
                    isUnplayableOrMembers = true,
                ),
            ),
        )
    }

    @Test
    fun autoplayAdvancesOnlyForUnplayableMembersWithinSkipLimit() {
        assertEquals(
            PlayerErrorDecision.AdvanceAutoplay,
            decidePlayerErrorAction(
                baseError(
                    errorCode = 1000,
                    canRecoverFresh = false,
                    autoplayCandidate = true,
                    autoplayEnabled = true,
                    consecutiveAutoplaySkips = MAX_CONSECUTIVE_AUTOPLAY_SKIPS - 1,
                    isUnplayableOrMembers = true,
                ),
            ),
        )
        assertEquals(
            PlayerErrorDecision.ShowError("Playback error: Bad HTTP status"),
            decidePlayerErrorAction(
                baseError(
                    errorCode = 1000,
                    canRecoverFresh = false,
                    autoplayCandidate = true,
                    autoplayEnabled = true,
                    consecutiveAutoplaySkips = MAX_CONSECUTIVE_AUTOPLAY_SKIPS,
                    isUnplayableOrMembers = true,
                ),
            ),
        )
    }

    @Test
    fun bufferingStallExcludesLiveAndUsesModeThresholds() {
        assertEquals(
            BufferingRecoveryPlan.None,
            decideBufferingStallPlan(
                isLive = true,
                stalledForMs = 30_000L,
                positionMs = 0L,
                bufferedAheadMs = 0L,
                canRecoverFresh = true,
                autoStepDownCount = 0,
            ),
        )
        assertEquals(
            BufferingRecoveryPlan.None,
            decideBufferingStallPlan(
                isLive = false,
                stalledForMs = STARTUP_STALL_THRESHOLD_MS - 1L,
                positionMs = 0L,
                bufferedAheadMs = 0L,
                canRecoverFresh = true,
                autoStepDownCount = 0,
            ),
        )
        assertEquals(
            BufferingRecoveryPlan.RecoverStream,
            decideBufferingStallPlan(
                isLive = false,
                stalledForMs = STARTUP_STALL_THRESHOLD_MS,
                positionMs = 0L,
                bufferedAheadMs = 0L,
                canRecoverFresh = true,
                autoStepDownCount = 0,
            ),
        )
        assertEquals(
            BufferingRecoveryPlan.RecoverStream,
            decideBufferingStallPlan(
                isLive = false,
                stalledForMs = MID_STREAM_STALL_THRESHOLD_MS,
                positionMs = 45_000L,
                bufferedAheadMs = BUFFER_DESYNC_AHEAD_MS,
                canRecoverFresh = true,
                autoStepDownCount = 0,
            ),
        )
        assertEquals(
            BufferingRecoveryPlan.StepDownThenRecover(canRecoverFresh = true),
            decideBufferingStallPlan(
                isLive = false,
                stalledForMs = MID_STREAM_STALL_THRESHOLD_MS,
                positionMs = 45_000L,
                bufferedAheadMs = 500L,
                canRecoverFresh = true,
                autoStepDownCount = 0,
            ),
        )
        assertEquals(
            BufferingRecoveryPlan.StepDownOnly(),
            decideBufferingStallPlan(
                isLive = false,
                stalledForMs = MID_STREAM_STALL_THRESHOLD_MS,
                positionMs = 45_000L,
                bufferedAheadMs = 500L,
                canRecoverFresh = false,
                autoStepDownCount = 1,
            ),
        )
    }

    @Test
    fun rebufferBurstStepsDownBeforeRecoveringAndSkipsLive() {
        assertEquals(
            BufferingRecoveryPlan.None,
            decideRebufferBurstPlan(
                isLive = true,
                recentRebufferCount = 10,
                canRecoverFresh = true,
                autoStepDownCount = 0,
            ),
        )
        assertEquals(
            BufferingRecoveryPlan.None,
            decideRebufferBurstPlan(
                isLive = false,
                recentRebufferCount = REBUFFER_BURST_COUNT - 1,
                canRecoverFresh = true,
                autoStepDownCount = 0,
            ),
        )
        assertEquals(
            BufferingRecoveryPlan.StepDownThenRecover(canRecoverFresh = true),
            decideRebufferBurstPlan(
                isLive = false,
                recentRebufferCount = REBUFFER_BURST_COUNT,
                canRecoverFresh = true,
                autoStepDownCount = 0,
            ),
        )
        assertEquals(
            BufferingRecoveryPlan.RecoverStream,
            decideRebufferBurstPlan(
                isLive = false,
                recentRebufferCount = REBUFFER_BURST_COUNT,
                canRecoverFresh = true,
                autoStepDownCount = 1,
            ),
        )
        assertEquals(
            BufferingRecoveryPlan.StepDownOnly(),
            decideRebufferBurstPlan(
                isLive = false,
                recentRebufferCount = REBUFFER_BURST_COUNT,
                canRecoverFresh = false,
                autoStepDownCount = 1,
            ),
        )
    }
}
