package com.ytrust.android.player

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.Build
import android.os.PowerManager
import android.os.SystemClock
import android.widget.Toast
import androidx.annotation.OptIn
import androidx.core.content.ContextCompat
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.HttpDataSource
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.SeekParameters
import androidx.media3.exoplayer.dash.DashMediaSource
import androidx.media3.exoplayer.hls.HlsMediaSource
import androidx.media3.exoplayer.source.MediaSource
import androidx.media3.exoplayer.source.MergingMediaSource
import androidx.media3.exoplayer.source.ProgressiveMediaSource
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import com.ytrust.android.data.AppNetwork
import com.ytrust.android.data.DIRECT_TV_SOURCE
import com.ytrust.android.data.YtRepository
import com.ytrust.android.diag.AndroidDiagnostics
import com.ytrust.android.ui.components.mergeCommentEmotes
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import uniffi.yt_core_ffi.AndroidAiCutPreset
import com.ytrust.android.data.encodeMention
import uniffi.yt_core_ffi.AndroidCommentItem
import uniffi.yt_core_ffi.AndroidCommentSortOption
import uniffi.yt_core_ffi.AndroidCutSegment
import uniffi.yt_core_ffi.AndroidDeArrowBranding
import kotlin.math.abs
import kotlin.math.roundToInt
import uniffi.yt_core_ffi.AndroidLiveChatEmote
import uniffi.yt_core_ffi.AndroidLiveChatMessage
import uniffi.yt_core_ffi.AndroidLiveChatPoll
import uniffi.yt_core_ffi.AndroidLiveChatPollAction
import uniffi.yt_core_ffi.AndroidLiveChatViewOption
import uniffi.yt_core_ffi.AndroidNotificationLevel
import uniffi.yt_core_ffi.AndroidSponsorCategory
import uniffi.yt_core_ffi.AndroidSponsorSegment
import uniffi.yt_core_ffi.AndroidTranscriptCue
import uniffi.yt_core_ffi.AndroidUpNextChip
import uniffi.yt_core_ffi.AndroidUpNextFilterMode
import uniffi.yt_core_ffi.AndroidVideoFormat
import uniffi.yt_core_ffi.AndroidVideoItem
import uniffi.yt_core_ffi.AndroidWatchData
import uniffi.yt_core_ffi.AndroidWatchtimeHandle

data class QualityOption(
    val id: String,
    val label: String,
    val badge: String?,
    val qualityClass: UInt,
    val format: AndroidVideoFormat?,
    val isAutoHls: Boolean = false,
)

internal fun buildQualityOptions(data: AndroidWatchData): List<QualityOption> {
    val list = mutableListOf<QualityOption>()
    if (!data.hlsUrl.isNullOrBlank()) {
        list.add(
            QualityOption(
                id = "auto_hls",
                label = "Auto",
                badge = if (data.isLive) "LIVE" else null,
                qualityClass = 9999u,
                format = null,
                isAutoHls = true,
            ),
        )
    }

    val grouped = data.videoFormats.groupBy { fmt ->
        val highFps = fmt.fps > 45u
        fmt.qualityClass to highFps
    }
    val sortedKeys = grouped.keys.sortedWith(
        compareByDescending<Pair<UInt, Boolean>> { it.first }.thenByDescending { it.second },
    )
    for (key in sortedKeys) {
        val candidates = grouped[key].orEmpty()
        val best = candidates.maxByOrNull { fmt ->
            val isLongVod = data.durationSecs >= 1800.0
            val codecScore = when (fmt.codecFamily) {
                "VP9" -> if (isLongVod) 340 else 250
                "H.264" -> 300
                "AV1" -> 200
                else -> 100
            }
            val hlsBonus = if (fmt.url.contains(".m3u8")) 10 else 0
            codecScore + hlsBonus
        } ?: continue
        list.add(
            QualityOption(
                id = "itag_${best.itag}_${best.qualityLabel}",
                label = best.qualityLabel,
                badge = best.qualityBadge,
                qualityClass = best.qualityClass,
                format = best,
            ),
        )
    }
    return list
}

internal fun defaultWatchQuality(options: List<QualityOption>, maxHeight: Int, live: Boolean): QualityOption? {
    if (options.isEmpty()) return null
    val cap = maxHeight.toUInt()
    val nonAuto = options.filter { !it.isAutoHls }
    if (live || nonAuto.isEmpty()) {
        options.firstOrNull { it.isAutoHls }?.let { return it }
    }
    val capped = if (cap > 0u) {
        nonAuto.firstOrNull { it.qualityClass <= cap }
    } else {
        null
    }
    return capped ?: nonAuto.firstOrNull { it.qualityClass <= 1080u } ?: options.first()
}

data class PlaybackProgressState(
    val positionMs: Long = 0L,
    val durationMs: Long = 0L,
    val bufferedPositionMs: Long = 0L,
    val isLiveSeekable: Boolean = false,
    val isAtLiveEdge: Boolean = true,
    val sleepTimerRemainingMs: Long? = null,
)

data class LastSponsorSkipInfo(
    val segStart: Double,
    val segEnd: Double,
    val fromPosMs: Long,
    val category: AndroidSponsorCategory,
    val shownAtElapsedMs: Long,
)

data class PlayerUiState(
    val activeVideo: AndroidVideoItem? = null,
    val watchData: AndroidWatchData? = null,
    val isLoadingWatch: Boolean = false,
    val watchError: String? = null,
    val isExpanded: Boolean = false,
    val isFullscreen: Boolean = false,
    val isPlaying: Boolean = false,
    val isBuffering: Boolean = false,
    val playbackSpeed: Float = 1.0f,
    val isHolding2x: Boolean = false,
    val isZoomFill: Boolean = false,
    val audioOnlyMode: Boolean = false,
    val backgroundPlaybackEnabled: Boolean = true,
    val autoplayEnabled: Boolean = true,
    val sleepTimerEndOfVideo: Boolean = false,
    val qualities: List<QualityOption> = emptyList(),
    val selectedQualityId: String = "auto",
    val selectedAudioTrackIndex: Int = 0,
    val captionsEnabled: Boolean = false,
    val selectedCaptionIndex: Int = 0,
    val selectedCaptionTlang: String? = null,
    val transcriptCues: List<AndroidTranscriptCue> = emptyList(),
    val isLoadingTranscript: Boolean = false,
    val transcriptError: String? = null,
    val queue: List<AndroidVideoItem> = emptyList(),
    val queueIndex: Int = -1,
    val isLikedLocal: Boolean = false,
    val isDislikedLocal: Boolean = false,
    val isSubscribedLocal: Boolean = false,
    val notificationLevel: AndroidNotificationLevel = AndroidNotificationLevel.PERSONALIZED,
    val comments: List<AndroidCommentItem> = emptyList(),
    val commentEmotes: List<AndroidLiveChatEmote> = emptyList(),
    val commentsNextToken: String? = null,
    val commentsCreateParams: String? = null,
    val commentSortOptions: List<AndroidCommentSortOption> = emptyList(),
    val selectedCommentSortIdx: Int = 0,
    val isLoadingComments: Boolean = false,
    val expandedReplies: Map<String, List<AndroidCommentItem>> = emptyMap(),
    val loadingReplyIds: Set<String> = emptySet(),
    // Phase 9: SponsorBlock, DeArrow & Live Chat
    val sponsorSegments: List<AndroidSponsorSegment> = emptyList(),
    val activeSkipSegment: AndroidSponsorSegment? = null,
    val lastSponsorSkip: LastSponsorSkipInfo? = null,
    val seekStepSecs: Int = 10,
    val hasPreviousVideo: Boolean = false,
    val deArrowBranding: AndroidDeArrowBranding? = null,
    val liveChatOpen: Boolean = false,
    val liveChatMessages: List<AndroidLiveChatMessage> = emptyList(),
    val liveChatNextToken: String? = null,
    val liveChatSendParams: String? = null,
    val liveChatRestrictedMessage: String? = null,
    val liveChatEmotes: List<AndroidLiveChatEmote> = emptyList(),
    val liveChatViewOptions: List<AndroidLiveChatViewOption> = emptyList(),
    val liveChatIsReplay: Boolean = false,
    val liveChatPoll: AndroidLiveChatPoll? = null,
    val liveChatPinnedMessage: AndroidLiveChatMessage? = null,
    val isLoadingLiveChat: Boolean = false,
    val liveChatError: String? = null,
    // Auto-Cut & AI Cut (Storytelling Only / Silence dead-air removal)
    val autoCutEnabled: Boolean = false,
    val aiCutEnabled: Boolean = false,
    val autoCutRunMode: String = "off",
    val autoRunAiCutEnabled: Boolean = true,
    val isAnalyzingAiCut: Boolean = false,
    val aiCutError: String? = null,
    val aiCutModelUsed: String? = null,
    val aiCutFromCache: Boolean = false,
    val silenceCutSegments: List<AndroidCutSegment> = emptyList(),
    val aiCutSegments: List<AndroidCutSegment> = emptyList(),
    val activeCutSegments: List<AndroidCutSegment> = emptyList(),
    val cutStatusBadge: String? = null,
    val cutsSkippedCount: Int = 0,
    val cutsSavedSecs: Double = 0.0,
    // Up Next recommendations & chips
    val upNextChips: List<AndroidUpNextChip> = emptyList(),
    val upNextActiveChipIdx: Int = 0,
    val relatedItems: List<AndroidVideoItem> = emptyList(),
    val relatedContinuation: String? = null,
    val isLoadingRelated: Boolean = false,
    val isLoadingMoreRelated: Boolean = false,
    // Mix / Playlist queue tracking
    val activePlaylistId: String? = null,
    val playlistQueueContinuation: String? = null,
    val activeMixId: String? = null,
    val mixTitle: String? = null,
    val mixContinuation: String? = null,
    val isRefillingQueue: Boolean = false,
)

@OptIn(UnstableApi::class)
class YtPlayerController(
    context: Context,
    private val repository: YtRepository,
) {
    private val appContext = context.applicationContext
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    private val loadControl = DefaultLoadControl.Builder()
        .setBufferDurationsMs(30_000, 90_000, 1_000, 2_000)
        .setBackBuffer(30_000, true)
        .setPrioritizeTimeOverSizeThresholds(true)
        .build()

    val exoPlayer: ExoPlayer = ExoPlayer.Builder(appContext)
        .setLoadControl(loadControl)
        .setSeekParameters(SeekParameters.CLOSEST_SYNC)
        .setAudioAttributes(
            AudioAttributes.Builder()
                .setUsage(C.USAGE_MEDIA)
                .setContentType(C.AUDIO_CONTENT_TYPE_MOVIE)
                .build(),
            true,
        )
        .setHandleAudioBecomingNoisy(true)
        .setWakeMode(C.WAKE_MODE_NETWORK)
        .build()

    private val _state = MutableStateFlow(
        PlayerUiState(
            backgroundPlaybackEnabled = repository.isBackgroundPlaybackEnabled(),
            autoplayEnabled = repository.isAutoplayEnabled(),
            seekStepSecs = repository.getSeekStepSeconds(),
            autoCutRunMode = repository.getAutoCutRunMode(),
            autoRunAiCutEnabled = repository.isAutoRunAiCutEnabled(),
        ),
    )
    val state: StateFlow<PlayerUiState> = _state.asStateFlow()

    private val _progressState = MutableStateFlow(PlaybackProgressState())
    val progressState: StateFlow<PlaybackProgressState> = _progressState.asStateFlow()

    private var watchJob: Job? = null
    private var prepareJob: Job? = null
    private var relatedJob: Job? = null
    private var queueLoadJob: Job? = null
    private var progressJob: Job? = null
    private var relatedBase: List<AndroidVideoItem> = emptyList()
    private var relatedBaseContinuation: String? = null
    private var lastGoodRelatedPool: List<AndroidVideoItem> = emptyList()
    private var preferredUpNextMode: AndroidUpNextFilterMode = repository.getUpNextFilterMode()
    private val autoplayPlayedIds = linkedSetOf<String>()
    private val unplayableVideoIds = linkedSetOf<String>()
    private var autoplayCandidate = false
    private var consecutiveAutoplaySkips: Int = 0
    private var lastVideoTrackDisabled: Boolean? = null
    private var lastCaptionsEnabled: Boolean? = null
    private var lastLiveHeightConstraint: Int = -1
    private var resyncSeekJob: Job? = null
    private var liveChatJob: Job? = null
    private var sponsorJob: Job? = null
    private var silenceCutJob: Job? = null
    private var aiCutJob: Job? = null
    private var mediaControllerFuture: ListenableFuture<MediaController>? = null
    private var sleepTimerDeadlineElapsedMs: Long = 0L
    private var lastAutoSkippedKey: String? = null
    private var lastCutTargetSecs: Double = -1.0
    private var bypassCutRange: Pair<Double, Double>? = null
    private var isBoostedByAutoCut: Boolean = false
    private var cutBadgeClearAtMs: Long = 0L
    private var appInForeground: Boolean = true
    private var backgroundFromPip: Boolean = false
    private var inPipMode: Boolean = false
    private var attachedSubUrl: String? = null
    private var streamFetchStartedMs: Long = 0L
    private var hasStartedPlaybackForVideo: Boolean = false
    private var bufferingStartedElapsedMs: Long = 0L
    private var lastSeekAtElapsedMs: Long = 0L
    private var seekGraceUntilElapsedMs: Long = 0L
    private var pendingSeekTargetMs: Long? = null
    private var seekCommitJob: Job? = null
    private val sponsorUnskipped = mutableListOf<Pair<Double, Double>>()
    private val backHistory = ArrayDeque<AndroidVideoItem>()
    private val recentRebuffersElapsed = ArrayDeque<Long>()
    private var recoveryAttemptedForVideoId: String? = null
    private var autoStepDownCountForVideo: Int = 0
    private var behindLiveWindowRetriesForVideo: Int = 0
    private var playingTrimmedHlsProxy: Boolean = false
    private var playingLiveDvrDash: Boolean = false
    private val liveDvrFallbackIds = mutableSetOf<String>()
    private var retryDirectFor: String? = null
    private var activeProxyUrls: List<String> = emptyList()
    private var dislikesJob: Job? = null
    private var transitionWakeLock: PowerManager.WakeLock? = null
    private var transitionWifiLock: WifiManager.WifiLock? = null
    private var prefetchedNextWatch: Pair<String, AndroidWatchData>? = null
    private var prefetchedNextAtElapsedMs: Long = 0L
    private var prefetchNextJob: Job? = null
    private var prefetchAttemptedForActiveId: String? = null
    private var playingBackgroundAudioOnlySource: Boolean = false
    private var queuedNextEntry: QueuedNextEntry? = null
    private var networkCallbackRegistered: Boolean = false

    private data class BuiltMediaSource(
        val source: MediaSource,
        val proxyUrls: List<String>,
        val usedTrimmedHlsProxy: Boolean,
        val usedLiveDvrDash: Boolean = false,
        val isBackgroundAudioOnly: Boolean,
    )

    private data class QueuedNextEntry(
        val video: AndroidVideoItem,
        val watchData: AndroidWatchData,
        val quality: QualityOption,
        val proxyUrls: List<String>,
        val usedTrimmedHlsProxy: Boolean,
        val isBackgroundAudioOnly: Boolean,
    )

    @Volatile
    private var lastNetworkHandle: Long? = null
    private var networkRecoveryJob: Job? = null

    private val networkCallback = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) {
            val newHandle = network.networkHandle
            val prevHandle = lastNetworkHandle
            lastNetworkHandle = newHandle
            val switched = prevHandle != null && prevHandle != newHandle
            if (switched) {
                AppNetwork.resetConnectionPools()
                recoveryAttemptedForVideoId = null
            }

            networkRecoveryJob?.cancel()
            networkRecoveryJob = scope.launch {
                val st = _state.value
                val activeId = st.activeVideo?.id ?: return@launch
                if (st.watchError != null &&
                    isTransientNetworkError(st.watchError) &&
                    !st.isLoadingWatch
                ) {
                    retryWatch(preservePosition = st.watchData?.isLive != true)
                    return@launch
                }
                if (!switched || st.isLoadingWatch || st.watchData == null) return@launch

                repository.appendAppLog("INFO", "Network", "Default network switched; checking playback for $activeId")
                val beforePosMs = exoPlayer.currentPosition.coerceAtLeast(0L)
                delay(1_500L)
                val latest = _state.value
                if (latest.activeVideo?.id != activeId || latest.isLoadingWatch) return@launch
                val afterPosMs = exoPlayer.currentPosition.coerceAtLeast(0L)
                val isStuckBuffering = exoPlayer.playbackState == Player.STATE_BUFFERING &&
                    (afterPosMs <= beforePosMs + 250L)
                val hasError = latest.watchError != null
                if (isStuckBuffering || hasError) {
                    repository.appendAppLog("WARN", "Network", "Recovering stalled stream for $activeId after network switch")
                    retryWatch(preservePosition = latest.watchData?.isLive != true)
                }
            }
        }
    }

    private var watchtimeHandle: AndroidWatchtimeHandle? = null
    private var watchtimeStartedAtMs: Long = 0L
    private var lastReportedPosSecs: Double = 0.0
    private var lastReportWallMs: Long = 0L

    init {
        runCatching {
            val cm = appContext.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
            cm?.registerDefaultNetworkCallback(networkCallback)
            networkCallbackRegistered = cm != null
        }

        exoPlayer.addListener(object : Player.Listener {
            override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
                if (reason != Player.MEDIA_ITEM_TRANSITION_REASON_AUTO) return
                val transitionId = mediaItem?.mediaId ?: return
                val entry = queuedNextEntry ?: return
                if (entry.video.id != transitionId) return
                queuedNextEntry = null
                if (exoPlayer.currentMediaItemIndex > 0) {
                    exoPlayer.removeMediaItems(0, exoPlayer.currentMediaItemIndex)
                }
                flushWatchtime(isFinal = true)
                promoteGaplessTransition(entry)
            }

            override fun onIsPlayingChanged(isPlaying: Boolean) {
                _state.update { it.copy(isPlaying = isPlaying) }
                syncProgressNow()
                if (!isPlaying) {
                    flushWatchtime(isFinal = true)
                }
            }

            override fun onPositionDiscontinuity(
                oldPosition: Player.PositionInfo,
                newPosition: Player.PositionInfo,
                reason: Int,
            ) {
                syncProgressNow(resetLiveBaseline = reason == Player.DISCONTINUITY_REASON_SEEK)
            }

            override fun onPlaybackStateChanged(playbackState: Int) {
                val isBuf = playbackState == Player.STATE_BUFFERING
                val nowElapsed = SystemClock.elapsedRealtime()
                val inSeekGrace = nowElapsed < seekGraceUntilElapsedMs || pendingSeekTargetMs != null
                if (isBuf) {
                    if (inSeekGrace) {
                        bufferingStartedElapsedMs = 0L
                    } else {
                        if (bufferingStartedElapsedMs == 0L) bufferingStartedElapsedMs = nowElapsed
                        if (hasStartedPlaybackForVideo && _progressState.value.positionMs > 0L) {
                            _state.value.activeVideo?.id?.let { vid ->
                                AndroidDiagnostics.recordRebuffer(repository, vid, "STATE_BUFFERING")
                            }
                            recentRebuffersElapsed.addLast(nowElapsed)
                            while (recentRebuffersElapsed.isNotEmpty() && nowElapsed - recentRebuffersElapsed.first() > 25_000L) {
                                recentRebuffersElapsed.removeFirst()
                            }
                        }
                    }
                } else {
                    bufferingStartedElapsedMs = 0L
                    if (playbackState == Player.STATE_READY || playbackState == Player.STATE_ENDED) {
                        releaseBackgroundTransitionWakeLock()
                    }
                    if (playbackState == Player.STATE_READY) {
                        autoplayCandidate = false
                        if (!hasStartedPlaybackForVideo && retryDirectFor != null && activeProxyUrls.isEmpty() &&
                            _state.value.watchData?.playerClientLabel == "InnerTube (iOS)"
                        ) {
                            repository.appendAppLog("INFO", "Fallback", "Media3 ready for $retryDirectFor")
                        }
                        if (!hasStartedPlaybackForVideo && _state.value.watchData?.playerClientLabel == DIRECT_TV_SOURCE) {
                            repository.appendAppLog("INFO", "Fallback", "TV OAuth direct ready for ${_state.value.activeVideo?.id}")
                        }
                        hasStartedPlaybackForVideo = true
                        consecutiveAutoplaySkips = 0
                        behindLiveWindowRetriesForVideo = 0
                        if (lastSeekAtElapsedMs > 0L && nowElapsed - lastSeekAtElapsedMs < 2_500L) {
                            seekGraceUntilElapsedMs = maxOf(seekGraceUntilElapsedMs, nowElapsed + 800L)
                        }
                        if (streamFetchStartedMs > 0L) {
                            val startupMs = nowElapsed - streamFetchStartedMs
                            streamFetchStartedMs = 0L
                            AndroidDiagnostics.recordStartupLatency(startupMs)
                        }
                    }
                }
                _state.update { it.copy(isBuffering = isBuf) }
                syncProgressNow()
                if (playbackState == Player.STATE_ENDED) {
                    val st = _state.value
                    val video = st.activeVideo ?: return
                    if (st.isLoadingWatch || exoPlayer.currentMediaItem?.mediaId != video.id) return
                    val remainingMs = exoPlayer.duration - exoPlayer.currentPosition
                    if (st.watchData?.isLive == false && exoPlayer.duration > 0L && remainingMs > 5_000L) {
                        AndroidDiagnostics.recordPlaybackError(repository, "Early end vid=${video.id} remainingMs=$remainingMs")
                        if (recoveryAttemptedForVideoId != video.id) {
                            recoverExpiredOrStalledStream(video.id, forceFallback = true)
                        } else {
                            _state.update { it.copy(isBuffering = false, watchError = "Stream ended early. Retry to resume.") }
                        }
                        return
                    }
                    flushWatchtime(isFinal = true)
                    if (_state.value.sleepTimerEndOfVideo) {
                        exoPlayer.volume = 1.0f
                        _state.update { it.copy(sleepTimerEndOfVideo = false) }
                        _progressState.update { it.copy(sleepTimerRemainingMs = null) }
                        Toast.makeText(appContext, "Sleep timer paused at end of video", Toast.LENGTH_SHORT).show()
                    } else {
                        handleVideoEnded()
                    }
                }
            }

            override fun onPlayerError(error: PlaybackException) {
                val vid = _state.value.activeVideo?.id
                val httpError = generateSequence<Throwable>(error) { it.cause }
                    .filterIsInstance<HttpDataSource.InvalidResponseCodeException>().firstOrNull()
                val host = httpError?.dataSpec?.uri?.host
                val local = host == "127.0.0.1" || host == "localhost"
                AndroidDiagnostics.recordPlaybackError(
                    repository,
                    "vid=$vid code=${error.errorCodeName} http=${httpError?.responseCode} local=$local directRetryAttempted=${retryDirectFor != null}",
                )
                val data = _state.value.watchData
                if (vid == null || data == null || data.id != vid || exoPlayer.currentMediaItem?.mediaId != vid) return
                val canRecoverFresh = recoveryAttemptedForVideoId != vid
                val alreadyOnHls = _state.value.selectedQualityId == "auto_hls" ||
                    playingTrimmedHlsProxy ||
                    _state.value.audioOnlyMode ||
                    playingBackgroundAudioOnlySource
                val selectedOption = _state.value.qualities.firstOrNull {
                    it.id == _state.value.selectedQualityId
                }
                val errorMessage = error.localizedMessage ?: error.message ?: error.errorCodeName
                val decision = decidePlayerErrorAction(
                    PlayerErrorContext(
                        errorCode = error.errorCode,
                        errorCodeName = error.errorCodeName,
                        errorMessage = errorMessage,
                        isBehindLiveWindow = error.errorCode == PlaybackException.ERROR_CODE_BEHIND_LIVE_WINDOW,
                        behindLiveWindowRetries = behindLiveWindowRetriesForVideo,
                        canRecoverFresh = canRecoverFresh,
                        httpStatusCode = httpError?.responseCode,
                        isLocalProxy = local,
                        isLive = data.isLive,
                        hasHlsUrl = !data.hlsUrl.isNullOrBlank(),
                        alreadyOnHls = alreadyOnHls,
                        playingLiveDvrDash = playingLiveDvrDash,
                        isIosClient = data.playerClientLabel == "InnerTube (iOS)",
                        isDirectTvSource = data.playerClientLabel == DIRECT_TV_SOURCE,
                        directRetryAttempted = retryDirectFor == vid,
                        hasActiveProxyUrls = activeProxyUrls.isNotEmpty(),
                        hasSelectedQualityOption = selectedOption != null,
                        autoplayCandidate = autoplayCandidate,
                        autoplayEnabled = _state.value.autoplayEnabled,
                        consecutiveAutoplaySkips = consecutiveAutoplaySkips,
                        isUnplayableOrMembers = isUnplayableOrMembersError(error.localizedMessage ?: error.message),
                    ),
                )
                when (decision) {
                    PlayerErrorDecision.RetryBehindLiveWindow -> {
                        behindLiveWindowRetriesForVideo++
                        val nowElapsed = SystemClock.elapsedRealtime()
                        lastSeekAtElapsedMs = nowElapsed
                        seekGraceUntilElapsedMs = nowElapsed + 4_500L
                        bufferingStartedElapsedMs = 0L
                        recentRebuffersElapsed.clear()
                        _state.update { it.copy(isBuffering = true, watchError = null) }
                        _progressState.update { it.copy(isAtLiveEdge = true) }
                        exoPlayer.seekToDefaultPosition()
                        exoPlayer.prepare()
                        exoPlayer.playWhenReady = true
                    }

                    PlayerErrorDecision.FallbackLiveDvrToHls -> {
                        val causeMsg = error.cause?.message ?: error.message.orEmpty()
                        AndroidDiagnostics.recordRebuffer(
                            repository,
                            vid,
                            "LiveDvr DASH->HLS fallback: code=${error.errorCodeName} cause=$causeMsg",
                        )
                        liveDvrFallbackIds.add(vid)
                        playingLiveDvrDash = false
                        selectQuality("auto_hls", isAutoStepDown = true)
                    }

                    PlayerErrorDecision.FallbackToAutoHls -> {
                        selectQuality("auto_hls", isAutoStepDown = true)
                    }

                    PlayerErrorDecision.RetryDirectMedia3 -> {
                        // A short probe may work even when the local block reader fails.
                        // Let Media3 request the original tracks normally once for this item.
                        val option = selectedOption ?: return
                        retryDirectFor = vid
                        hasStartedPlaybackForVideo = false
                        val pos = exoPlayer.currentPosition.takeIf { it > 0L } ?: _progressState.value.positionMs
                        repository.appendAppLog("INFO", "Fallback", "Retrying $vid with Media3 at ${pos}ms")
                        clearQueuedNextMediaItem()
                        _state.update { it.copy(isBuffering = true, watchError = null) }
                        prepareStream(data, option, pos)
                    }

                    is PlayerErrorDecision.RecoverStream -> {
                        recoverExpiredOrStalledStream(
                            vid,
                            forceFallback = decision.forceFallback,
                            directIosDenied = decision.directIosDenied,
                        )
                    }

                    PlayerErrorDecision.AdvanceAutoplay -> {
                        recordUnplayableVideo(vid)
                        advanceAfterAutoplayFailure(vid, showToast = true)
                    }

                    is PlayerErrorDecision.ShowError -> {
                        releaseBackgroundTransitionWakeLock()
                        _state.update {
                            it.copy(
                                isBuffering = false,
                                watchError = decision.message,
                            )
                        }
                    }
                }
            }
        })

        progressJob = scope.launch {
            while (isActive) {
                val active = _state.value.activeVideo
                val playing = exoPlayer.isPlaying
                val playbackState = exoPlayer.playbackState
                if (active != null && playbackState != Player.STATE_IDLE &&
                    exoPlayer.currentMediaItem?.mediaId == active.id
                ) {
                    val isLive = _state.value.watchData?.isLive == true || exoPlayer.isCurrentMediaItemLive
                    val fallbackDurMs = ((_state.value.watchData?.durationSecs ?: 0.0) * 1000.0).toLong().coerceAtLeast(0L)
                    val prevProg = _progressState.value
                    val (stablePosMs, durMs) = stabilizeLiveProgress(
                        isLive = isLive,
                        rawPosMs = exoPlayer.currentPosition.coerceAtLeast(0L),
                        rawExoDurMs = exoPlayer.duration,
                        fallbackDurMs = fallbackDurMs,
                        prevPosMs = prevProg.positionMs,
                        prevDurMs = prevProg.durationMs,
                        isSeeking = pendingSeekTargetMs != null,
                    )
                    val posMs = pendingSeekTargetMs ?: stablePosMs
                    val seekable = exoPlayer.isCurrentMediaItemSeekable && durMs > 0L
                    val atLive = durMs <= 0L || (durMs - posMs) <= 15_000L

                    // Sleep timer countdown & smooth 10-second volume fade-out (monotonic elapsedRealtime)
                    var timerRemaining: Long? = null
                    if (sleepTimerDeadlineElapsedMs > 0L) {
                        val remaining = sleepTimerDeadlineElapsedMs - SystemClock.elapsedRealtime()
                        if (remaining <= 0L) {
                            sleepTimerDeadlineElapsedMs = 0L
                            exoPlayer.pause()
                            exoPlayer.volume = 1.0f
                            _state.update { it.copy(sleepTimerEndOfVideo = false) }
                            Toast.makeText(appContext, "Sleep timer paused playback", Toast.LENGTH_SHORT).show()
                        } else {
                            timerRemaining = remaining
                            if (remaining <= 10_000L) {
                                exoPlayer.volume = (remaining.toFloat() / 10_000f).coerceIn(0.05f, 1.0f)
                            }
                        }
                    } else if (_state.value.sleepTimerEndOfVideo && durMs > 12_000L && playing) {
                        val remainingToEnd = durMs - posMs
                        if (remainingToEnd in 1L..10_000L) {
                            exoPlayer.volume = (remainingToEnd.toFloat() / 10_000f).coerceIn(0.05f, 1.0f)
                        }
                    }

                    _progressState.update {
                        it.copy(
                            positionMs = posMs,
                            durationMs = durMs.coerceAtLeast(0L),
                            bufferedPositionMs = exoPlayer.bufferedPosition.coerceAtLeast(0L),
                            isLiveSeekable = seekable,
                            isAtLiveEdge = atLive,
                            sleepTimerRemainingMs = timerRemaining,
                        )
                    }
                }

                if (active != null && (playing || playbackState == Player.STATE_BUFFERING || sleepTimerDeadlineElapsedMs > 0L)) {
                    val posMs = exoPlayer.currentPosition.coerceAtLeast(0L)
                    val rawExoDur = exoPlayer.duration
                    val durMs = if (rawExoDur > 0L && rawExoDur != C.TIME_UNSET) {
                        rawExoDur
                    } else {
                        ((_state.value.watchData?.durationSecs ?: 0.0) * 1000.0).toLong()
                    }

                    if (playing && watchtimeHandle != null) {
                        val now = System.currentTimeMillis()
                        if (now - lastReportWallMs >= 15_000L) {
                            flushWatchtime(isFinal = false)
                        }
                    }

                    if (playing) {
                        maybePrefetchNextVideo(posMs, durMs)
                    }

                    // Buffering stall watchdog & smart stream recovery (skip during seek grace)
                    val nowElapsed = SystemClock.elapsedRealtime()
                    val inSeekGrace = nowElapsed < seekGraceUntilElapsedMs || pendingSeekTargetMs != null
                    if (inSeekGrace) {
                        bufferingStartedElapsedMs = 0L
                        recentRebuffersElapsed.clear()
                    } else if (exoPlayer.playbackState == Player.STATE_BUFFERING && bufferingStartedElapsedMs > 0L) {
                        val stalledFor = nowElapsed - bufferingStartedElapsedMs
                        val isLiveStream = _state.value.watchData?.isLive == true
                        val bufPos = exoPlayer.bufferedPosition.coerceAtLeast(0L)
                        val plan = decideBufferingStallPlan(
                            isLive = isLiveStream,
                            stalledForMs = stalledFor,
                            positionMs = posMs,
                            bufferedAheadMs = bufPos - posMs,
                            canRecoverFresh = recoveryAttemptedForVideoId != active.id,
                            autoStepDownCount = autoStepDownCountForVideo,
                        )
                        if (plan != BufferingRecoveryPlan.None) {
                            bufferingStartedElapsedMs = nowElapsed
                            AndroidDiagnostics.recordBufferingStall(
                                appContext,
                                repository,
                                active.id,
                                "stalled ${stalledFor}ms at ${posMs}ms (buf=${bufPos}ms)",
                            )
                            applyBufferingRecoveryPlan(active.id, plan)
                        }
                    } else if (recentRebuffersElapsed.size >= REBUFFER_BURST_COUNT && _state.value.watchData?.isLive != true) {
                        val plan = decideRebufferBurstPlan(
                            isLive = false,
                            recentRebufferCount = recentRebuffersElapsed.size,
                            canRecoverFresh = recoveryAttemptedForVideoId != active.id,
                            autoStepDownCount = autoStepDownCountForVideo,
                        )
                        recentRebuffersElapsed.clear()
                        applyBufferingRecoveryPlan(active.id, plan)
                    }

                    // SponsorBlock monitoring & Undo pill expiry
                    val currentLastSkip = _state.value.lastSponsorSkip
                    if (currentLastSkip != null && nowElapsed - currentLastSkip.shownAtElapsedMs >= 6_500L) {
                        _state.update { it.copy(lastSponsorSkip = null) }
                    }
                    val sbEnabled = repository.isSponsorBlockEnabled()
                    if (sbEnabled && playing && _state.value.watchData?.isLive != true) {
                        val posSecs = posMs / 1000.0
                        val durSecs = durMs / 1000.0
                        val activeSeg = _state.value.sponsorSegments.firstOrNull { seg ->
                            !seg.isPoi &&
                                segmentFitsDuration(seg, durSecs) &&
                                posSecs >= seg.start &&
                                posSecs < (seg.end - 0.35) &&
                                !isSegmentUnskipped(seg) &&
                                repository.effectiveSponsorAction(seg.category) in setOf("auto", "manual")
                        }
                        if (activeSeg != null) {
                            val action = repository.effectiveSponsorAction(activeSeg.category)
                            val key = "${active.id}_${activeSeg.start}_${activeSeg.end}"
                            if (action == "auto" && lastAutoSkippedKey != key) {
                                lastAutoSkippedKey = key
                                performSponsorSkip(activeSeg, posMs, durMs)
                            } else if (action == "manual" && _state.value.activeSkipSegment != activeSeg) {
                                _state.update { it.copy(activeSkipSegment = activeSeg) }
                            } else if (action != "manual" && _state.value.activeSkipSegment != null) {
                                _state.update { it.copy(activeSkipSegment = null) }
                            }
                        } else if (_state.value.activeSkipSegment != null) {
                            _state.update { it.copy(activeSkipSegment = null) }
                        }
                    } else if (_state.value.activeSkipSegment != null) {
                        _state.update { it.copy(activeSkipSegment = null) }
                    }

                    // Auto-Cut & AI Cut playback engine (Hybrid SpeedUp + FadeCut)
                    val curState = _state.value
                    val nowWall = System.currentTimeMillis()
                    if (curState.cutStatusBadge != null && nowWall >= cutBadgeClearAtMs) {
                        _state.update { it.copy(cutStatusBadge = null) }
                    }
                    if ((curState.autoCutEnabled || curState.aiCutEnabled) &&
                        curState.activeCutSegments.isNotEmpty() &&
                        playing &&
                        !curState.isHolding2x &&
                        curState.watchData?.isLive != true
                    ) {
                        val posSecs = posMs / 1000.0
                        val bypass = bypassCutRange
                        if (bypass != null) {
                            if (posSecs < bypass.first - 0.5 || posSecs > bypass.second + 0.5) {
                                bypassCutRange = null
                            }
                        }
                        val activeCut = if (bypassCutRange == null) {
                            curState.activeCutSegments.firstOrNull { seg ->
                                seg.enabled &&
                                    posSecs >= seg.startSecs &&
                                    posSecs < seg.endSecs - 0.35 &&
                                    kotlin.math.abs(seg.endSecs - lastCutTargetSecs) > 0.6
                            }
                        } else {
                            null
                        }
                        if (activeCut != null) {
                            if (!activeCut.isFadeCut && activeCut.boostSpeed > 1.05) {
                                if (!isBoostedByAutoCut) {
                                    isBoostedByAutoCut = true
                                    exoPlayer.playbackParameters = PlaybackParameters(activeCut.boostSpeed.toFloat())
                                    val badge = "Auto-Cut · ${String.format("%.2f", activeCut.boostSpeed)}×"
                                    cutBadgeClearAtMs = nowWall + 1500L
                                    _state.update { it.copy(cutStatusBadge = badge) }
                                }
                            } else {
                                restoreAutoCutBoostIfNeeded()
                                lastCutTargetSecs = activeCut.endSecs
                                val skipped = (activeCut.endSecs - posSecs).coerceAtLeast(0.0)
                                val label = if (activeCut.isAi) {
                                    val r = activeCut.reason.takeIf { it.isNotBlank() }?.let { " · $it" }.orEmpty()
                                    "AI Cut$r · -${skipped.roundToInt()}s"
                                } else {
                                    "Auto-Cut · -${skipped.roundToInt()}s"
                                }
                                if (sleepTimerDeadlineElapsedMs == 0L) {
                                    exoPlayer.volume = 0.25f
                                    exoPlayer.seekTo((activeCut.endSecs * 1000.0).toLong())
                                    exoPlayer.volume = 1.0f
                                } else {
                                    exoPlayer.seekTo((activeCut.endSecs * 1000.0).toLong())
                                }
                                cutBadgeClearAtMs = nowWall + 2200L
                                _progressState.update {
                                    it.copy(positionMs = (activeCut.endSecs * 1000.0).toLong())
                                }
                                _state.update {
                                    it.copy(
                                        cutStatusBadge = label,
                                        cutsSkippedCount = it.cutsSkippedCount + 1,
                                        cutsSavedSecs = it.cutsSavedSecs + skipped,
                                    )
                                }
                            }
                        } else {
                            restoreAutoCutBoostIfNeeded()
                        }
                    } else {
                        restoreAutoCutBoostIfNeeded()
                    }
                }
                val intervalMs = when {
                    active == null -> 500L
                    !exoPlayer.isPlaying && sleepTimerDeadlineElapsedMs == 0L -> 500L
                    !appInForeground && !inPipMode -> 500L
                    else -> 250L
                }
                delay(intervalMs)
            }
        }
    }

    private fun isPlayableItem(item: AndroidVideoItem): Boolean =
        item.id.isNotEmpty() && item.playlistBrowseId == null && item.mixPlaylistId == null

    private fun isAutoplayEligible(item: AndroidVideoItem): Boolean =
        item.id.isNotBlank() &&
            !item.isShort &&
            !item.isMembersOnly &&
            !item.isUpcoming &&
            item.playlistBrowseId == null &&
            item.mixPlaylistId == null &&
            !unplayableVideoIds.contains(item.id)

    private fun recordUnplayableVideo(videoId: String) {
        if (videoId.isBlank()) return
        unplayableVideoIds.add(videoId)
        while (unplayableVideoIds.size > 200) {
            val iter = unplayableVideoIds.iterator()
            if (iter.hasNext()) {
                iter.next()
                iter.remove()
            } else {
                break
            }
        }
    }

    private fun applyBufferingRecoveryPlan(videoId: String, plan: BufferingRecoveryPlan) {
        when (plan) {
            BufferingRecoveryPlan.None -> Unit
            BufferingRecoveryPlan.RecoverStream -> {
                recoverExpiredOrStalledStream(videoId, forceFallback = true)
            }

            is BufferingRecoveryPlan.StepDownThenRecover -> {
                if (tryStepDownQuality(minQualityClass = plan.minQualityClass)) {
                    autoStepDownCountForVideo++
                } else if (plan.canRecoverFresh) {
                    recoverExpiredOrStalledStream(videoId, forceFallback = true)
                } else {
                    tryStepDownQuality(minQualityClass = plan.fallbackMinQualityClass)
                }
            }

            is BufferingRecoveryPlan.StepDownOnly -> {
                tryStepDownQuality(minQualityClass = plan.minQualityClass)
            }
        }
    }

    private fun isUnplayableOrMembersError(msg: String?): Boolean {
        val low = msg?.lowercase().orEmpty()
        if (low.isEmpty()) return false
        return low.contains("unplayable") ||
            low.contains("members-only") ||
            low.contains("members only") ||
            low.contains("member-only") ||
            low.contains("join this channel") ||
            low.contains("khusus pelanggan") ||
            low.contains("khusus member") ||
            low.contains("khusus anggota") ||
            low.contains("private video") ||
            low.contains("video unavailable") ||
            low.contains("premiere") ||
            low.contains("no playable stream") ||
            low.contains("age-restricted") ||
            low.contains("sign in to confirm")
    }

    private fun isTransientNetworkError(msg: String?): Boolean {
        val low = msg?.lowercase().orEmpty()
        if (low.isEmpty()) return false
        return low.contains("dns error") ||
            low.contains("client error (connect)") ||
            low.contains("error sending request") ||
            low.contains("timed out") ||
            low.contains("timeout") ||
            low.contains("connection reset") ||
            low.contains("connection refused") ||
            low.contains("network is unreachable") ||
            low.contains("failed to lookup") ||
            low.contains("broken pipe") ||
            low.contains("unexpected eof") ||
            low.contains("no address associated") ||
            low.contains("err_name_not_resolved") ||
            low.contains("failed to resolve stream")
    }

    private fun hasValidatedNetwork(): Boolean {
        return runCatching {
            val cm = appContext.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
                ?: return true
            val net = cm.activeNetwork ?: return false
            val caps = cm.getNetworkCapabilities(net) ?: return false
            caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
        }.getOrDefault(true)
    }

    private fun peekNextVideoForPrefetch(current: PlayerUiState): AndroidVideoItem? {
        val activeId = current.activeVideo?.id.orEmpty()
        val nextQueueIdx = ((current.queueIndex + 1)..current.queue.lastIndex).firstOrNull { idx ->
            val item = current.queue[idx]
            item.id != activeId && isAutoplayEligible(item)
        }
        if (nextQueueIdx != null) {
            return current.queue[nextQueueIdx]
        }
        if (!current.autoplayEnabled) return null
        val pools = listOf(
            current.relatedItems,
            relatedBase,
            lastGoodRelatedPool,
            current.watchData?.related.orEmpty(),
        )
        for (pool in pools) {
            val candidate = pool.firstOrNull {
                isAutoplayEligible(it) &&
                    it.id != activeId &&
                    !autoplayPlayedIds.contains(it.id) &&
                    (it.watchedPercent ?: 0f) < 0.85f
            } ?: pool.firstOrNull {
                isAutoplayEligible(it) &&
                    it.id != activeId &&
                    !autoplayPlayedIds.contains(it.id)
            }
            if (candidate != null) return candidate
        }
        return null
    }

    private fun clearQueuedNextMediaItem() {
        prefetchNextJob?.cancel()
        prefetchNextJob = null
        prefetchAttemptedForActiveId = null
        queuedNextEntry = null
        val curIdx = exoPlayer.currentMediaItemIndex
        if (curIdx >= 0 && exoPlayer.mediaItemCount > curIdx + 1) {
            exoPlayer.removeMediaItems(curIdx + 1, exoPlayer.mediaItemCount)
        }
    }

    private fun promoteGaplessTransition(entry: QueuedNextEntry) {
        val current = _state.value
        val video = entry.video
        val data = entry.watchData
        val defaultQuality = entry.quality
        val qualities = buildQualityOptions(data)
        val defaultAudioIdx = data.audioTracks.indexOfFirst { it.isDefault }.coerceAtLeast(0)
        val baseRel = rankUpNextItems(data.related, data.id)
        val eligibleBaseRel = baseRel.filter(::isAutoplayEligible)
        if (eligibleBaseRel.isNotEmpty()) {
            lastGoodRelatedPool = eligibleBaseRel
        }
        relatedBase = baseRel
        relatedBaseContinuation = data.relatedContinuation

        val nextQueueIdx = ((current.queueIndex + 1)..current.queue.lastIndex).firstOrNull {
            current.queue[it].id == video.id
        }
        val (updatedQueue, updatedQueueIdx) = if (nextQueueIdx != null) {
            current.queue to nextQueueIdx
        } else {
            pushBackHistory(current.activeVideo)
            val baseQueue = current.queue.ifEmpty { listOfNotNull(current.activeVideo) }
            val upToCurrent = if (current.queueIndex in baseQueue.indices) {
                baseQueue.subList(0, current.queueIndex + 1)
            } else {
                baseQueue
            }
            val merged = (upToCurrent.filter { it.id != video.id } + video).takeLast(200)
            merged to merged.lastIndex
        }

        retryDirectFor = null
        autoplayCandidate = false
        consecutiveAutoplaySkips = 0
        hasStartedPlaybackForVideo = true
        autoStepDownCountForVideo = 0
        behindLiveWindowRetriesForVideo = 0
        bufferingStartedElapsedMs = 0L
        recentRebuffersElapsed.clear()
        sponsorUnskipped.clear()
        lastAutoSkippedKey = null
        lastCutTargetSecs = -1.0
        bypassCutRange = null
        isBoostedByAutoCut = false
        attachedSubUrl = null
        recoveryAttemptedForVideoId = null
        autoplayPlayedIds.add(video.id)
        if (autoplayPlayedIds.size > 120) {
            val iter = autoplayPlayedIds.iterator()
            repeat(40) { if (iter.hasNext()) { iter.next(); iter.remove() } }
        }
        playingTrimmedHlsProxy = entry.usedTrimmedHlsProxy
        playingLiveDvrDash = false
        playingBackgroundAudioOnlySource = entry.isBackgroundAudioOnly && !current.audioOnlyMode
        activeProxyUrls = entry.proxyUrls
        scope.launch { repository.cancelIdleProxySessions(activeProxyUrls) }
        prefetchAttemptedForActiveId = null
        prefetchedNextWatch = null
        watchtimeHandle = null
        watchJob?.cancel()
        prepareJob?.cancel()
        dislikesJob?.cancel()
        relatedJob?.cancel()
        liveChatJob?.cancel()
        sponsorJob?.cancel()
        silenceCutJob?.cancel()
        aiCutJob?.cancel()

        _progressState.value = PlaybackProgressState(
            positionMs = exoPlayer.currentPosition.coerceAtLeast(0L),
            durationMs = exoPlayer.duration.takeIf { it > 0L && it != C.TIME_UNSET }
                ?: (data.durationSecs * 1000.0).toLong().coerceAtLeast(0L),
            sleepTimerRemainingMs = _progressState.value.sleepTimerRemainingMs,
        )
        _state.update {
            it.copy(
                activeVideo = video,
                watchData = data,
                isLoadingWatch = false,
                watchError = null,
                isBuffering = false,
                isHolding2x = false,
                qualities = qualities,
                selectedQualityId = defaultQuality.id,
                selectedAudioTrackIndex = defaultAudioIdx,
                captionsEnabled = false,
                selectedCaptionIndex = 0,
                selectedCaptionTlang = null,
                transcriptCues = emptyList(),
                isLoadingTranscript = false,
                transcriptError = null,
                queue = updatedQueue,
                queueIndex = updatedQueueIdx,
                isLikedLocal = data.isLiked,
                isDislikedLocal = data.isDisliked,
                isSubscribedLocal = data.isSubscribed,
                notificationLevel = data.notifications.level,
                comments = emptyList(),
                commentEmotes = emptyList(),
                commentsNextToken = data.commentsToken,
                commentsCreateParams = null,
                commentSortOptions = emptyList(),
                selectedCommentSortIdx = 0,
                isLoadingComments = false,
                expandedReplies = emptyMap(),
                loadingReplyIds = emptySet(),
                sponsorSegments = emptyList(),
                activeSkipSegment = null,
                lastSponsorSkip = null,
                hasPreviousVideo = (updatedQueueIdx - 1 in updatedQueue.indices) || backHistory.isNotEmpty(),
                deArrowBranding = null,
                liveChatOpen = false,
                liveChatMessages = emptyList(),
                liveChatNextToken = null,
                liveChatSendParams = null,
                liveChatRestrictedMessage = null,
                liveChatEmotes = emptyList(),
                liveChatViewOptions = emptyList(),
                liveChatIsReplay = false,
                liveChatPoll = null,
                liveChatPinnedMessage = null,
                isLoadingLiveChat = false,
                liveChatError = null,
                autoCutEnabled = false,
                aiCutEnabled = false,
                isAnalyzingAiCut = false,
                aiCutError = null,
                aiCutModelUsed = null,
                aiCutFromCache = false,
                silenceCutSegments = emptyList(),
                aiCutSegments = emptyList(),
                activeCutSegments = emptyList(),
                cutStatusBadge = null,
                cutsSkippedCount = 0,
                cutsSavedSecs = 0.0,
                upNextChips = data.upNextChips,
                upNextActiveChipIdx = 0,
                relatedItems = baseRel.ifEmpty { lastGoodRelatedPool },
                relatedContinuation = data.relatedContinuation,
                isLoadingRelated = false,
                isLoadingMoreRelated = false,
            )
        }

        val enrichedItem = video.copy(
            title = data.title.ifBlank { video.title },
            channel = data.channel.ifBlank { video.channel },
            channelId = data.channelId ?: video.channelId,
            channelAvatarUrl = data.channelAvatarUrl ?: video.channelAvatarUrl,
            thumbnailUrl = video.thumbnailUrl.ifBlank { "https://i.ytimg.com/vi/${data.id}/hqdefault.jpg" },
            isLive = data.isLive,
            isShort = false,
        )
        repository.recordLocalWatchHistory(enrichedItem)
        startWatchtimeTracking(video.id)
        data.commentsToken?.let { loadComments(it, reset = true) }
        launchSponsorAndDeArrow(video.id)
        maybeAutoRunCuts(data)
        restoreUpNextChip(data.isLive, data.upNextChips)
        maybeRefillQueue(_state.value)
        releaseBackgroundTransitionWakeLock()
    }

    private fun maybePrefetchNextVideo(posMs: Long, durMs: Long) {
        val st = _state.value
        val activeId = st.activeVideo?.id ?: return
        if (st.watchData?.isLive == true || st.sleepTimerEndOfVideo) return
        if (durMs <= 8_000L) return
        val remainingMs = durMs - posMs
        val windowMs = minOf(35_000L, durMs / 2)
        if (remainingMs !in 1_000L..windowMs) return
        if (queuedNextEntry != null || prefetchAttemptedForActiveId == activeId || prefetchNextJob?.isActive == true) return

        val candidate = peekNextVideoForPrefetch(st) ?: return
        prefetchAttemptedForActiveId = activeId
        prefetchNextJob = scope.launch {
            try {
                val existing = prefetchedNextWatch
                val data = if (existing != null &&
                    existing.first == candidate.id &&
                    (SystemClock.elapsedRealtime() - prefetchedNextAtElapsedMs) < 10 * 60_000L
                ) {
                    existing.second
                } else {
                    val fetched = repository.fetchWatch(
                        candidate.id,
                        allowWebViewPoToken = appInForeground || inPipMode,
                    )
                    prefetchedNextWatch = candidate.id to fetched
                    prefetchedNextAtElapsedMs = SystemClock.elapsedRealtime()
                    fetched
                }

                if (_state.value.activeVideo?.id != activeId) return@launch
                val defaultQuality = defaultWatchQuality(buildQualityOptions(data), repository.getPreferredMaxQuality(), data.isLive) ?: return@launch
                val bgAudioOnly = !appInForeground &&
                    !inPipMode &&
                    _state.value.backgroundPlaybackEnabled &&
                    !data.isLive &&
                    (!data.audioUrl.isNullOrBlank() || data.audioTracks.isNotEmpty())
                val wantAudioOnly = _state.value.audioOnlyMode || bgAudioOnly
                val defaultAudioIdx = data.audioTracks.indexOfFirst { it.isDefault }.coerceAtLeast(0)
                val built = buildMediaSourceForWatch(
                    data = data,
                    option = defaultQuality,
                    thumbnailUrl = candidate.thumbnailUrl,
                    audioTrackIdx = defaultAudioIdx,
                    audioOnly = wantAudioOnly,
                    subUrl = null,
                ) ?: return@launch

                if (_state.value.activeVideo?.id != activeId) return@launch
                if (queuedNextEntry == null &&
                    exoPlayer.playbackState == Player.STATE_READY &&
                    exoPlayer.mediaItemCount == exoPlayer.currentMediaItemIndex + 1
                ) {
                    exoPlayer.addMediaSource(built.source)
                    queuedNextEntry = QueuedNextEntry(
                        video = candidate,
                        watchData = data,
                        quality = defaultQuality,
                        proxyUrls = built.proxyUrls,
                        usedTrimmedHlsProxy = built.usedTrimmedHlsProxy,
                        isBackgroundAudioOnly = bgAudioOnly,
                    )
                }
            } catch (e: Exception) {
                if (isUnplayableOrMembersError(e.message)) {
                    recordUnplayableVideo(candidate.id)
                    if (prefetchAttemptedForActiveId == activeId) {
                        prefetchAttemptedForActiveId = null
                    }
                }
            }
        }
    }

    private fun rankUpNextItems(
        items: List<AndroidVideoItem>,
        activeId: String,
        mode: AndroidUpNextFilterMode = AndroidUpNextFilterMode.ALL,
    ): List<AndroidVideoItem> {
        val filtered = items
            .filter {
                !it.isShort &&
                    !it.isUpcoming &&
                    it.id.isNotBlank() &&
                    it.id != activeId &&
                    it.playlistBrowseId == null &&
                    it.mixPlaylistId == null
            }
            .distinctBy { it.id }
        // Rust ranks the first Related page. Preserve it when appending later
        // pages. Autoplay eligibility is checked separately from display order.
        if (mode == AndroidUpNextFilterMode.RELATED) return filtered
        return filtered.sortedBy { item ->
            when {
                item.isMembersOnly || unplayableVideoIds.contains(item.id) -> 3
                autoplayPlayedIds.contains(item.id) -> 2
                (item.watchedPercent ?: 0f) >= 0.85f -> 1
                else -> 0
            }
        }
    }

    private fun stabilizeLiveProgress(
        isLive: Boolean,
        rawPosMs: Long,
        rawExoDurMs: Long,
        fallbackDurMs: Long,
        prevPosMs: Long,
        prevDurMs: Long,
        isSeeking: Boolean,
    ): Pair<Long, Long> {
        val validRawDur = if (rawExoDurMs > 0L && rawExoDurMs != C.TIME_UNSET) rawExoDurMs else 0L
        if (!isLive || isSeeking) {
            val dur = if (validRawDur > 0L) validRawDur else fallbackDurMs
            val pos = if (dur > 0L) rawPosMs.coerceIn(0L, dur) else rawPosMs.coerceAtLeast(0L)
            return pos to dur
        }
        val dur = when {
            validRawDur > 0L && prevDurMs > validRawDur && (prevDurMs - validRawDur) <= 15_000L -> prevDurMs
            validRawDur > 0L -> validRawDur
            prevDurMs > 0L -> prevDurMs
            else -> fallbackDurMs
        }
        val posBase = if (rawPosMs < prevPosMs && (prevPosMs - rawPosMs) <= 5_000L) prevPosMs else rawPosMs.coerceAtLeast(0L)
        val pos = if (dur > 0L) posBase.coerceIn(0L, dur) else posBase
        return pos to dur
    }

    private fun syncProgressNow(resetLiveBaseline: Boolean = false) {
        val active = _state.value.activeVideo ?: return
        if (exoPlayer.playbackState == Player.STATE_IDLE) return
        if (exoPlayer.currentMediaItem?.mediaId != active.id) return
        val isLive = _state.value.watchData?.isLive == true || exoPlayer.isCurrentMediaItemLive
        val fallbackDurMs = ((_state.value.watchData?.durationSecs ?: 0.0) * 1000.0).toLong().coerceAtLeast(0L)
        val prevProg = _progressState.value
        val (stablePosMs, durMs) = stabilizeLiveProgress(
            isLive = isLive,
            rawPosMs = exoPlayer.currentPosition.coerceAtLeast(0L),
            rawExoDurMs = exoPlayer.duration,
            fallbackDurMs = fallbackDurMs,
            prevPosMs = prevProg.positionMs,
            prevDurMs = prevProg.durationMs,
            isSeeking = pendingSeekTargetMs != null || resetLiveBaseline,
        )
        val posMs = pendingSeekTargetMs ?: stablePosMs
        val seekable = exoPlayer.isCurrentMediaItemSeekable && durMs > 0L
        val atLive = durMs <= 0L || (durMs - posMs) <= 15_000L
        val bufMs = exoPlayer.bufferedPosition.coerceAtLeast(0L)
        _progressState.update {
            if (it.positionMs == posMs &&
                it.durationMs == durMs &&
                it.bufferedPositionMs == bufMs &&
                it.isLiveSeekable == seekable &&
                it.isAtLiveEdge == atLive
            ) {
                it
            } else {
                it.copy(
                    positionMs = posMs,
                    durationMs = durMs,
                    bufferedPositionMs = bufMs,
                    isLiveSeekable = seekable,
                    isAtLiveEdge = atLive,
                )
            }
        }
    }

    private fun sanitizePlayableList(videos: List<AndroidVideoItem>): List<AndroidVideoItem> =
        videos.filter(::isPlayableItem).distinctBy { it.id }.take(200)

    private fun pushBackHistory(video: AndroidVideoItem?) {
        if (video == null || video.id.isBlank() || video.isShort) return
        if (backHistory.lastOrNull()?.id == video.id) return
        backHistory.addLast(video)
        while (backHistory.size > 50) {
            backHistory.removeFirst()
        }
    }

    fun playVideo(video: AndroidVideoItem, expand: Boolean = true, startMs: Long = 0L) {
        if (!isPlayableItem(video)) return
        consecutiveAutoplaySkips = 0
        clearQueuedNextMediaItem()
        queueLoadJob?.cancel()
        val current = _state.value
        val curActive = current.activeVideo
        if (curActive != null && curActive.id != video.id) {
            pushBackHistory(curActive)
        }
        val existingIdx = current.queue.indexOfFirst { it.id == video.id }
        if (existingIdx >= 0) {
            val existing = current.queue[existingIdx]
            val merged = if (video.watchedPercent != null && video.watchedPercent != existing.watchedPercent) {
                existing.copy(watchedPercent = video.watchedPercent)
            } else {
                existing
            }
            val updatedQueue = if (merged !== existing) {
                current.queue.toMutableList().apply { set(existingIdx, merged) }
            } else {
                current.queue
            }
            openVideoInternal(merged, updatedQueue, existingIdx, expand, startMs)
        } else {
            _state.update {
                it.copy(
                    activePlaylistId = null,
                    playlistQueueContinuation = null,
                    activeMixId = null,
                    mixTitle = null,
                    mixContinuation = null,
                )
            }
            openVideoInternal(video, listOf(video), 0, expand, startMs)
        }
    }

    fun playList(
        videos: List<AndroidVideoItem>,
        startIndex: Int = 0,
        expand: Boolean = true,
        playlistId: String? = null,
        continuation: String? = null,
    ) {
        val clean = sanitizePlayableList(videos)
        if (clean.isEmpty()) return
        consecutiveAutoplaySkips = 0
        clearQueuedNextMediaItem()
        queueLoadJob?.cancel()
        val targetId = videos.getOrNull(startIndex)?.id
        val idx = clean.indexOfFirst { it.id == targetId }.takeIf { it >= 0 }
            ?: startIndex.coerceIn(0, clean.lastIndex)
        _state.update {
            it.copy(
                activePlaylistId = playlistId,
                playlistQueueContinuation = continuation,
                activeMixId = null,
                mixTitle = null,
                mixContinuation = null,
            )
        }
        openVideoInternal(clean[idx], clean, idx, expand)
        if (!playlistId.isNullOrBlank() && !continuation.isNullOrBlank()) {
            enqueueRemainingPlaylistPages(playlistId, continuation)
        }
    }

    fun addPlayNext(video: AndroidVideoItem) {
        clearQueuedNextMediaItem()
        enqueueVideos(listOf(video), playNext = true)
    }

    fun addToQueue(video: AndroidVideoItem) {
        enqueueVideos(listOf(video), playNext = false)
    }

    fun enqueueVideos(videos: List<AndroidVideoItem>, playNext: Boolean) {
        val clean = sanitizePlayableList(videos)
        if (clean.isEmpty()) return
        val wasEmpty = _state.value.activeVideo == null && _state.value.queue.isEmpty()
        if (wasEmpty) {
            playList(clean, startIndex = 0, expand = true)
            return
        }
        _state.update { current ->
            val currentId = current.activeVideo?.id
            val incomingIds = clean.mapTo(HashSet()) { it.id }
            val filteredExisting = current.queue.filterIndexed { idx, item ->
                idx == current.queueIndex || !incomingIds.contains(item.id)
            }.toMutableList()
            val newActiveIdx = currentId?.let { cid ->
                filteredExisting.indexOfFirst { it.id == cid }
            }?.takeIf { it >= 0 } ?: current.queueIndex.coerceAtMost((filteredExisting.size - 1).coerceAtLeast(-1))

            val toInsert = clean.filter { it.id != currentId }
            val insertAt = if (playNext) {
                (newActiveIdx + 1).coerceIn(0, filteredExisting.size)
            } else {
                filteredExisting.size
            }
            filteredExisting.addAll(insertAt, toInsert)
            current.copy(
                queue = filteredExisting.take(200),
                queueIndex = newActiveIdx,
            )
        }
    }

    fun playPlaylistById(browseId: String, shuffle: Boolean = false) {
        queueLoadJob?.cancel()
        queueLoadJob = scope.launch {
            try {
                val page = repository.fetchPlaylist(browseId)
                val clean = sanitizePlayableList(page.items)
                if (clean.isEmpty()) {
                    Toast.makeText(appContext, "Playlist has no playable videos", Toast.LENGTH_SHORT).show()
                    return@launch
                }
                val startItems = if (shuffle) clean.shuffled() else clean
                playList(
                    videos = startItems,
                    startIndex = 0,
                    expand = true,
                    playlistId = browseId,
                    continuation = page.continuation,
                )
            } catch (e: Exception) {
                Toast.makeText(appContext, e.message ?: "Failed to load playlist", Toast.LENGTH_SHORT).show()
            }
        }
    }

    fun queuePlaylistById(
        browseId: String,
        playNext: Boolean = false,
        initialItems: List<AndroidVideoItem> = emptyList(),
        initialContinuation: String? = null,
    ) {
        queueLoadJob?.cancel()
        queueLoadJob = scope.launch {
            try {
                var items = sanitizePlayableList(initialItems)
                var cont = initialContinuation
                if (items.isEmpty()) {
                    val first = repository.fetchPlaylist(browseId)
                    items = sanitizePlayableList(first.items)
                    cont = first.continuation
                }
                if (items.isEmpty()) {
                    Toast.makeText(appContext, "Playlist is empty", Toast.LENGTH_SHORT).show()
                    return@launch
                }
                enqueueVideos(items, playNext = playNext)
                Toast.makeText(
                    appContext,
                    if (playNext) "Playing playlist next (${items.size}+ videos)" else "Added playlist to queue (${items.size}+ videos)",
                    Toast.LENGTH_SHORT,
                ).show()
                var pageCount = 0
                while (!cont.isNullOrBlank() && pageCount < 8 && _state.value.queue.size < 200) {
                    pageCount++
                    val more = repository.fetchPlaylist(browseId, continuation = cont)
                    val moreClean = sanitizePlayableList(more.items)
                    if (moreClean.isNotEmpty()) {
                        enqueueVideos(moreClean, playNext = false)
                    }
                    cont = more.continuation
                }
            } catch (e: Exception) {
                Toast.makeText(appContext, e.message ?: "Failed to queue playlist", Toast.LENGTH_SHORT).show()
            }
        }
    }

    private fun enqueueRemainingPlaylistPages(browseId: String, startContinuation: String) {
        queueLoadJob?.cancel()
        queueLoadJob = scope.launch {
            var cont: String? = startContinuation
            var pages = 0
            while (!cont.isNullOrBlank() && pages < 8 && _state.value.queue.size < 200) {
                if (_state.value.activePlaylistId != browseId) break
                pages++
                val nextPage = runCatching {
                    repository.fetchPlaylist(browseId, continuation = cont)
                }.getOrNull() ?: break
                val moreClean = sanitizePlayableList(nextPage.items)
                if (moreClean.isNotEmpty()) {
                    enqueueVideos(moreClean, playNext = false)
                }
                cont = nextPage.continuation
                _state.update {
                    if (it.activePlaylistId == browseId) it.copy(playlistQueueContinuation = cont) else it
                }
            }
        }
    }

    fun startMix(mixPlaylistId: String, seedVideo: AndroidVideoItem? = null) {
        consecutiveAutoplaySkips = 0
        clearQueuedNextMediaItem()
        queueLoadJob?.cancel()
        val seedVid = seedVideo?.id?.takeIf { it.length == 11 }
        _state.update {
            it.copy(
                activePlaylistId = null,
                playlistQueueContinuation = null,
                activeMixId = mixPlaylistId,
                mixTitle = seedVideo?.title,
                mixContinuation = null,
                isRefillingQueue = true,
            )
        }
        queueLoadJob = scope.launch {
            try {
                val page = repository.fetchMixQueue(mixPlaylistId, videoId = seedVid)
                val merged = buildList {
                    if (seedVideo != null && seedVideo.id.length == 11) {
                        add(seedVideo.copy(playlistBrowseId = null, mixPlaylistId = null))
                    }
                    addAll(sanitizePlayableList(page.items))
                }.distinctBy { it.id }.take(200)
                if (merged.isEmpty()) {
                    _state.update { it.copy(isRefillingQueue = false) }
                    Toast.makeText(appContext, "Mix has no playable tracks", Toast.LENGTH_SHORT).show()
                    return@launch
                }
                _state.update {
                    it.copy(
                        activeMixId = mixPlaylistId,
                        mixTitle = page.title,
                        mixContinuation = page.continuation,
                        isRefillingQueue = false,
                    )
                }
                openVideoInternal(merged[0], merged, 0, true)
            } catch (e: Exception) {
                releaseBackgroundTransitionWakeLock()
                _state.update { it.copy(isRefillingQueue = false) }
                Toast.makeText(appContext, e.message ?: "Failed to load Mix", Toast.LENGTH_SHORT).show()
            }
        }
    }

    private fun maybeRefillQueue(current: PlayerUiState) {
        val remaining = current.queue.size - 1 - current.queueIndex
        if (remaining > 4 || current.isRefillingQueue) return
        val mixId = current.activeMixId
        val mixCont = current.mixContinuation
        if (!mixId.isNullOrBlank() && !mixCont.isNullOrBlank()) {
            _state.update { it.copy(isRefillingQueue = true) }
            scope.launch {
                try {
                    val lastVid = current.queue.lastOrNull()?.id?.takeIf { it.length == 11 }
                    val more = repository.fetchMixQueue(mixId, videoId = lastVid, continuation = mixCont)
                    val moreClean = sanitizePlayableList(more.items)
                    if (moreClean.isNotEmpty()) {
                        enqueueVideos(moreClean, playNext = false)
                    }
                    _state.update {
                        it.copy(mixContinuation = more.continuation, isRefillingQueue = false)
                    }
                } catch (_: Exception) {
                    _state.update { it.copy(isRefillingQueue = false) }
                }
            }
        }
    }

    fun playQueueIndex(index: Int) {
        val current = _state.value
        val item = current.queue.getOrNull(index) ?: return
        consecutiveAutoplaySkips = 0
        openVideoInternal(item, current.queue, index, current.isExpanded)
    }

    fun removeFromQueue(index: Int) {
        val current = _state.value
        if (index !in current.queue.indices) return
        clearQueuedNextMediaItem()
        val updated = current.queue.toMutableList()
        updated.removeAt(index)
        if (updated.isEmpty()) {
            closePlayer()
            return
        }
        if (index == current.queueIndex) {
            val nextIdx = index.coerceAtMost(updated.lastIndex)
            openVideoInternal(updated[nextIdx], updated, nextIdx, current.isExpanded)
        } else {
            val newIdx = if (index < current.queueIndex) current.queueIndex - 1 else current.queueIndex
            _state.update { it.copy(queue = updated, queueIndex = newIdx) }
        }
    }

    fun moveQueueItem(fromIndex: Int, toIndex: Int) {
        clearQueuedNextMediaItem()
        _state.update { current ->
            if (fromIndex !in current.queue.indices || toIndex !in current.queue.indices || fromIndex == toIndex) {
                return@update current
            }
            val list = current.queue.toMutableList()
            val moved = list.removeAt(fromIndex)
            list.add(toIndex, moved)
            val newIdx = when (current.queueIndex) {
                fromIndex -> toIndex
                in (toIndex until fromIndex) -> current.queueIndex + 1
                in (fromIndex + 1..toIndex) -> current.queueIndex - 1
                else -> current.queueIndex
            }
            current.copy(queue = list, queueIndex = newIdx)
        }
    }

    fun clearQueueKeepCurrent() {
        clearQueuedNextMediaItem()
        queueLoadJob?.cancel()
        _state.update { current ->
            val active = current.activeVideo
            current.copy(
                queue = if (active != null) listOf(active) else emptyList(),
                queueIndex = if (active != null) 0 else -1,
                activePlaylistId = null,
                playlistQueueContinuation = null,
                activeMixId = null,
                mixTitle = null,
                mixContinuation = null,
            )
        }
    }

    private fun pickNextAutoplayCandidate(current: PlayerUiState): AndroidVideoItem? {
        val activeId = current.activeVideo?.id.orEmpty()
        val pools = listOf(
            current.relatedItems,
            relatedBase,
            lastGoodRelatedPool,
            current.watchData?.related.orEmpty(),
        )
        var picked: AndroidVideoItem? = null
        for (pool in pools) {
            if (pool.isEmpty()) continue
            picked = pool.firstOrNull {
                isAutoplayEligible(it) &&
                    it.id != activeId &&
                    !autoplayPlayedIds.contains(it.id) &&
                    (it.watchedPercent ?: 0f) < 0.85f
            } ?: pool.firstOrNull {
                isAutoplayEligible(it) &&
                    it.id != activeId &&
                    !autoplayPlayedIds.contains(it.id)
            }
            if (picked != null) break
        }
        if (picked == null) {
            for (pool in pools) {
                val fallback = pool.firstOrNull { isAutoplayEligible(it) && it.id != activeId }
                if (fallback != null) {
                    autoplayPlayedIds.clear()
                    picked = fallback
                    break
                }
            }
        }
        if (picked != null) {
            if (activeId.isNotEmpty()) autoplayPlayedIds.add(activeId)
            autoplayPlayedIds.add(picked.id)
        }
        return picked
    }

    private fun advanceAfterAutoplayFailure(failedVideoId: String, showToast: Boolean) {
        if (consecutiveAutoplaySkips >= 5) {
            releaseBackgroundTransitionWakeLock()
            return
        }
        consecutiveAutoplaySkips++
        if (showToast && appInForeground) {
            Toast.makeText(appContext, "Skipped unplayable / members-only video", Toast.LENGTH_SHORT).show()
        }
        val current = _state.value
        val nextQueueIdx = ((current.queueIndex + 1)..current.queue.lastIndex).firstOrNull { idx ->
            val qItem = current.queue[idx]
            qItem.id != failedVideoId && isAutoplayEligible(qItem)
        }
        if (nextQueueIdx != null) {
            openVideoInternal(
                current.queue[nextQueueIdx],
                current.queue,
                nextQueueIdx,
                current.isExpanded,
                fromAutoplay = true,
            )
            maybeRefillQueue(_state.value)
            return
        }
        val picked = pickNextAutoplayCandidate(current)
        if (picked != null && picked.id != failedVideoId) {
            appendAndOpenNext(current, picked, fromAutoplay = true)
            return
        }
        scope.launch {
            val cachedHome = runCatching { repository.loadCachedHome() }.getOrNull()
            val homeCandidate = cachedHome?.items?.firstOrNull {
                isAutoplayEligible(it) &&
                    it.id != failedVideoId &&
                    !autoplayPlayedIds.contains(it.id)
            } ?: cachedHome?.items?.firstOrNull {
                isAutoplayEligible(it) && it.id != failedVideoId
            }
            if (homeCandidate != null && _state.value.activeVideo?.id == failedVideoId) {
                appendAndOpenNext(_state.value, homeCandidate, fromAutoplay = true)
            } else {
                releaseBackgroundTransitionWakeLock()
            }
        }
    }

    private fun handleVideoEnded() {
        val current = _state.value
        val nextIdx = ((current.queueIndex + 1)..current.queue.lastIndex).firstOrNull { idx ->
            isAutoplayEligible(current.queue[idx])
        }
        if (nextIdx != null) {
            openVideoInternal(current.queue[nextIdx], current.queue, nextIdx, current.isExpanded, fromAutoplay = true)
            maybeRefillQueue(_state.value)
        } else if (current.autoplayEnabled) {
            val picked = pickNextAutoplayCandidate(current)
            if (picked != null) {
                appendAndOpenNext(current, picked, fromAutoplay = true)
            } else {
                advanceAfterAutoplayFailure(current.activeVideo?.id.orEmpty(), showToast = false)
            }
        }
    }

    fun playNextInQueue() {
        val current = _state.value
        consecutiveAutoplaySkips = 0
        clearQueuedNextMediaItem()
        val nextIdx = ((current.queueIndex + 1)..current.queue.lastIndex).firstOrNull { idx ->
            isAutoplayEligible(current.queue[idx])
        }
        if (nextIdx != null) {
            openVideoInternal(current.queue[nextIdx], current.queue, nextIdx, current.isExpanded)
            maybeRefillQueue(_state.value)
        } else {
            val picked = pickNextAutoplayCandidate(current) ?: return
            appendAndOpenNext(current, picked, fromAutoplay = false)
        }
    }

    private fun appendAndOpenNext(current: PlayerUiState, picked: AndroidVideoItem, fromAutoplay: Boolean = false) {
        pushBackHistory(current.activeVideo)
        val baseQueue = current.queue.ifEmpty { listOfNotNull(current.activeVideo) }
        val upToCurrent = if (current.queueIndex in baseQueue.indices) {
            baseQueue.subList(0, current.queueIndex + 1)
        } else {
            baseQueue
        }
        val updatedQueue = (upToCurrent.filter { it.id != picked.id } + picked).takeLast(200)
        openVideoInternal(picked, updatedQueue, updatedQueue.lastIndex, current.isExpanded, fromAutoplay = fromAutoplay)
    }

    fun toggleAutoplay() {
        setAutoplayEnabled(!_state.value.autoplayEnabled)
    }

    fun setAutoplayEnabled(enabled: Boolean) {
        clearQueuedNextMediaItem()
        repository.setAutoplayEnabled(enabled)
        _state.update { it.copy(autoplayEnabled = enabled) }
    }

    private fun restoreUpNextChip(isLive: Boolean, chips: List<AndroidUpNextChip>) {
        if (preferredUpNextMode == AndroidUpNextFilterMode.ALL) return
        if (isLive && preferredUpNextMode != AndroidUpNextFilterMode.RELATED) return
        val idx = chips.indexOfFirst { it.mode == preferredUpNextMode }
        if (idx >= 0) selectUpNextChip(idx)
    }

    fun selectUpNextChip(idx: Int) {
        val st = _state.value
        val chip = st.upNextChips.getOrNull(idx) ?: return
        val watch = st.watchData ?: return
        clearQueuedNextMediaItem()
        relatedJob?.cancel()
        preferredUpNextMode = chip.mode
        repository.setUpNextFilterMode(chip.mode)
        _state.update { it.copy(upNextActiveChipIdx = idx) }
        if (chip.mode == AndroidUpNextFilterMode.ALL && chip.continuation == null && relatedBase.isNotEmpty()) {
            _state.update {
                it.copy(
                    relatedItems = relatedBase,
                    relatedContinuation = relatedBaseContinuation,
                    isLoadingRelated = false,
                    isLoadingMoreRelated = false,
                )
            }
            return
        }
        val vid = watch.id
        _state.update { it.copy(isLoadingRelated = true, isLoadingMoreRelated = false) }
        relatedJob = scope.launch {
            try {
                val page = repository.loadRelatedChip(
                    videoId = vid,
                    mode = chip.mode,
                    continuation = chip.continuation,
                    channelName = watch.channel,
                    videoTitle = watch.title,
                )
                if (!isActive || _state.value.activeVideo?.id != vid || _state.value.upNextActiveChipIdx != idx) return@launch
                val filtered = rankUpNextItems(page.items, vid, chip.mode)
                val eligible = filtered.filter(::isAutoplayEligible)
                if (eligible.isNotEmpty()) {
                    lastGoodRelatedPool = eligible
                }
                _state.update { cur ->
                    if (cur.activeVideo?.id != vid) return@update cur
                    val shouldReplace = filtered.isNotEmpty() || chip.mode == AndroidUpNextFilterMode.ALL ||
                        chip.mode == AndroidUpNextFilterMode.RELATED
                    cur.copy(
                        relatedItems = if (shouldReplace) filtered else cur.relatedItems,
                        relatedContinuation = if (shouldReplace) page.continuation else cur.relatedContinuation,
                        isLoadingRelated = false,
                    )
                }
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (_: Exception) {
                _state.update { cur ->
                    if (cur.activeVideo?.id != vid) cur else cur.copy(isLoadingRelated = false)
                }
            }
        }
    }

    fun loadMoreRelated() {
        val st = _state.value
        val vid = st.activeVideo?.id ?: return
        val tok = st.relatedContinuation ?: return
        if (st.isLoadingRelated || st.isLoadingMoreRelated) return
        relatedJob?.cancel()
        _state.update { it.copy(isLoadingMoreRelated = true) }
        relatedJob = scope.launch {
            try {
                val page = repository.loadMoreRelated(vid, tok)
                if (!isActive || _state.value.upNextActiveChipIdx != st.upNextActiveChipIdx) return@launch
                _state.update { cur ->
                    if (cur.activeVideo?.id != vid) return@update cur
                    val mode = cur.upNextChips.getOrNull(cur.upNextActiveChipIdx)?.mode ?: AndroidUpNextFilterMode.ALL
                    val merged = rankUpNextItems(cur.relatedItems + page.items, vid, mode)
                    val nextToken = page.continuation?.takeUnless { it == tok }
                    val eligible = merged.filter(::isAutoplayEligible)
                    if (eligible.isNotEmpty()) {
                        lastGoodRelatedPool = eligible
                    }
                    if (cur.upNextActiveChipIdx == 0) {
                        relatedBase = merged
                        relatedBaseContinuation = nextToken
                    }
                    cur.copy(
                        relatedItems = merged,
                        relatedContinuation = nextToken,
                        isLoadingMoreRelated = false,
                    )
                }
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (_: Exception) {
                _state.update { cur ->
                    if (cur.activeVideo?.id != vid) cur else cur.copy(isLoadingMoreRelated = false)
                }
            }
        }
    }

    fun playPreviousInQueue() {
        val current = _state.value
        val curPosMs = pendingSeekTargetMs ?: exoPlayer.currentPosition.coerceAtLeast(0L)
        if (curPosMs > 4_000L) {
            seekTo(0L)
            return
        }
        clearQueuedNextMediaItem()
        val prevIdx = current.queueIndex - 1
        if (prevIdx in current.queue.indices) {
            val target = current.queue[prevIdx]
            if (backHistory.lastOrNull()?.id == target.id) {
                backHistory.removeLast()
            }
            openVideoInternal(target, current.queue, prevIdx, current.isExpanded)
            return
        }
        val prevFromHistory = if (backHistory.isNotEmpty()) backHistory.removeLast() else null
        if (prevFromHistory != null) {
            val curActive = current.activeVideo
            val newQueue = if (curActive != null && curActive.id != prevFromHistory.id) {
                listOf(prevFromHistory, curActive)
            } else {
                listOf(prevFromHistory)
            }
            openVideoInternal(prevFromHistory, newQueue, 0, current.isExpanded)
        }
    }

    fun hasNextInQueueOrRelated(): Boolean {
        val st = _state.value
        return (st.queueIndex + 1 in st.queue.indices) || st.relatedItems.isNotEmpty()
    }

    fun hasPreviousInQueue(): Boolean {
        val st = _state.value
        return (st.queueIndex - 1 in st.queue.indices) || backHistory.isNotEmpty() || exoPlayer.currentPosition > 4000L
    }

    fun continueInBackgroundAudioFromPip() {
        if (_state.value.activeVideo == null) return
        backgroundFromPip = true
        appInForeground = false
        inPipMode = false
        updateVideoTrackDisable()
        syncProgressNow()
    }

    fun isBackgroundFromPip(): Boolean = backgroundFromPip

    fun clearBackgroundFromPip() {
        backgroundFromPip = false
    }

    fun shouldKeepBackgroundAlive(): Boolean =
        _state.value.backgroundPlaybackEnabled || backgroundFromPip

    fun onAppForegroundState(inForeground: Boolean, isPipMode: Boolean) {
        appInForeground = inForeground
        inPipMode = isPipMode
        updateVideoTrackDisable()
        syncProgressNow()
        val st = _state.value
        if (inForeground && !isPipMode) {
            val wd = st.watchData
            if (playingBackgroundAudioOnlySource && !st.audioOnlyMode && wd != null && !wd.isLive) {
                val opt = st.qualities.firstOrNull { it.id == st.selectedQualityId }
                    ?: defaultWatchQuality(st.qualities, repository.getPreferredMaxQuality(), wd.isLive)
                if (opt != null) {
                    val resumeMs = maxOf(exoPlayer.currentPosition.coerceAtLeast(0L), _progressState.value.positionMs)
                    prepareStream(wd, opt, seekToMs = resumeMs)
                }
            } else if (st.watchError != null &&
                isTransientNetworkError(st.watchError) &&
                !st.isLoadingWatch &&
                hasValidatedNetwork()
            ) {
                retryWatch(preservePosition = true)
            }
        }
    }

    private fun updateVideoTrackDisable() {
        val st = _state.value
        val shouldDisable = st.audioOnlyMode || (!appInForeground && !inPipMode && (st.backgroundPlaybackEnabled || backgroundFromPip))
        val data = st.watchData
        val selectedOpt = st.qualities.firstOrNull { it.id == st.selectedQualityId }
        val fmt = selectedOpt?.format
        val liveHeightConstraint = if (data?.isLive == true && !playingTrimmedHlsProxy && selectedOpt?.isAutoHls == false && fmt != null && fmt.height > 0u) {
            fmt.height.toInt()
        } else {
            -1
        }
        val prevDisabled = lastVideoTrackDisabled
        if (prevDisabled == shouldDisable &&
            lastCaptionsEnabled == st.captionsEnabled &&
            lastLiveHeightConstraint == liveHeightConstraint
        ) {
            return
        }
        val preEnablePosMs = if (prevDisabled == true && !shouldDisable) {
            maxOf(exoPlayer.currentPosition.coerceAtLeast(0L), _progressState.value.positionMs)
        } else {
            0L
        }
        val activeId = st.activeVideo?.id

        lastVideoTrackDisabled = shouldDisable
        lastCaptionsEnabled = st.captionsEnabled
        lastLiveHeightConstraint = liveHeightConstraint

        val builder = exoPlayer.trackSelectionParameters
            .buildUpon()
            .setTrackTypeDisabled(C.TRACK_TYPE_VIDEO, shouldDisable)
            .setTrackTypeDisabled(C.TRACK_TYPE_TEXT, !st.captionsEnabled)
        if (liveHeightConstraint > 0) {
            builder
                .setMaxVideoSize(Int.MAX_VALUE, liveHeightConstraint)
                .setMinVideoSize(0, (liveHeightConstraint - 20).coerceAtLeast(0))
                .setForceHighestSupportedBitrate(true)
        } else {
            builder
                .clearVideoSizeConstraints()
                .setForceHighestSupportedBitrate(false)
        }
        exoPlayer.trackSelectionParameters = builder.build()

        if (prevDisabled == true && !shouldDisable && preEnablePosMs > 3_000L && data?.isLive != true && activeId != null) {
            resyncSeekJob?.cancel()
            resyncSeekJob = scope.launch {
                delay(250L)
                if (_state.value.activeVideo?.id == activeId &&
                    exoPlayer.playbackState != Player.STATE_IDLE &&
                    exoPlayer.currentPosition < 1_500L
                ) {
                    exoPlayer.seekTo(preEnablePosMs)
                    syncProgressNow()
                }
            }
        }
    }

    private fun tryStepDownQuality(minQualityClass: UInt = 360u): Boolean {
        val st = _state.value
        val nonAuto = st.qualities.filter { !it.isAutoHls }
        if (nonAuto.size <= 1) return false
        val curIdx = nonAuto.indexOfFirst { it.id == st.selectedQualityId }
        val nextOption = when {
            curIdx >= 0 && curIdx + 1 < nonAuto.size ->
                nonAuto.drop(curIdx + 1).firstOrNull { it.qualityClass >= minQualityClass }
            curIdx == -1 ->
                nonAuto.firstOrNull { it.qualityClass in minQualityClass..720u }
            else -> null
        } ?: return false
        AndroidDiagnostics.recordRebuffer(repository, st.activeVideo?.id.orEmpty(), "Auto-step-down -> ${nextOption.label}")
        Toast.makeText(appContext, "Network slow · switched to ${nextOption.label}", Toast.LENGTH_SHORT).show()
        selectQuality(nextOption.id, isAutoStepDown = true)
        return true
    }

    private fun recoverExpiredOrStalledStream(
        videoId: String,
        forceFallback: Boolean,
        directIosDenied: Boolean = false,
    ) {
        if (recoveryAttemptedForVideoId == videoId) return
        recoveryAttemptedForVideoId = videoId
        autoStepDownCountForVideo = 0
        behindLiveWindowRetriesForVideo = 0
        hasStartedPlaybackForVideo = false
        bufferingStartedElapsedMs = 0L
        recentRebuffersElapsed.clear()
        val resumeMs = exoPlayer.currentPosition.coerceAtLeast(0L).takeIf { it > 0L }
            ?: _progressState.value.positionMs
        clearQueuedNextMediaItem()
        watchJob?.cancel()
        prepareJob?.cancel()
        watchJob = scope.launch {
            try {
                acquireBackgroundTransitionWakeLock()
                _state.update { it.copy(isBuffering = true, watchError = null) }
                val backoffMs = listOf(2_000L, 5_000L, 10_000L, 15_000L)
                var fetched: AndroidWatchData? = null
                var lastErr: Exception? = null
                for (attempt in 0..backoffMs.size) {
                    try {
                        fetched = repository.fetchWatch(
                            videoId,
                            forceFallback = forceFallback,
                            directIosDenied = directIosDenied,
                            allowWebViewPoToken = appInForeground || inPipMode,
                        )
                        break
                    } catch (e: Exception) {
                        lastErr = e
                        if (attempt < backoffMs.size && isTransientNetworkError(e.message)) {
                            val waitMs = backoffMs[attempt]
                            var waited = 0L
                            while (waited < waitMs && !hasValidatedNetwork()) {
                                delay(500L)
                                waited += 500L
                            }
                            if (waited < waitMs) delay(waitMs - waited)
                            continue
                        }
                        throw e
                    }
                }
                val data = fetched ?: throw (lastErr ?: IllegalStateException("Failed to recover stream"))
                if (_state.value.activeVideo?.id != videoId) return@launch
                val qualities = buildQualityOptions(data)
                // Restore preferred quality on fresh fallback client instead of locking onto a degraded tier.
                val option = if (forceFallback) {
                    defaultWatchQuality(qualities, repository.getPreferredMaxQuality(), data.isLive)
                } else {
                    qualities.firstOrNull { it.id == _state.value.selectedQualityId }
                        ?: defaultWatchQuality(qualities, repository.getPreferredMaxQuality(), data.isLive)
                } ?: error("No playable stream found during recovery")
                val baseRel = data.related.filter { !it.isShort && it.id.isNotEmpty() && it.id != data.id }
                    .distinctBy { it.id }
                relatedBase = baseRel
                relatedBaseContinuation = data.relatedContinuation
                _state.update {
                    val previousAudio = it.watchData?.audioTracks?.getOrNull(it.selectedAudioTrackIndex)
                    val matched = data.audioTracks.indexOfFirst { track ->
                        track.id.isNotBlank() && track.id == previousAudio?.id
                    }
                    it.copy(
                        selectedAudioTrackIndex = matched.takeIf { idx -> idx >= 0 }
                            ?: data.audioTracks.indexOfFirst { track -> track.isDefault }.coerceAtLeast(0),
                        watchData = data,
                        qualities = qualities,
                        selectedQualityId = option.id,
                        relatedItems = baseRel,
                        relatedContinuation = data.relatedContinuation,
                        upNextChips = data.upNextChips,
                    )
                }
                prepareStream(data, option, seekToMs = if (data.isLive) 0L else resumeMs)
            } catch (e: Exception) {
                if (!isActive || _state.value.activeVideo?.id != videoId) return@launch
                releaseBackgroundTransitionWakeLock()
                _state.update {
                    it.copy(
                        isBuffering = false,
                        watchError = e.message ?: "Failed to recover stream",
                    )
                }
            }
        }
    }

    private fun openVideoInternal(
        video: AndroidVideoItem,
        queue: List<AndroidVideoItem>,
        queueIndex: Int,
        expand: Boolean,
        startMs: Long = 0L,
        fromAutoplay: Boolean = false,
    ) {
        flushWatchtime(isFinal = true)
        watchtimeHandle = null
        watchJob?.cancel()
        prepareJob?.cancel()
        clearQueuedNextMediaItem()
        dislikesJob?.cancel()
        relatedJob?.cancel()
        liveChatJob?.cancel()
        sponsorJob?.cancel()
        silenceCutJob?.cancel()
        aiCutJob?.cancel()
        relatedBase = emptyList()
        relatedBaseContinuation = null
        attachedSubUrl = null
        hasStartedPlaybackForVideo = false
        autoStepDownCountForVideo = 0
        behindLiveWindowRetriesForVideo = 0
        playingTrimmedHlsProxy = false
        playingLiveDvrDash = false
        if (_state.value.activeVideo?.id != video.id) {
            liveDvrFallbackIds.remove(video.id)
        }
        bufferingStartedElapsedMs = 0L
        lastSeekAtElapsedMs = 0L
        seekGraceUntilElapsedMs = 0L
        pendingSeekTargetMs = null
        seekCommitJob?.cancel()
        seekCommitJob = null
        recentRebuffersElapsed.clear()
        sponsorUnskipped.clear()
        streamFetchStartedMs = SystemClock.elapsedRealtime()
        retryDirectFor = null
        autoplayCandidate = fromAutoplay
        recoveryAttemptedForVideoId = null
        autoplayPlayedIds.add(video.id)
        if (autoplayPlayedIds.size > 120) {
            val iter = autoplayPlayedIds.iterator()
            repeat(40) { if (iter.hasNext()) { iter.next(); iter.remove() } }
        }
        lastAutoSkippedKey = null
        lastCutTargetSecs = -1.0
        bypassCutRange = null
        isBoostedByAutoCut = false
        if (sleepTimerDeadlineElapsedMs == 0L) {
            exoPlayer.volume = 1.0f
        }
        exoPlayer.playbackParameters = PlaybackParameters(_state.value.playbackSpeed)
        val inBackgroundTransition = !appInForeground && !inPipMode && _state.value.backgroundPlaybackEnabled
        if (inBackgroundTransition) {
            acquireBackgroundTransitionWakeLock()
            runCatching {
                ContextCompat.startForegroundService(appContext, Intent(appContext, PlaybackService::class.java))
            }
            // Keep existing media item attached during background fetch so MediaSessionService stays foregrounded.
            if (exoPlayer.playbackState != Player.STATE_ENDED) {
                exoPlayer.pause()
            }
        } else {
            exoPlayer.stop()
            exoPlayer.clearMediaItems()
        }
        _progressState.value = PlaybackProgressState(
            sleepTimerRemainingMs = _progressState.value.sleepTimerRemainingMs,
        )

        _state.update {
            it.copy(
                activeVideo = video,
                watchData = null,
                isLoadingWatch = true,
                watchError = null,
                isExpanded = expand,
                isBuffering = true,
                isHolding2x = false,
                qualities = emptyList(),
                selectedAudioTrackIndex = 0,
                captionsEnabled = false,
                selectedCaptionIndex = 0,
                selectedCaptionTlang = null,
                transcriptCues = emptyList(),
                isLoadingTranscript = false,
                transcriptError = null,
                queue = queue,
                queueIndex = queueIndex,
                comments = emptyList(),
                commentEmotes = emptyList(),
                commentsNextToken = null,
                commentsCreateParams = null,
                commentSortOptions = emptyList(),
                selectedCommentSortIdx = 0,
                isLoadingComments = false,
                expandedReplies = emptyMap(),
                loadingReplyIds = emptySet(),
                sponsorSegments = emptyList(),
                activeSkipSegment = null,
                lastSponsorSkip = null,
                hasPreviousVideo = (queueIndex - 1 in queue.indices) || backHistory.isNotEmpty(),
                deArrowBranding = null,
                liveChatOpen = false,
                liveChatMessages = emptyList(),
                liveChatNextToken = null,
                liveChatSendParams = null,
                liveChatRestrictedMessage = null,
                liveChatEmotes = emptyList(),
                liveChatViewOptions = emptyList(),
                liveChatIsReplay = false,
                liveChatPoll = null,
                liveChatPinnedMessage = null,
                isLoadingLiveChat = false,
                liveChatError = null,
                autoCutEnabled = false,
                aiCutEnabled = false,
                isAnalyzingAiCut = false,
                aiCutError = null,
                aiCutModelUsed = null,
                aiCutFromCache = false,
                silenceCutSegments = emptyList(),
                aiCutSegments = emptyList(),
                activeCutSegments = emptyList(),
                cutStatusBadge = null,
                cutsSkippedCount = 0,
                cutsSavedSecs = 0.0,
                upNextChips = emptyList(),
                upNextActiveChipIdx = 0,
                relatedItems = if (fromAutoplay) it.relatedItems.ifEmpty { lastGoodRelatedPool } else emptyList(),
                relatedContinuation = null,
                isLoadingRelated = false,
                isLoadingMoreRelated = false,
            )
        }

        watchJob = scope.launch {
            try {
                val cachedPair = prefetchedNextWatch
                val data = if (cachedPair != null &&
                    cachedPair.first == video.id &&
                    (SystemClock.elapsedRealtime() - prefetchedNextAtElapsedMs) < 10 * 60_000L
                ) {
                    prefetchedNextWatch = null
                    cachedPair.second
                } else {
                    val backoffMs = if (fromAutoplay || !appInForeground) {
                        listOf(2_000L, 5_000L, 10_000L, 15_000L)
                    } else {
                        listOf(2_000L, 4_000L)
                    }
                    var fetched: AndroidWatchData? = null
                    var lastErr: Exception? = null
                    for (attempt in 0..backoffMs.size) {
                        try {
                            fetched = repository.fetchWatch(
                                video.id,
                                allowWebViewPoToken = appInForeground || inPipMode,
                            )
                            break
                        } catch (e: Exception) {
                            lastErr = e
                            val transient = isTransientNetworkError(e.message)
                            if (attempt < backoffMs.size && transient) {
                                val waitMs = backoffMs[attempt]
                                var waited = 0L
                                while (waited < waitMs && !hasValidatedNetwork()) {
                                    delay(500L)
                                    waited += 500L
                                }
                                if (waited < waitMs) {
                                    delay(waitMs - waited)
                                }
                                continue
                            }
                            throw e
                        }
                    }
                    fetched ?: throw (lastErr ?: IllegalStateException("Failed to resolve video stream"))
                }
                val qualities = buildQualityOptions(data)
                val defaultQuality = defaultWatchQuality(qualities, repository.getPreferredMaxQuality(), data.isLive)
                val defaultAudioIdx = data.audioTracks.indexOfFirst { it.isDefault }.coerceAtLeast(0)
                val baseRel = rankUpNextItems(data.related, data.id)
                val eligibleBaseRel = baseRel.filter(::isAutoplayEligible)
                if (eligibleBaseRel.isNotEmpty()) {
                    lastGoodRelatedPool = eligibleBaseRel
                }
                relatedBase = baseRel
                relatedBaseContinuation = data.relatedContinuation

                _state.update {
                    it.copy(
                        watchData = data,
                        isLoadingWatch = false,
                        watchError = null,
                        qualities = qualities,
                        selectedQualityId = defaultQuality?.id ?: "auto",
                        selectedAudioTrackIndex = defaultAudioIdx,
                        isLikedLocal = data.isLiked,
                        isDislikedLocal = data.isDisliked,
                        isSubscribedLocal = data.isSubscribed,
                        notificationLevel = data.notifications.level,
                        commentsNextToken = data.commentsToken,
                        upNextChips = data.upNextChips,
                        upNextActiveChipIdx = 0,
                        relatedItems = baseRel.ifEmpty { lastGoodRelatedPool },
                        relatedContinuation = data.relatedContinuation,
                        isLoadingRelated = false,
                        isLoadingMoreRelated = false,
                    )
                }

                if (defaultQuality != null) {
                    val enrichedItem = video.copy(
                        title = data.title.ifBlank { video.title },
                        channel = data.channel.ifBlank { video.channel },
                        channelId = data.channelId ?: video.channelId,
                        channelAvatarUrl = data.channelAvatarUrl ?: video.channelAvatarUrl,
                        thumbnailUrl = video.thumbnailUrl.ifBlank { "https://i.ytimg.com/vi/${data.id}/hqdefault.jpg" },
                        isLive = data.isLive,
                        isShort = false,
                    )
                    val effectiveStartMs = resolveResumeStartMs(video, data, startMs, fromAutoplay)
                    repository.recordLocalWatchHistory(enrichedItem)
                    prepareStream(data, defaultQuality, seekToMs = effectiveStartMs)
                    startWatchtimeTracking(video.id, initialPosSecs = effectiveStartMs / 1000.0)
                } else {
                    recordUnplayableVideo(video.id)
                    if (fromAutoplay && consecutiveAutoplaySkips < 5) {
                        advanceAfterAutoplayFailure(video.id, showToast = true)
                        return@launch
                    }
                    releaseBackgroundTransitionWakeLock()
                    _state.update {
                        it.copy(
                            isBuffering = false,
                            watchError = "No playable stream found for this video",
                            relatedItems = it.relatedItems.ifEmpty { lastGoodRelatedPool },
                        )
                    }
                }

                data.commentsToken?.let { loadComments(it, reset = true) }
                launchSponsorAndDeArrow(video.id)
                maybeAutoRunCuts(data)
                restoreUpNextChip(data.isLive, data.upNextChips)
            } catch (e: Exception) {
                if (!isActive || _state.value.activeVideo?.id != video.id) return@launch
                val errMsg = e.message ?: "Failed to resolve video stream"
                val transientNet = isTransientNetworkError(errMsg)
                if (isUnplayableOrMembersError(errMsg)) {
                    recordUnplayableVideo(video.id)
                }
                if (!transientNet && isUnplayableOrMembersError(errMsg) &&
                    fromAutoplay &&
                    consecutiveAutoplaySkips < 5
                ) {
                    advanceAfterAutoplayFailure(video.id, showToast = true)
                    return@launch
                }
                releaseBackgroundTransitionWakeLock()
                _state.update {
                    it.copy(
                        isLoadingWatch = false,
                        isBuffering = false,
                        watchError = errMsg,
                        relatedItems = it.relatedItems.ifEmpty { lastGoodRelatedPool },
                    )
                }
            }
        }
    }

    private fun resolveResumeStartMs(
        video: AndroidVideoItem,
        data: AndroidWatchData,
        explicitStartMs: Long,
        fromAutoplay: Boolean,
    ): Long {
        if (explicitStartMs > 0L) return explicitStartMs
        if (fromAutoplay || data.isLive || data.durationSecs <= 10.0) return 0L
        val pct = video.watchedPercent ?: return 0L
        if (pct <= 0.02f || pct >= 0.94f) return 0L
        return (pct * data.durationSecs * 1000.0).toLong().coerceAtLeast(0L)
    }

    private fun startWatchtimeTracking(videoId: String, initialPosSecs: Double = 0.0) {
        scope.launch {
            val handle = repository.reportPlay(videoId) ?: return@launch
            watchtimeHandle = handle
            watchtimeStartedAtMs = System.currentTimeMillis()
            lastReportWallMs = watchtimeStartedAtMs
            lastReportedPosSecs = initialPosSecs.coerceAtLeast(0.0)
        }
    }

    private fun flushWatchtime(isFinal: Boolean) {
        val handle = watchtimeHandle ?: return
        val toSecs = (exoPlayer.currentPosition.coerceAtLeast(0L)) / 1000.0
        val fromSecs = lastReportedPosSecs.coerceAtMost(toSecs)
        val now = System.currentTimeMillis()
        val elapsedSecs = ((now - watchtimeStartedAtMs).coerceAtLeast(0L)) / 1000.0
        lastReportedPosSecs = toSecs
        lastReportWallMs = now
        scope.launch {
            repository.reportWatchtime(handle, fromSecs, toSecs, elapsedSecs, isFinal)
        }
    }

    fun selectQuality(qualityId: String, isAutoStepDown: Boolean = false) {
        val data = _state.value.watchData ?: return
        val option = _state.value.qualities.firstOrNull { it.id == qualityId } ?: return
        val pos = exoPlayer.currentPosition.coerceAtLeast(0L).takeIf { it > 0L }
            ?: _progressState.value.positionMs
        if (!isAutoStepDown) {
            autoStepDownCountForVideo = 0
        }
        behindLiveWindowRetriesForVideo = 0
        _state.update { it.copy(selectedQualityId = option.id, watchError = null) }
        prepareStream(data, option, seekToMs = if (data.isLive) 0L else pos)
    }

    fun selectAudioTrack(index: Int) {
        val data = _state.value.watchData ?: return
        if (index !in data.audioTracks.indices) return
        val option = _state.value.qualities.firstOrNull { it.id == _state.value.selectedQualityId }
            ?: _state.value.qualities.firstOrNull()
            ?: return
        val pos = exoPlayer.currentPosition.coerceAtLeast(0L).takeIf { it > 0L }
            ?: _progressState.value.positionMs
        _state.update { it.copy(selectedAudioTrackIndex = index) }
        prepareStream(data, option, seekToMs = if (data.isLive) 0L else pos)
    }

    fun toggleAudioOnlyMode() {
        val next = !_state.value.audioOnlyMode
        _state.update { it.copy(audioOnlyMode = next) }
        val data = _state.value.watchData ?: return
        val option = _state.value.qualities.firstOrNull { it.id == _state.value.selectedQualityId }
            ?: _state.value.qualities.firstOrNull()
            ?: return
        val pos = exoPlayer.currentPosition.coerceAtLeast(0L).takeIf { it > 0L }
            ?: _progressState.value.positionMs
        prepareStream(data, option, seekToMs = if (data.isLive) 0L else pos)
    }

    fun toggleCaptionsQuick() {
        val data = _state.value.watchData ?: return
        if (data.captions.isEmpty()) {
            Toast.makeText(appContext, "No captions available for this video", Toast.LENGTH_SHORT).show()
            return
        }
        val next = !_state.value.captionsEnabled
        _state.update { it.copy(captionsEnabled = next) }
        applyTextTrackSelection(next)
        val wantedUrl = resolveSubtitleUrl(data)
        if (next && wantedUrl != null && wantedUrl != attachedSubUrl) {
            val option = _state.value.qualities.firstOrNull { it.id == _state.value.selectedQualityId }
                ?: _state.value.qualities.firstOrNull()
                ?: return
            val pos = exoPlayer.currentPosition.coerceAtLeast(0L).takeIf { it > 0L }
            ?: _progressState.value.positionMs
            prepareStream(data, option, seekToMs = if (data.isLive) 0L else pos)
        }
    }

    fun selectCaption(index: Int?, tlangCode: String? = null) {
        val data = _state.value.watchData ?: return
        if (index == null) {
            _state.update { it.copy(captionsEnabled = false, selectedCaptionTlang = null) }
            applyTextTrackSelection(false)
            return
        }
        if (index !in data.captions.indices) return
        val pos = exoPlayer.currentPosition.coerceAtLeast(0L).takeIf { it > 0L }
            ?: _progressState.value.positionMs
        _state.update {
            it.copy(
                captionsEnabled = true,
                selectedCaptionIndex = index,
                selectedCaptionTlang = tlangCode,
            )
        }
        val option = _state.value.qualities.firstOrNull { it.id == _state.value.selectedQualityId }
            ?: _state.value.qualities.firstOrNull()
            ?: return
        prepareStream(data, option, seekToMs = if (data.isLive) 0L else pos)
        applyTextTrackSelection(true)
    }

    private fun applyTextTrackSelection(enabled: Boolean) {
        updateVideoTrackDisable()
    }

    private fun resolveSubtitleUrl(data: AndroidWatchData): String? {
        val st = _state.value
        if (!st.captionsEnabled) return null
        val track = data.captions.getOrNull(st.selectedCaptionIndex) ?: return null
        val tlang = st.selectedCaptionTlang?.takeIf { it.isNotBlank() } ?: return track.vttUrl
        val uri = Uri.parse(track.vttUrl)
        val builder = uri.buildUpon().clearQuery()
        for (name in uri.queryParameterNames) {
            if (name != "tlang") {
                uri.getQueryParameter(name)?.let { builder.appendQueryParameter(name, it) }
            }
        }
        builder.appendQueryParameter("tlang", tlang)
        return builder.build().toString()
    }

    private fun detectSubtitleMimeType(url: String): String {
        val low = url.lowercase()
        return when {
            low.contains("fmt=ttml") || low.contains(".ttml") -> MimeTypes.APPLICATION_TTML
            low.contains("fmt=srv") -> MimeTypes.TEXT_UNKNOWN
            else -> MimeTypes.TEXT_VTT
        }
    }

    private suspend fun buildMediaSourceForWatch(
        data: AndroidWatchData,
        option: QualityOption,
        thumbnailUrl: String,
        audioTrackIdx: Int,
        audioOnly: Boolean,
        subUrl: String?,
    ): BuiltMediaSource? {
        val ua = data.userAgent.ifBlank {
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36"
        }
        val loadErrorPolicy = AppNetwork.buildLoadErrorHandlingPolicy()
        val activeAudioTrack = data.audioTracks.getOrNull(audioTrackIdx)
        val activeAudioUrl = activeAudioTrack?.url ?: data.audioUrl
        val activeAudioLen = activeAudioTrack?.contentLength?.toLong() ?: 0L
        val hlsUrl = data.hlsUrl
        val artworkUri = thumbnailUrl.takeIf { it.isNotBlank() }?.let { Uri.parse(it) }
            ?: Uri.parse("https://i.ytimg.com/vi/${data.id}/hqdefault.jpg")
        val mediaMetadata = MediaMetadata.Builder()
            .setTitle(data.title)
            .setArtist(data.channel)
            .setArtworkUri(artworkUri)
            .build()

        val subConfigs = if (!subUrl.isNullOrBlank()) {
            listOf(
                MediaItem.SubtitleConfiguration.Builder(Uri.parse(subUrl))
                    .setMimeType(detectSubtitleMimeType(subUrl))
                    .setSelectionFlags(C.SELECTION_FLAG_DEFAULT)
                    .build(),
            )
        } else {
            emptyList()
        }

        fun buildMediaItem(url: String, withSubtitles: Boolean = true): MediaItem {
            val builder = MediaItem.Builder()
                .setUri(Uri.parse(url))
                .setMediaId(data.id)
                .setMediaMetadata(mediaMetadata)
            if (withSubtitles && subConfigs.isNotEmpty()) {
                builder.setSubtitleConfigurations(subConfigs)
            }
            return builder.build()
        }

        fun isHlsUrl(url: String): Boolean =
            url.contains(".m3u8", ignoreCase = true) || url.contains("/manifest/hls", ignoreCase = true)

        fun isDashUrl(url: String): Boolean =
            url.contains(".mpd", ignoreCase = true) || url.contains("/ld/", ignoreCase = true)

        fun createSource(url: String, withSubtitles: Boolean = true, allowChunkless: Boolean = true): MediaSource {
            val isLocalProxy = url.startsWith("http://127.0.0.1:")
            val hls = isHlsUrl(url)
            val dash = isDashUrl(url)
            // StreamProxy already buffers in bounded RAM and live/HLS/DASH segments rotate signed URLs;
            // bypass SimpleCache for all of them to avoid disk lock contention and LRU churn.
            val dsFactory = AppNetwork.buildCachedDataSourceFactory(
                context = appContext,
                userAgent = ua,
                useCache = !isLocalProxy && !hls && !dash && !data.isLive && data.durationSecs <= 600.0,
            )
            return when {
                dash -> DashMediaSource.Factory(dsFactory)
                    .setLoadErrorHandlingPolicy(loadErrorPolicy)
                    .createMediaSource(buildMediaItem(url, withSubtitles))
                hls -> HlsMediaSource.Factory(dsFactory)
                    .setLoadErrorHandlingPolicy(loadErrorPolicy)
                    .setAllowChunklessPreparation(allowChunkless)
                    .createMediaSource(buildMediaItem(url, withSubtitles))
                else -> ProgressiveMediaSource.Factory(dsFactory)
                    .setLoadErrorHandlingPolicy(loadErrorPolicy)
                    .createMediaSource(buildMediaItem(url, withSubtitles))
            }
        }

        val newProxyUrls = mutableListOf<String>()
        suspend fun progressiveUrl(url: String, length: Long): String {
            if (data.playerClientLabel == DIRECT_TV_SOURCE) return url
            if (data.id == retryDirectFor && data.playerClientLabel == "InnerTube (iOS)") return url
            return repository.proxyStreamUrl(url, length, ua).also { newProxyUrls.add(it) }
        }
        var usedTrimmedHlsProxy = false
        var usedLiveDvrDash = false
        var usedAudioOnly = false

        suspend fun buildVideoAudioSource(
            videoUrl: String,
            videoLen: Long,
            audioUrl: String,
            audioLen: Long,
        ): MediaSource {
            val proxiedV = if (!isHlsUrl(videoUrl)) {
                progressiveUrl(videoUrl, videoLen)
            } else {
                videoUrl
            }
            val proxiedA = if (!isHlsUrl(audioUrl)) {
                progressiveUrl(audioUrl, audioLen)
            } else {
                audioUrl
            }
            val allowChunkless = !(isHlsUrl(proxiedV) && isHlsUrl(proxiedA))
            val videoSrc = createSource(proxiedV, withSubtitles = true, allowChunkless = allowChunkless)
            val audioSrc = createSource(proxiedA, withSubtitles = false, allowChunkless = allowChunkless)
            return MergingMediaSource(true, videoSrc, audioSrc)
        }

        val liveDvrMpd = data.liveDvrMpdUrl?.takeIf {
            data.isLive && it.isNotBlank() && data.id !in liveDvrFallbackIds
        }
        val preferHlsClient = data.playerClientLabel.contains("VisionOS", ignoreCase = true) ||
            data.playerClientLabel.contains("iOS", ignoreCase = true)
        val finalSource: MediaSource = if (audioOnly && !activeAudioUrl.isNullOrBlank()) {
            usedAudioOnly = true
            val resolvedAudio = when {
                isHlsUrl(activeAudioUrl) -> activeAudioUrl
                preferHlsClient && !hlsUrl.isNullOrBlank() -> {
                    val proxiedHls = repository.proxyHlsUrl(hlsUrl, 144, data.isLive)
                    usedTrimmedHlsProxy = proxiedHls.startsWith("http://127.0.0.1:")
                    if (usedTrimmedHlsProxy) newProxyUrls.add(proxiedHls)
                    proxiedHls
                }
                else -> progressiveUrl(activeAudioUrl, activeAudioLen)
            }
            createSource(resolvedAudio)
        } else if (liveDvrMpd != null && audioTrackIdx == 0) {
            usedLiveDvrDash = true
            newProxyUrls.add(liveDvrMpd)
            createSource(liveDvrMpd)
        } else if (option.isAutoHls && !hlsUrl.isNullOrBlank()) {
            val hasMultiAudio = data.audioTracks.size > 1
            if (hasMultiAudio && audioTrackIdx == 0) {
                // Raw VisionOS HLS master manifests can mark an AI-dubbed track as DEFAULT=YES
                // (especially when gl=US/hl=en). Route through proxyHlsUrl so select_hls_master
                // keeps only the creator's original audio track inside one synced HlsMediaSource.
                val targetH = repository.getPreferredMaxQuality().takeIf { it > 0 } ?: 1080
                val proxiedHls = repository.proxyHlsUrl(hlsUrl, targetH, data.isLive)
                usedTrimmedHlsProxy = proxiedHls.startsWith("http://127.0.0.1:")
                if (usedTrimmedHlsProxy) newProxyUrls.add(proxiedHls)
                createSource(proxiedHls)
            } else if (hasMultiAudio && !activeAudioUrl.isNullOrBlank()) {
                val prefH = repository.getPreferredMaxQuality().takeIf { it > 0 } ?: 1080
                val fallbackFmt = data.videoFormats.firstOrNull { it.qualityClass.toInt() <= prefH }
                    ?: data.videoFormats.firstOrNull()
                if (fallbackFmt != null) {
                    buildVideoAudioSource(
                        videoUrl = fallbackFmt.url,
                        videoLen = fallbackFmt.contentLength.toLong(),
                        audioUrl = activeAudioUrl,
                        audioLen = activeAudioLen,
                    )
                } else {
                    createSource(hlsUrl)
                }
            } else {
                createSource(hlsUrl)
            }
        } else {
            val fmt = option.format ?: return null
            val preferHlsProxy = isHlsUrl(fmt.url) || preferHlsClient
            if (!hlsUrl.isNullOrBlank() && preferHlsProxy && audioTrackIdx == 0) {
                // Use a single trimmed HLS master manifest via StreamProxy for Live, HLS-backed,
                // and VisionOS streams so video and audio stay natively synced in one HlsMediaSource
                // without hitting HTTP 403 on VisionOS progressive videoplayback range requests.
                val targetH = fmt.qualityClass.toInt().coerceAtLeast(144)
                val proxiedHls = repository.proxyHlsUrl(hlsUrl, targetH, data.isLive)
                usedTrimmedHlsProxy = proxiedHls.startsWith("http://127.0.0.1:")
                if (usedTrimmedHlsProxy) newProxyUrls.add(proxiedHls)
                createSource(proxiedHls)
            } else if (fmt.hasAudio || activeAudioUrl.isNullOrBlank()) {
                val proxiedV = if (!isHlsUrl(fmt.url)) {
                    progressiveUrl(fmt.url, fmt.contentLength.toLong())
                } else {
                    fmt.url
                }
                createSource(proxiedV)
            } else {
                buildVideoAudioSource(
                    videoUrl = fmt.url,
                    videoLen = fmt.contentLength.toLong(),
                    audioUrl = activeAudioUrl,
                    audioLen = activeAudioLen,
                )
            }
        }

        return BuiltMediaSource(
            source = finalSource,
            proxyUrls = newProxyUrls,
            usedTrimmedHlsProxy = usedTrimmedHlsProxy,
            usedLiveDvrDash = usedLiveDvrDash,
            isBackgroundAudioOnly = usedAudioOnly,
        )
    }

    private fun prepareStream(data: AndroidWatchData, option: QualityOption, seekToMs: Long) {
        prepareJob?.cancel()
        prepareJob = scope.launch {
            val st = _state.value
            if (st.activeVideo?.id != data.id) return@launch
            val subUrl = if (data.isLive) null else resolveSubtitleUrl(data)
            attachedSubUrl = subUrl
            val bgAudioOnly = !appInForeground &&
                !inPipMode &&
                st.backgroundPlaybackEnabled &&
                !data.isLive &&
                (!data.audioUrl.isNullOrBlank() || data.audioTracks.isNotEmpty())
            val wantAudioOnly = st.audioOnlyMode || bgAudioOnly
            val built = buildMediaSourceForWatch(
                data = data,
                option = option,
                thumbnailUrl = st.activeVideo?.thumbnailUrl.orEmpty(),
                audioTrackIdx = st.selectedAudioTrackIndex,
                audioOnly = wantAudioOnly,
                subUrl = subUrl,
            ) ?: return@launch

            if (_state.value.activeVideo?.id != data.id) return@launch
            playingTrimmedHlsProxy = built.usedTrimmedHlsProxy
            playingLiveDvrDash = built.usedLiveDvrDash
            playingBackgroundAudioOnlySource = built.isBackgroundAudioOnly && !st.audioOnlyMode
            activeProxyUrls = built.proxyUrls
            val keepProxies = (activeProxyUrls + queuedNextEntry?.proxyUrls.orEmpty()).distinct()
            scope.launch { repository.cancelIdleProxySessions(keepProxies) }

            updateVideoTrackDisable()

            if (seekToMs > 0L) {
                val nowElapsed = SystemClock.elapsedRealtime()
                lastSeekAtElapsedMs = nowElapsed
                seekGraceUntilElapsedMs = nowElapsed + 4_500L
                exoPlayer.setMediaSource(built.source, seekToMs)
            } else {
                exoPlayer.setMediaSource(built.source)
            }
            exoPlayer.playbackParameters = PlaybackParameters(
                if (_state.value.isHolding2x) 2.0f else _state.value.playbackSpeed,
            )
            exoPlayer.prepare()
            exoPlayer.playWhenReady = true
            exoPlayer.play()
            ensureMediaSessionBound()
        }
    }

    private fun acquireBackgroundTransitionWakeLock() {
        runCatching {
            val pm = appContext.getSystemService(Context.POWER_SERVICE) as? PowerManager
            if (pm != null) {
                val wl = transitionWakeLock ?: pm.newWakeLock(
                    PowerManager.PARTIAL_WAKE_LOCK,
                    "yt-rust:bg-next-track",
                ).apply {
                    setReferenceCounted(false)
                    transitionWakeLock = this
                }
                wl.acquire(60_000L)
            }
        }
        runCatching {
            val wm = appContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
            if (wm != null) {
                @Suppress("DEPRECATION")
                val wifiMode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    WifiManager.WIFI_MODE_FULL_LOW_LATENCY
                } else {
                    WifiManager.WIFI_MODE_FULL_HIGH_PERF
                }
                val wl = transitionWifiLock ?: wm.createWifiLock(
                    wifiMode,
                    "yt-rust:bg-wifi-lock",
                ).apply {
                    setReferenceCounted(false)
                    transitionWifiLock = this
                }
                wl.acquire()
            }
        }
    }

    private fun releaseBackgroundTransitionWakeLock() {
        runCatching {
            transitionWakeLock?.let { wl ->
                if (wl.isHeld) wl.release()
            }
        }
        runCatching {
            transitionWifiLock?.let { wl ->
                if (wl.isHeld) wl.release()
            }
        }
    }

    private fun ensureMediaSessionBound() {
        if (mediaControllerFuture != null) return
        runCatching {
            val token = SessionToken(appContext, ComponentName(appContext, PlaybackService::class.java))
            mediaControllerFuture = MediaController.Builder(appContext, token).buildAsync()
        }
    }

    fun toggleBackgroundPlayback() {
        val next = !_state.value.backgroundPlaybackEnabled
        repository.setBackgroundPlaybackEnabled(next)
        _state.update { it.copy(backgroundPlaybackEnabled = next) }
    }

    fun setSleepTimerMinutes(minutes: Int) {
        val clamped = minutes.coerceIn(1, 600)
        val durationMs = clamped * 60_000L
        sleepTimerDeadlineElapsedMs = SystemClock.elapsedRealtime() + durationMs
        exoPlayer.volume = 1.0f
        _state.update { it.copy(sleepTimerEndOfVideo = false) }
        _progressState.update { it.copy(sleepTimerRemainingMs = durationMs) }
        Toast.makeText(appContext, "Sleep timer set for $clamped min", Toast.LENGTH_SHORT).show()
    }

    fun setSleepTimerEndOfVideo() {
        sleepTimerDeadlineElapsedMs = 0L
        releaseBackgroundTransitionWakeLock()
        exoPlayer.volume = 1.0f
        _state.update { it.copy(sleepTimerEndOfVideo = true) }
        _progressState.update { it.copy(sleepTimerRemainingMs = null) }
        Toast.makeText(appContext, "Sleep timer set for end of video", Toast.LENGTH_SHORT).show()
    }

    fun cancelSleepTimer() {
        sleepTimerDeadlineElapsedMs = 0L
        releaseBackgroundTransitionWakeLock()
        exoPlayer.volume = 1.0f
        _state.update { it.copy(sleepTimerEndOfVideo = false) }
        _progressState.update { it.copy(sleepTimerRemainingMs = null) }
    }

    fun shouldEnterPip(requireExpanded: Boolean = true): Boolean {
        val st = _state.value
        return st.activeVideo != null &&
            exoPlayer.isPlaying &&
            !st.audioOnlyMode &&
            (!requireExpanded || st.isExpanded)
    }

    fun pipAspectRatio(): Pair<Int, Int> {
        val size = exoPlayer.videoSize
        val (rawW, rawH) = if (size.width > 0 && size.height > 0) {
            size.width to size.height
        } else {
            val fmt = _state.value.watchData?.videoFormats?.firstOrNull { it.width > 0u && it.height > 0u }
            if (fmt != null) fmt.width.toInt() to fmt.height.toInt() else 16 to 9
        }
        val ratio = rawW.toFloat() / rawH.toFloat()
        return when {
            ratio > 2.35f -> 235 to 100
            ratio < 0.45f -> 45 to 100
            else -> rawW to rawH
        }
    }

    fun togglePlayPause() {
        if (_state.value.watchError != null) {
            retryWatch(preservePosition = _state.value.watchData?.isLive == false)
            return
        }
        if (exoPlayer.isPlaying) {
            exoPlayer.pause()
        } else {
            if (exoPlayer.playbackState == Player.STATE_ENDED) {
                exoPlayer.seekTo(0L)
            }
            exoPlayer.play()
        }
    }

    fun setSeekStepSeconds(seconds: Int) {
        val clamped = seconds.coerceIn(5, 30)
        repository.setSeekStepSeconds(clamped)
        _state.update { it.copy(seekStepSecs = clamped) }
    }

    fun isSponsorCategoryVisibleOnSeekbar(category: AndroidSponsorCategory): Boolean {
        return repository.isSponsorBlockEnabled() &&
            repository.effectiveSponsorAction(category) != "off"
    }

    fun seekTo(positionMs: Long) {
        seekCommitJob?.cancel()
        seekCommitJob = null
        resyncSeekJob?.cancel()
        resyncSeekJob = null
        pendingSeekTargetMs = null
        val durMs = exoPlayer.duration.takeIf { it > 0L && it != C.TIME_UNSET }
            ?: ((_state.value.watchData?.durationSecs ?: 0.0) * 1000.0).toLong().coerceAtLeast(0L)
        val targetMs = if (durMs > 0L) positionMs.coerceIn(0L, durMs) else positionMs.coerceAtLeast(0L)
        val nowElapsed = SystemClock.elapsedRealtime()
        lastSeekAtElapsedMs = nowElapsed
        seekGraceUntilElapsedMs = nowElapsed + 4_500L
        bufferingStartedElapsedMs = 0L
        recentRebuffersElapsed.clear()
        val targetSecs = targetMs / 1000.0
        val insideCut = _state.value.activeCutSegments.firstOrNull {
            it.enabled && targetSecs >= it.startSecs && targetSecs <= it.endSecs
        }
        bypassCutRange = insideCut?.let { it.startSecs to it.endSecs }
        lastCutTargetSecs = -1.0
        restoreAutoCutBoostIfNeeded()
        exoPlayer.seekTo(targetMs)
        _progressState.update { it.copy(positionMs = targetMs) }
    }

    fun seekToLiveEdge() {
        seekCommitJob?.cancel()
        seekCommitJob = null
        resyncSeekJob?.cancel()
        resyncSeekJob = null
        pendingSeekTargetMs = null
        val nowElapsed = SystemClock.elapsedRealtime()
        lastSeekAtElapsedMs = nowElapsed
        seekGraceUntilElapsedMs = nowElapsed + 4_500L
        bufferingStartedElapsedMs = 0L
        recentRebuffersElapsed.clear()
        exoPlayer.seekToDefaultPosition()
        val livePos = exoPlayer.duration.takeIf { it > 0L && it != C.TIME_UNSET } ?: exoPlayer.currentPosition
        _progressState.update { it.copy(positionMs = livePos.coerceAtLeast(0L), isAtLiveEdge = true) }
    }

    fun seekBy(deltaMs: Long) {
        val durMs = exoPlayer.duration.takeIf { it > 0L && it != C.TIME_UNSET }
            ?: ((_state.value.watchData?.durationSecs ?: 0.0) * 1000.0).toLong().coerceAtLeast(0L)
        val base = pendingSeekTargetMs ?: exoPlayer.currentPosition.coerceAtLeast(0L)
        val target = if (durMs > 0L) (base + deltaMs).coerceIn(0L, durMs) else (base + deltaMs).coerceAtLeast(0L)
        val nowElapsed = SystemClock.elapsedRealtime()
        val isRapidRepeat = seekCommitJob?.isActive == true || (nowElapsed - lastSeekAtElapsedMs) < 350L
        lastSeekAtElapsedMs = nowElapsed
        seekGraceUntilElapsedMs = nowElapsed + 4_500L
        bufferingStartedElapsedMs = 0L
        recentRebuffersElapsed.clear()
        if (!isRapidRepeat) {
            seekTo(target)
        } else {
            pendingSeekTargetMs = target
            _progressState.update { it.copy(positionMs = target) }
            seekCommitJob?.cancel()
            seekCommitJob = scope.launch {
                delay(170L)
                val commitTarget = pendingSeekTargetMs ?: return@launch
                pendingSeekTargetMs = null
                seekTo(commitTarget)
            }
        }
    }

    fun setPlaybackSpeed(speed: Float) {
        exoPlayer.playbackParameters = PlaybackParameters(speed)
        _state.update { it.copy(playbackSpeed = speed, isHolding2x = false) }
    }

    fun setHold2x(holding: Boolean) {
        if (_state.value.isHolding2x == holding) return
        _state.update { it.copy(isHolding2x = holding) }
        val targetSpeed = if (holding) 2.0f else _state.value.playbackSpeed
        exoPlayer.playbackParameters = PlaybackParameters(targetSpeed)
    }

    fun setZoomFill(zoom: Boolean) {
        _state.update { it.copy(isZoomFill = zoom) }
    }

    fun loadTranscript() {
        val data = _state.value.watchData ?: return
        if (_state.value.transcriptCues.isNotEmpty() || _state.value.isLoadingTranscript) return
        val fallbackVtt = data.captions.firstOrNull()?.vttUrl
        if (data.transcriptParams == null && fallbackVtt == null) {
            _state.update { it.copy(transcriptError = "Transcript unavailable for this video") }
            return
        }
        scope.launch {
            _state.update { it.copy(isLoadingTranscript = true, transcriptError = null) }
            try {
                val cues = repository.fetchTranscript(data.transcriptParams, fallbackVtt)
                _state.update { it.copy(transcriptCues = cues, isLoadingTranscript = false) }
            } catch (e: Exception) {
                _state.update {
                    it.copy(
                        isLoadingTranscript = false,
                        transcriptError = e.message ?: "Transcript unavailable",
                    )
                }
            }
        }
    }

    fun expand() {
        _state.update { it.copy(isExpanded = true) }
    }

    fun minimize() {
        _state.update { it.copy(isExpanded = false, isFullscreen = false) }
    }

    fun setFullscreen(fullscreen: Boolean) {
        _state.update { it.copy(isFullscreen = fullscreen) }
    }

    fun closePlayer() {
        flushWatchtime(isFinal = true)
        watchtimeHandle = null
        watchJob?.cancel()
        prepareJob?.cancel()
        networkRecoveryJob?.cancel()
        clearQueuedNextMediaItem()
        prefetchedNextWatch = null
        playingBackgroundAudioOnlySource = false
        behindLiveWindowRetriesForVideo = 0
        dislikesJob?.cancel()
        queueLoadJob?.cancel()
        relatedJob?.cancel()
        liveChatJob?.cancel()
        sponsorJob?.cancel()
        silenceCutJob?.cancel()
        aiCutJob?.cancel()
        seekCommitJob?.cancel()
        seekCommitJob = null
        resyncSeekJob?.cancel()
        resyncSeekJob = null
        pendingSeekTargetMs = null
        backHistory.clear()
        sponsorUnskipped.clear()
        sleepTimerDeadlineElapsedMs = 0L
        activeProxyUrls = emptyList()
        scope.launch { repository.cancelIdleProxySessions(emptyList()) }
        releaseBackgroundTransitionWakeLock()
        exoPlayer.volume = 1.0f
        exoPlayer.stop()
        exoPlayer.clearMediaItems()
        mediaControllerFuture?.let { runCatching { MediaController.releaseFuture(it) } }
        mediaControllerFuture = null
        runCatching { appContext.stopService(Intent(appContext, PlaybackService::class.java)) }
        _progressState.value = PlaybackProgressState()
        _state.value = PlayerUiState(
            backgroundPlaybackEnabled = repository.isBackgroundPlaybackEnabled(),
            autoplayEnabled = repository.isAutoplayEnabled(),
            seekStepSecs = repository.getSeekStepSeconds(),
        )
    }

    fun retryWatch(preservePosition: Boolean = false) {
        val active = _state.value.activeVideo ?: return
        val startMs = if (preservePosition) _progressState.value.positionMs else 0L
        openVideoInternal(active, _state.value.queue, _state.value.queueIndex, _state.value.isExpanded, startMs = startMs)
    }

    fun toggleLike() {
        val videoId = _state.value.activeVideo?.id ?: return
        val prevLike = _state.value.isLikedLocal
        val prevDislike = _state.value.isDislikedLocal
        val nextLike = !prevLike
        _state.update {
            it.copy(isLikedLocal = nextLike, isDislikedLocal = if (nextLike) false else prevDislike)
        }
        scope.launch {
            try {
                repository.setLike(videoId, nextLike)
            } catch (e: Exception) {
                _state.update { it.copy(isLikedLocal = prevLike, isDislikedLocal = prevDislike) }
                Toast.makeText(appContext, e.message ?: "Sign in required to like", Toast.LENGTH_SHORT).show()
            }
        }
    }

    fun toggleDislike() {
        val videoId = _state.value.activeVideo?.id ?: return
        val prevLike = _state.value.isLikedLocal
        val prevDislike = _state.value.isDislikedLocal
        val nextDislike = !prevDislike
        _state.update {
            it.copy(isDislikedLocal = nextDislike, isLikedLocal = if (nextDislike) false else prevLike)
        }
        scope.launch {
            try {
                repository.setDislike(videoId, nextDislike)
            } catch (e: Exception) {
                _state.update { it.copy(isLikedLocal = prevLike, isDislikedLocal = prevDislike) }
                Toast.makeText(appContext, e.message ?: "Sign in required to dislike", Toast.LENGTH_SHORT).show()
            }
        }
    }

    fun toggleSubscribe() {
        val chId = _state.value.watchData?.channelId ?: _state.value.activeVideo?.channelId ?: return
        val prev = _state.value.isSubscribedLocal
        val next = !prev
        _state.update { it.copy(isSubscribedLocal = next) }
        scope.launch {
            try {
                repository.setSubscribe(chId, next)
            } catch (e: Exception) {
                _state.update { it.copy(isSubscribedLocal = prev) }
                Toast.makeText(appContext, e.message ?: "Sign in required to subscribe", Toast.LENGTH_SHORT).show()
            }
        }
    }

    fun setNotificationLevel(level: AndroidNotificationLevel) {
        val notifs = _state.value.watchData?.notifications ?: return
        val params = when (level) {
            AndroidNotificationLevel.ALL -> notifs.allParams
            AndroidNotificationLevel.PERSONALIZED -> notifs.personalizedParams
            AndroidNotificationLevel.NONE -> notifs.noneParams
        } ?: return
        val prev = _state.value.notificationLevel
        _state.update { it.copy(notificationLevel = level) }
        scope.launch {
            try {
                repository.modifyChannelNotification(params)
            } catch (e: Exception) {
                _state.update { it.copy(notificationLevel = prev) }
                Toast.makeText(appContext, e.message ?: "Failed to update bell", Toast.LENGTH_SHORT).show()
            }
        }
    }

    fun selectCommentSort(idx: Int) {
        val opt = _state.value.commentSortOptions.getOrNull(idx) ?: return
        _state.update {
            it.copy(
                selectedCommentSortIdx = idx,
                comments = emptyList(),
                commentsNextToken = null,
                expandedReplies = emptyMap(),
            )
        }
        loadComments(opt.token, reset = true)
    }

    fun loadMoreComments() {
        val token = _state.value.commentsNextToken ?: return
        if (_state.value.isLoadingComments) return
        loadComments(token, reset = false)
    }

    fun toggleCommentLike(comment: AndroidCommentItem) {
        val nextLiked = !comment.isLiked
        val params = (if (nextLiked) comment.likeActionParams else comment.unlikeActionParams) ?: return
        _state.update { st ->
            st.copy(
                comments = st.comments.map {
                    if (it.id == comment.id) it.copy(isLiked = nextLiked) else it
                },
            )
        }
        scope.launch {
            try {
                repository.performCommentAction(params)
            } catch (e: Exception) {
                _state.update { st ->
                    st.copy(
                        comments = st.comments.map {
                            if (it.id == comment.id) it.copy(isLiked = !nextLiked) else it
                        },
                    )
                }
                Toast.makeText(appContext, e.message ?: "Sign in required", Toast.LENGTH_SHORT).show()
            }
        }
    }

    fun loadReplies(comment: AndroidCommentItem) {
        val token = comment.repliesToken ?: return
        if (_state.value.loadingReplyIds.contains(comment.id)) return
        _state.update { it.copy(loadingReplyIds = it.loadingReplyIds + comment.id) }
        scope.launch {
            try {
                val page = repository.fetchCommentReplies(token)
                _state.update {
                    it.copy(
                        expandedReplies = it.expandedReplies + (comment.id to page.comments),
                        loadingReplyIds = it.loadingReplyIds - comment.id,
                    )
                }
            } catch (e: Exception) {
                _state.update { it.copy(loadingReplyIds = it.loadingReplyIds - comment.id) }
                Toast.makeText(appContext, e.message ?: "Failed to load replies", Toast.LENGTH_SHORT).show()
            }
        }
    }

    fun postComment(text: String, replyTarget: AndroidCommentItem? = null) {
        val trimmed = text.trim()
        if (trimmed.isEmpty()) return
        scope.launch {
            try {
                if (replyTarget != null) {
                    val rp = replyTarget.replyParams
                        ?: throw IllegalStateException("Reply unavailable")
                    val encoded = replyTarget.encodeMention(trimmed)
                    repository.createCommentReply(encoded, rp)
                    val newReply = AndroidCommentItem(
                        hasReplyMention = encoded != trimmed,
                        authorHandle = null,
                        replyMention = null,
                        id = "local_${System.currentTimeMillis()}",
                        author = "You",
                        avatarUrl = null,
                        publishedText = "Just now",
                        text = trimmed,
                        likesText = "",
                        replyCountText = "",
                        repliesToken = null,
                        replyParams = null,
                        isLiked = false,
                        likeActionParams = null,
                        unlikeActionParams = null,
                        isPinned = false,
                        isHearted = false,
                    )
                    _state.update { st ->
                        val existing = st.expandedReplies[replyTarget.id].orEmpty()
                        st.copy(expandedReplies = st.expandedReplies + (replyTarget.id to (existing + newReply)))
                    }
                } else {
                    val cp = _state.value.commentsCreateParams
                        ?: throw IllegalStateException("Sign in required to comment")
                    repository.createComment(trimmed, cp)
                    val newComment = AndroidCommentItem(
                        hasReplyMention = false,
                        authorHandle = null,
                        replyMention = null,
                        id = "local_${System.currentTimeMillis()}",
                        author = "You",
                        avatarUrl = null,
                        publishedText = "Just now",
                        text = trimmed,
                        likesText = "",
                        replyCountText = "",
                        repliesToken = null,
                        replyParams = null,
                        isLiked = false,
                        likeActionParams = null,
                        unlikeActionParams = null,
                        isPinned = false,
                        isHearted = false,
                    )
                    _state.update { st -> st.copy(comments = listOf(newComment) + st.comments) }
                }
            } catch (e: Exception) {
                Toast.makeText(appContext, e.message ?: "Sign in required to comment", Toast.LENGTH_SHORT).show()
            }
        }
    }

    private fun loadComments(token: String, reset: Boolean) {
        scope.launch {
            _state.update { it.copy(isLoadingComments = true) }
            try {
                val page = repository.fetchComments(token)
                _state.update {
                    it.copy(
                        comments = if (reset) page.comments else it.comments + page.comments,
                        commentEmotes = if (reset) page.customEmojis else mergeCommentEmotes(it.commentEmotes, page.customEmojis),
                        commentsNextToken = page.nextToken,
                        commentsCreateParams = page.createParams ?: it.commentsCreateParams,
                        commentSortOptions = if (page.sortOptions.isNotEmpty()) page.sortOptions else it.commentSortOptions,
                        isLoadingComments = false,
                    )
                }
            } catch (_: Exception) {
                _state.update { it.copy(isLoadingComments = false) }
            }
        }
    }

    private fun segmentFitsDuration(seg: AndroidSponsorSegment, durSecs: Double): Boolean {
        if (seg.videoDuration <= 0.0 || durSecs <= 0.0) return true
        val diff = abs(seg.videoDuration - durSecs)
        return diff <= 12.0 || (diff / durSecs) <= 0.05
    }

    private fun isSegmentUnskipped(seg: AndroidSponsorSegment): Boolean {
        return sponsorUnskipped.any { (s, e) ->
            abs(s - seg.start) < 0.5 && abs(e - seg.end) < 0.5
        }
    }

    private fun performSponsorSkip(seg: AndroidSponsorSegment, fromPosMs: Long, durMs: Long) {
        val rawTargetMs = (seg.end * 1000.0).toLong()
        val targetMs = if (durMs > 1_000L) {
            rawTargetMs.coerceAtMost((durMs - 150L).coerceAtLeast(0L))
        } else {
            rawTargetMs
        }
        seekTo(targetMs)
        if (repository.isSponsorShowUndo()) {
            _state.update {
                it.copy(
                    activeSkipSegment = null,
                    lastSponsorSkip = LastSponsorSkipInfo(
                        segStart = seg.start,
                        segEnd = seg.end,
                        fromPosMs = fromPosMs,
                        category = seg.category,
                        shownAtElapsedMs = SystemClock.elapsedRealtime(),
                    ),
                )
            }
        } else {
            _state.update { it.copy(activeSkipSegment = null) }
            Toast.makeText(
                appContext,
                "Skipped ${seg.category.name.lowercase().replace('_', ' ')}",
                Toast.LENGTH_SHORT,
            ).show()
        }
    }

    fun skipCurrentSponsorSegment() {
        val seg = _state.value.activeSkipSegment ?: return
        lastAutoSkippedKey = "${_state.value.activeVideo?.id}_${seg.start}_${seg.end}"
        performSponsorSkip(
            seg = seg,
            fromPosMs = exoPlayer.currentPosition.coerceAtLeast(0L),
            durMs = _progressState.value.durationMs,
        )
    }

    fun undoLastSponsorSkip() {
        val skip = _state.value.lastSponsorSkip ?: return
        _state.update { it.copy(lastSponsorSkip = null) }
        if (!sponsorUnskipped.any { (s, e) -> abs(s - skip.segStart) < 0.5 && abs(e - skip.segEnd) < 0.5 }) {
            sponsorUnskipped.add(skip.segStart to skip.segEnd)
        }
        lastAutoSkippedKey = null
        seekTo(skip.fromPosMs.coerceAtLeast(0L))
        Toast.makeText(
            appContext,
            "Restored ${skip.category.name.lowercase().replace('_', ' ')}",
            Toast.LENGTH_SHORT,
        ).show()
    }

    private fun launchSponsorAndDeArrow(videoId: String) {
        sponsorJob?.cancel()
        sponsorJob = scope.launch {
            if (repository.isSponsorBlockEnabled()) {
                val segs = repository.fetchSponsorSegments(videoId)
                if (_state.value.activeVideo?.id == videoId) {
                    _state.update { it.copy(sponsorSegments = segs) }
                }
            }
            if (repository.isDeArrowEnabled()) {
                val deArrow = repository.fetchDeArrow(videoId)
                if (_state.value.activeVideo?.id == videoId && deArrow != null) {
                    _state.update { it.copy(deArrowBranding = deArrow) }
                }
            }
        }
        dislikesJob?.cancel()
        dislikesJob = scope.launch {
            val ryd = repository.fetchDislikes(videoId)
            if (ryd != null && _state.value.activeVideo?.id == videoId) {
                _state.update { st ->
                    val curW = st.watchData
                    if (curW?.id == videoId && curW.dislikesText == null) {
                        st.copy(watchData = curW.copy(dislikesText = ryd))
                    } else {
                        st
                    }
                }
            }
        }
    }

    fun openLiveChat() {
        val data = _state.value.watchData ?: return
        val tok = data.liveChatToken ?: return
        _state.update {
            it.copy(
                liveChatOpen = true,
                liveChatError = null,
                isLoadingLiveChat = it.liveChatMessages.isEmpty(),
            )
        }
        if (_state.value.liveChatMessages.isEmpty() || liveChatJob == null || liveChatJob?.isActive != true) {
            startLiveChatPolling(initialContinuation = tok, reset = _state.value.liveChatMessages.isEmpty())
        }
    }

    fun closeLiveChat() {
        liveChatJob?.cancel()
        liveChatJob = null
        _state.update { it.copy(liveChatOpen = false) }
    }

    fun selectLiveChatViewOption(continuation: String) {
        if (continuation.isBlank()) return
        startLiveChatPolling(initialContinuation = continuation, reset = true)
    }

    private fun startLiveChatPolling(initialContinuation: String, reset: Boolean) {
        liveChatJob?.cancel()
        if (reset) {
            _state.update {
                it.copy(
                    liveChatMessages = emptyList(),
                    liveChatNextToken = initialContinuation,
                    liveChatPoll = null,
                    liveChatPinnedMessage = null,
                    isLoadingLiveChat = true,
                    liveChatError = null,
                )
            }
        }
        val videoId = _state.value.activeVideo?.id ?: return
        liveChatJob = scope.launch {
            var token: String? = initialContinuation
            val seenIds = LiveChatSeenIds().apply {
                if (!reset) seed(_state.value.liveChatMessages.map { it.id })
            }
            val pendingReplay = mutableListOf<AndroidLiveChatMessage>()
            var lastReplayPosMs = exoPlayer.currentPosition.coerceAtLeast(0L)
            var nextFetchAtMs = 0L

            while (isActive && _state.value.liveChatOpen && _state.value.activeVideo?.id == videoId) {
                val isLive = _state.value.watchData?.isLive == true
                if (!isLive) {
                    val curPosMs = exoPlayer.currentPosition.coerceAtLeast(0L)
                    if (kotlin.math.abs(curPosMs - lastReplayPosMs) > 8_000L) {
                        // User seeked significantly: restart replay chat cleanly from the new position.
                        pendingReplay.clear()
                        seenIds.clear()
                        token = initialContinuation
                        lastReplayPosMs = curPosMs
                        nextFetchAtMs = 0L
                        _state.update {
                            it.copy(
                                liveChatMessages = emptyList(),
                                liveChatNextToken = initialContinuation,
                                isLoadingLiveChat = true,
                                liveChatError = null,
                            )
                        }
                    } else {
                        lastReplayPosMs = curPosMs
                    }

                    // Drain any buffered replay messages whose timestamp has been reached.
                    if (pendingReplay.isNotEmpty()) {
                        val cutoffMs = curPosMs + 500L
                        var dueCount = 0
                        while (dueCount < pendingReplay.size) {
                            val msgOff = pendingReplay[dueCount].offsetMs?.toLong() ?: 0L
                            if (msgOff <= cutoffMs) dueCount++ else break
                        }
                        if (dueCount > 0) {
                            val dueMsgs = pendingReplay.subList(0, dueCount).toList()
                            pendingReplay.subList(0, dueCount).clear()
                            _state.update { st ->
                                st.copy(
                                    liveChatMessages = appendUniqueChatMessages(st.liveChatMessages, dueMsgs) { it.id },
                                    isLoadingLiveChat = false,
                                )
                            }
                        }
                    }

                    val furthestPendingMs = pendingReplay.lastOrNull()?.offsetMs?.toLong()
                    val bufferLow = furthestPendingMs == null || curPosMs + 8_000L >= furthestPendingMs
                    val nowWallMs = System.currentTimeMillis()
                    val curTok = token

                    if (curTok != null && bufferLow && nowWallMs >= nextFetchAtMs && (exoPlayer.isPlaying || _state.value.liveChatMessages.isEmpty())) {
                        val reqPosMs = curPosMs
                        try {
                            val page = repository.fetchLiveChat(curTok, reqPosMs)
                            val postPosMs = exoPlayer.currentPosition.coerceAtLeast(0L)
                            if (kotlin.math.abs(postPosMs - reqPosMs) > 8_000L) {
                                // Seek happened while request was in flight; discard stale response and resync.
                                continue
                            }
                            val immCutoffMs = postPosMs + 1_500L
                            val dueNow = mutableListOf<AndroidLiveChatMessage>()
                            var addedPending = false
                            for (m in page.messages) {
                                if (!seenIds.add(m.id)) continue
                                val off = m.offsetMs?.toLong()
                                if (off == null || off <= immCutoffMs) {
                                    dueNow += m
                                } else {
                                    pendingReplay += m
                                    addedPending = true
                                }
                            }
                            if (addedPending) {
                                pendingReplay.sortBy { it.offsetMs?.toLong() ?: 0L }
                                if (pendingReplay.size > MAX_LIVE_CHAT_REPLAY_PENDING) {
                                    val dropped = pendingReplay.subList(MAX_LIVE_CHAT_REPLAY_PENDING, pendingReplay.size)
                                    dropped.forEach { seenIds.remove(it.id) }
                                    dropped.clear()
                                }
                            }
                            _state.update { st ->
                                val combined = appendUniqueChatMessages(st.liveChatMessages, dueNow) { it.id }
                                val updatedPoll = when (val pa = page.pollAction) {
                                    is AndroidLiveChatPollAction.Show -> pa.poll
                                    is AndroidLiveChatPollAction.Update -> pa.poll
                                    is AndroidLiveChatPollAction.Close -> null
                                    null -> st.liveChatPoll
                                }
                                st.copy(
                                    liveChatMessages = combined,
                                    liveChatNextToken = page.nextToken,
                                    liveChatSendParams = page.sendParams ?: st.liveChatSendParams,
                                    liveChatRestrictedMessage = page.restrictedMessage,
                                    liveChatEmotes = if (page.emotes.isNotEmpty()) page.emotes else st.liveChatEmotes,
                                    liveChatViewOptions = if (page.viewOptions.isNotEmpty()) page.viewOptions else st.liveChatViewOptions,
                                    liveChatIsReplay = true,
                                    liveChatPoll = updatedPoll,
                                    liveChatPinnedMessage = page.pinnedMessage ?: st.liveChatPinnedMessage,
                                    isLoadingLiveChat = false,
                                    liveChatError = null,
                                )
                            }
                            token = page.nextToken
                            val waitMs = page.pollIntervalMs.toLong().coerceIn(1500L, 4000L)
                            nextFetchAtMs = System.currentTimeMillis() + waitMs
                        } catch (e: Exception) {
                            val msg = e.message ?: "Live chat unavailable"
                            _state.update {
                                it.copy(
                                    isLoadingLiveChat = false,
                                    liveChatError = if (it.liveChatMessages.isEmpty() && pendingReplay.isEmpty()) msg else null,
                                )
                            }
                            nextFetchAtMs = System.currentTimeMillis() + 3_000L
                        }
                    } else if (curTok == null && pendingReplay.isEmpty() && _state.value.isLoadingLiveChat) {
                        _state.update { it.copy(isLoadingLiveChat = false) }
                    }
                    delay(500L)
                } else {
                    val curTok = token ?: break
                    try {
                        val page = repository.fetchLiveChat(curTok, null)
                        val freshMsgs = page.messages.filter { seenIds.add(it.id) }
                        _state.update { st ->
                            val combined = appendUniqueChatMessages(st.liveChatMessages, freshMsgs) { it.id }
                            val updatedPoll = when (val pa = page.pollAction) {
                                is AndroidLiveChatPollAction.Show -> pa.poll
                                is AndroidLiveChatPollAction.Update -> pa.poll
                                is AndroidLiveChatPollAction.Close -> null
                                null -> st.liveChatPoll
                            }
                            st.copy(
                                liveChatMessages = combined,
                                liveChatNextToken = page.nextToken,
                                liveChatSendParams = page.sendParams ?: st.liveChatSendParams,
                                liveChatRestrictedMessage = page.restrictedMessage,
                                liveChatEmotes = if (page.emotes.isNotEmpty()) page.emotes else st.liveChatEmotes,
                                liveChatViewOptions = if (page.viewOptions.isNotEmpty()) page.viewOptions else st.liveChatViewOptions,
                                liveChatIsReplay = page.isReplay,
                                liveChatPoll = updatedPoll,
                                liveChatPinnedMessage = page.pinnedMessage ?: st.liveChatPinnedMessage,
                                isLoadingLiveChat = false,
                                liveChatError = null,
                            )
                        }
                        token = page.nextToken
                        val waitMs = page.pollIntervalMs.toLong().coerceIn(1000L, 4000L)
                        delay(waitMs)
                    } catch (e: Exception) {
                        val msg = e.message ?: "Live chat unavailable"
                        _state.update {
                            it.copy(
                                isLoadingLiveChat = false,
                                liveChatError = if (it.liveChatMessages.isEmpty()) msg else null,
                            )
                        }
                        delay(3000L)
                    }
                }
            }
        }
    }

    fun sendLiveChatMessage(text: String) {
        val st = _state.value
        val params = st.liveChatSendParams ?: return
        val trimmed = text.trim()
        if (trimmed.isEmpty()) return
        scope.launch {
            try {
                repository.sendLiveChatMessage(params, trimmed, st.liveChatEmotes)
            } catch (e: Exception) {
                Toast.makeText(appContext, e.message ?: "Sign in required to chat", Toast.LENGTH_SHORT).show()
            }
        }
    }

    fun voteLiveChatPoll(endpoint: String, payloadJson: String) {
        scope.launch {
            try {
                val action = repository.voteLiveChatPoll(endpoint, payloadJson)
                if (action is AndroidLiveChatPollAction.Update) {
                    _state.update { it.copy(liveChatPoll = action.poll) }
                } else if (action is AndroidLiveChatPollAction.Show) {
                    _state.update { it.copy(liveChatPoll = action.poll) }
                }
            } catch (e: Exception) {
                Toast.makeText(appContext, e.message ?: "Sign in required to vote", Toast.LENGTH_SHORT).show()
            }
        }
    }

    private fun restoreAutoCutBoostIfNeeded() {
        if (isBoostedByAutoCut) {
            isBoostedByAutoCut = false
            exoPlayer.playbackParameters = PlaybackParameters(_state.value.playbackSpeed)
        }
    }

    private suspend fun ensureTranscriptCuesSuspend(): List<AndroidTranscriptCue> {
        val existing = _state.value.transcriptCues
        if (existing.isNotEmpty()) return existing
        val data = _state.value.watchData ?: return emptyList()
        val fallbackVtt = data.captions.firstOrNull()?.vttUrl
        if (data.transcriptParams == null && fallbackVtt == null) return emptyList()
        _state.update { it.copy(isLoadingTranscript = true, transcriptError = null) }
        return try {
            val cues = repository.fetchTranscript(data.transcriptParams, fallbackVtt)
            _state.update { it.copy(transcriptCues = cues, isLoadingTranscript = false) }
            cues
        } catch (e: Exception) {
            _state.update {
                it.copy(
                    isLoadingTranscript = false,
                    transcriptError = e.message ?: "Transcript unavailable",
                )
            }
            emptyList()
        }
    }

    private fun recomputeActiveCutSegments() {
        _state.update { st ->
            val merged = mutableListOf<AndroidCutSegment>()
            if (st.aiCutEnabled) {
                merged.addAll(st.aiCutSegments.filter { it.enabled && it.endSecs > it.startSecs + 0.4 })
            }
            if (st.autoCutEnabled) {
                for (s in st.silenceCutSegments) {
                    if (!s.enabled) continue
                    val overlapsAi = merged.any { a ->
                        a.isAi && s.startSecs < a.endSecs + 0.35 && s.endSecs > a.startSecs - 0.35
                    }
                    if (!overlapsAi) merged.add(s)
                }
            }
            merged.sortBy { it.startSecs }
            st.copy(activeCutSegments = merged)
        }
    }

    fun getDefaultAiCutPreset(): AndroidAiCutPreset =
        repository.getAiCutConfig().preset

    fun hasAiCutConfigured(): Boolean =
        repository.hasAiCutConfigured()

    fun setAutoCutRunMode(mode: String) {
        val norm = when (mode) {
            "queue", "all" -> mode
            else -> "off"
        }
        repository.setAutoCutRunMode(norm)
        _state.update { it.copy(autoCutRunMode = norm) }
        _state.value.watchData?.let { maybeAutoRunCuts(it) }
    }

    fun setAutoRunAiCutEnabled(enabled: Boolean) {
        repository.setAutoRunAiCutEnabled(enabled)
        _state.update { it.copy(autoRunAiCutEnabled = enabled) }
        _state.value.watchData?.let { maybeAutoRunCuts(it) }
    }

    private fun maybeAutoRunCuts(data: AndroidWatchData) {
        if (data.isLive) return
        val st = _state.value
        val inQueue = st.queue.size > 1
        val shouldRun = st.autoCutRunMode == "all" || (st.autoCutRunMode == "queue" && inQueue)
        if (!shouldRun) return
        if (!st.autoCutEnabled) {
            setAutoCutEnabled(true, silentToast = true)
        }
        if (st.autoRunAiCutEnabled && repository.hasAiCutConfigured() &&
            !st.isAnalyzingAiCut && st.aiCutSegments.isEmpty()
        ) {
            runAiCutAnalysis(forceRefresh = false, silentToast = true)
        }
    }

    fun setAutoCutEnabled(enabled: Boolean, silentToast: Boolean = false) {
        val data = _state.value.watchData ?: return
        if (!enabled) {
            silenceCutJob?.cancel()
            restoreAutoCutBoostIfNeeded()
            _state.update { it.copy(autoCutEnabled = false) }
            recomputeActiveCutSegments()
            return
        }
        silenceCutJob?.cancel()
        silenceCutJob = scope.launch {
            val cues = ensureTranscriptCuesSuspend()
            if (cues.isEmpty()) {
                if (!silentToast) {
                    Toast.makeText(appContext, "Transcript unavailable for Auto-Cut", Toast.LENGTH_SHORT).show()
                }
                return@launch
            }
            val durSecs = data.durationSecs.takeIf { it > 1.0 }
                ?: (exoPlayer.duration.coerceAtLeast(0L) / 1000.0)
            val silence = repository.computeSilenceCuts(cues, durSecs)
            _state.update {
                it.copy(
                    silenceCutSegments = silence,
                    autoCutEnabled = true,
                )
            }
            recomputeActiveCutSegments()
            if (!silentToast) {
                val totalSaved = silence.sumOf { s ->
                    if (s.isFadeCut) (s.endSecs - s.startSecs) else (s.endSecs - s.startSecs) * (1.0 - 1.0 / s.boostSpeed.coerceAtLeast(1.1))
                }.roundToInt()
                val msg = if (silence.isEmpty()) {
                    "Auto-Cut ON · No long silences found"
                } else {
                    "Auto-Cut ON · ${silence.size} pauses (~${totalSaved}s saved)"
                }
                Toast.makeText(appContext, msg, Toast.LENGTH_SHORT).show()
            }
        }
    }

    fun toggleAutoCut() {
        setAutoCutEnabled(!_state.value.autoCutEnabled)
    }

    fun runAiCutAnalysis(
        presetOverride: AndroidAiCutPreset? = null,
        forceRefresh: Boolean = false,
        silentToast: Boolean = false,
    ) {
        val data = _state.value.watchData ?: return
        if (!repository.hasAiCutConfigured()) {
            _state.update {
                it.copy(
                    aiCutError = "Add a Gemini or OpenAI-compatible API key in Profile ▸ Settings ▸ AI & Auto-Cut",
                    isAnalyzingAiCut = false,
                )
            }
            return
        }
        aiCutJob?.cancel()
        aiCutJob = scope.launch {
            _state.update { it.copy(isAnalyzingAiCut = true, aiCutError = null) }
            try {
                val cues = ensureTranscriptCuesSuspend()
                if (cues.isEmpty()) {
                    _state.update {
                        it.copy(
                            isAnalyzingAiCut = false,
                            aiCutError = "No transcript/captions available for this video",
                        )
                    }
                    return@launch
                }
                val durSecs = data.durationSecs.takeIf { it > 1.0 }
                    ?: (exoPlayer.duration.coerceAtLeast(0L) / 1000.0)
                val res = repository.analyzeAiCuts(
                    videoId = data.id,
                    videoTitle = data.title,
                    durationSecs = durSecs,
                    cues = cues,
                    presetOverride = presetOverride,
                    forceRefresh = forceRefresh,
                )
                _state.update {
                    it.copy(
                        isAnalyzingAiCut = false,
                        aiCutError = null,
                        aiCutSegments = res.segments,
                        aiCutModelUsed = res.modelUsed,
                        aiCutFromCache = res.fromCache,
                        aiCutEnabled = res.segments.isNotEmpty(),
                    )
                }
                recomputeActiveCutSegments()
                val saved = res.segments.sumOf { (it.endSecs - it.startSecs).coerceAtLeast(0.0) }.roundToInt()
                if (!silentToast || res.segments.isNotEmpty()) {
                    Toast.makeText(
                        appContext,
                        if (res.segments.isEmpty()) {
                            "AI Cut: entire video kept (no cuts needed)"
                        } else {
                            "AI Cut: ${res.segments.size} segments (~${saved}s cut)"
                        },
                        Toast.LENGTH_SHORT,
                    ).show()
                }
            } catch (e: Exception) {
                _state.update {
                    it.copy(
                        isAnalyzingAiCut = false,
                        aiCutError = e.message ?: "AI Cut analysis failed",
                    )
                }
            }
        }
    }

    fun setAiCutEnabled(enabled: Boolean) {
        if (!enabled) {
            _state.update { it.copy(aiCutEnabled = false) }
            recomputeActiveCutSegments()
            return
        }
        if (_state.value.aiCutSegments.isNotEmpty()) {
            _state.update { it.copy(aiCutEnabled = true) }
            recomputeActiveCutSegments()
        } else {
            runAiCutAnalysis()
        }
    }

    fun toggleAiSegmentEnabled(index: Int) {
        _state.update { st ->
            val updated = st.aiCutSegments.mapIndexed { i, seg ->
                if (i == index) seg.copy(enabled = !seg.enabled) else seg
            }
            st.copy(aiCutSegments = updated)
        }
        recomputeActiveCutSegments()
    }

    fun release() {
        flushWatchtime(isFinal = true)
        watchJob?.cancel()
        prepareJob?.cancel()
        networkRecoveryJob?.cancel()
        clearQueuedNextMediaItem()
        prefetchedNextWatch = null
        playingBackgroundAudioOnlySource = false
        dislikesJob?.cancel()
        queueLoadJob?.cancel()
        relatedJob?.cancel()
        progressJob?.cancel()
        liveChatJob?.cancel()
        sponsorJob?.cancel()
        silenceCutJob?.cancel()
        aiCutJob?.cancel()
        resyncSeekJob?.cancel()
        if (networkCallbackRegistered) {
            networkCallbackRegistered = false
            runCatching {
                val cm = appContext.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
                cm?.unregisterNetworkCallback(networkCallback)
            }
        }
        mediaControllerFuture?.let { runCatching { MediaController.releaseFuture(it) } }
        mediaControllerFuture = null
        exoPlayer.release()
    }
}
