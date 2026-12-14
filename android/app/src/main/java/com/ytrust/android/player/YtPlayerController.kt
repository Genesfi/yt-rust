package com.ytrust.android.player

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.widget.Toast
import androidx.annotation.OptIn
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.hls.HlsMediaSource
import androidx.media3.exoplayer.source.MergingMediaSource
import androidx.media3.exoplayer.source.ProgressiveMediaSource
import androidx.media3.exoplayer.source.SingleSampleMediaSource
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import com.ytrust.android.data.YtRepository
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
import uniffi.yt_core_ffi.AndroidCommentItem
import uniffi.yt_core_ffi.AndroidCommentSortOption
import uniffi.yt_core_ffi.AndroidNotificationLevel
import uniffi.yt_core_ffi.AndroidTranscriptCue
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

data class PlayerUiState(
    val activeVideo: AndroidVideoItem? = null,
    val watchData: AndroidWatchData? = null,
    val isLoadingWatch: Boolean = false,
    val watchError: String? = null,
    val isExpanded: Boolean = false,
    val isFullscreen: Boolean = false,
    val isPlaying: Boolean = false,
    val isBuffering: Boolean = false,
    val positionMs: Long = 0L,
    val durationMs: Long = 0L,
    val bufferedPositionMs: Long = 0L,
    val playbackSpeed: Float = 1.0f,
    val isHolding2x: Boolean = false,
    val isZoomFill: Boolean = false,
    val audioOnlyMode: Boolean = false,
    val backgroundPlaybackEnabled: Boolean = true,
    val sleepTimerRemainingMs: Long? = null,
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
    val commentsNextToken: String? = null,
    val commentsCreateParams: String? = null,
    val commentSortOptions: List<AndroidCommentSortOption> = emptyList(),
    val selectedCommentSortIdx: Int = 0,
    val isLoadingComments: Boolean = false,
    val expandedReplies: Map<String, List<AndroidCommentItem>> = emptyMap(),
    val loadingReplyIds: Set<String> = emptySet(),
)

@OptIn(UnstableApi::class)
class YtPlayerController(
    context: Context,
    private val repository: YtRepository,
) {
    private val appContext = context.applicationContext
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    val exoPlayer: ExoPlayer = ExoPlayer.Builder(appContext)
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
        PlayerUiState(backgroundPlaybackEnabled = repository.isBackgroundPlaybackEnabled()),
    )
    val state: StateFlow<PlayerUiState> = _state.asStateFlow()

    private var watchJob: Job? = null
    private var progressJob: Job? = null
    private var mediaControllerFuture: ListenableFuture<MediaController>? = null
    private var sleepTimerDeadlineMs: Long = 0L

    private var watchtimeHandle: AndroidWatchtimeHandle? = null
    private var watchtimeStartedAtMs: Long = 0L
    private var lastReportedPosSecs: Double = 0.0
    private var lastReportWallMs: Long = 0L

    init {
        exoPlayer.addListener(object : Player.Listener {
            override fun onIsPlayingChanged(isPlaying: Boolean) {
                _state.update { it.copy(isPlaying = isPlaying) }
                if (!isPlaying) {
                    flushWatchtime(isFinal = true)
                }
            }

            override fun onPlaybackStateChanged(playbackState: Int) {
                _state.update {
                    it.copy(
                        isBuffering = playbackState == Player.STATE_BUFFERING,
                        durationMs = exoPlayer.duration.coerceAtLeast(0L),
                    )
                }
                if (playbackState == Player.STATE_ENDED) {
                    flushWatchtime(isFinal = true)
                    if (_state.value.sleepTimerEndOfVideo) {
                        exoPlayer.volume = 1.0f
                        _state.update { it.copy(sleepTimerEndOfVideo = false, sleepTimerRemainingMs = null) }
                        Toast.makeText(appContext, "Sleep timer paused at end of video", Toast.LENGTH_SHORT).show()
                    } else {
                        playNextInQueue()
                    }
                }
            }

            override fun onPlayerError(error: PlaybackException) {
                val data = _state.value.watchData
                if (data?.hlsUrl != null && _state.value.selectedQualityId != "auto_hls") {
                    selectQuality("auto_hls")
                } else {
                    _state.update {
                        it.copy(
                            isBuffering = false,
                            watchError = "Playback error: ${error.localizedMessage ?: error.errorCodeName}",
                        )
                    }
                }
            }
        })

        progressJob = scope.launch {
            while (isActive) {
                val active = _state.value.activeVideo
                if (active != null) {
                    val posMs = exoPlayer.currentPosition.coerceAtLeast(0L)
                    val durMs = exoPlayer.duration.coerceAtLeast(
                        ((_state.value.watchData?.durationSecs ?: 0.0) * 1000.0).toLong(),
                    )
                    _state.update {
                        it.copy(
                            positionMs = posMs,
                            durationMs = durMs,
                            bufferedPositionMs = exoPlayer.bufferedPosition.coerceAtLeast(0L),
                        )
                    }
                    if (exoPlayer.isPlaying && watchtimeHandle != null) {
                        val now = System.currentTimeMillis()
                        if (now - lastReportWallMs >= 15_000L) {
                            flushWatchtime(isFinal = false)
                        }
                    }

                    // Sleep timer countdown & smooth 10-second volume fade-out
                    if (sleepTimerDeadlineMs > 0L) {
                        val remaining = sleepTimerDeadlineMs - System.currentTimeMillis()
                        if (remaining <= 0L) {
                            sleepTimerDeadlineMs = 0L
                            exoPlayer.pause()
                            exoPlayer.volume = 1.0f
                            _state.update {
                                it.copy(sleepTimerRemainingMs = null, sleepTimerEndOfVideo = false)
                            }
                            Toast.makeText(appContext, "Sleep timer paused playback", Toast.LENGTH_SHORT).show()
                        } else {
                            if (remaining <= 10_000L) {
                                exoPlayer.volume = (remaining.toFloat() / 10_000f).coerceIn(0.05f, 1.0f)
                            }
                            _state.update { it.copy(sleepTimerRemainingMs = remaining) }
                        }
                    } else if (_state.value.sleepTimerEndOfVideo && durMs > 12_000L && exoPlayer.isPlaying) {
                        val remainingToEnd = durMs - posMs
                        if (remainingToEnd in 1L..10_000L) {
                            exoPlayer.volume = (remainingToEnd.toFloat() / 10_000f).coerceIn(0.05f, 1.0f)
                        }
                    }
                }
                delay(250)
            }
        }
    }

    fun playVideo(video: AndroidVideoItem, expand: Boolean = true, startMs: Long = 0L) {
        val currentQueue = _state.value.queue
        val existingIdx = currentQueue.indexOfFirst { it.id == video.id }
        val (newQueue, newIdx) = if (existingIdx >= 0) {
            currentQueue to existingIdx
        } else {
            (currentQueue + video) to currentQueue.size
        }
        openVideoInternal(video, newQueue, newIdx, expand, startMs)
    }

    fun playList(videos: List<AndroidVideoItem>, startIndex: Int = 0, expand: Boolean = true) {
        if (videos.isEmpty()) return
        val idx = startIndex.coerceIn(0, videos.lastIndex)
        openVideoInternal(videos[idx], videos, idx, expand)
    }

    fun addPlayNext(video: AndroidVideoItem) {
        _state.update { current ->
            val list = current.queue.toMutableList()
            val insertAt = (current.queueIndex + 1).coerceIn(0, list.size)
            list.add(insertAt, video)
            current.copy(queue = list)
        }
    }

    fun playNextInQueue() {
        val current = _state.value
        val nextIdx = current.queueIndex + 1
        if (nextIdx in current.queue.indices) {
            openVideoInternal(current.queue[nextIdx], current.queue, nextIdx, current.isExpanded)
        } else {
            val firstRelated = current.watchData?.related?.firstOrNull() ?: return
            playVideo(firstRelated, expand = current.isExpanded)
        }
    }

    fun playPreviousInQueue() {
        val current = _state.value
        if (exoPlayer.currentPosition > 4000L) {
            exoPlayer.seekTo(0L)
            return
        }
        val prevIdx = current.queueIndex - 1
        if (prevIdx in current.queue.indices) {
            openVideoInternal(current.queue[prevIdx], current.queue, prevIdx, current.isExpanded)
        }
    }

    private fun openVideoInternal(
        video: AndroidVideoItem,
        queue: List<AndroidVideoItem>,
        queueIndex: Int,
        expand: Boolean,
        startMs: Long = 0L,
    ) {
        flushWatchtime(isFinal = true)
        watchtimeHandle = null
        watchJob?.cancel()
        exoPlayer.stop()
        exoPlayer.clearMediaItems()

        _state.update {
            it.copy(
                activeVideo = video,
                watchData = null,
                isLoadingWatch = true,
                watchError = null,
                isExpanded = expand,
                isBuffering = true,
                positionMs = 0L,
                durationMs = 0L,
                bufferedPositionMs = 0L,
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
                commentsNextToken = null,
                commentsCreateParams = null,
                commentSortOptions = emptyList(),
                selectedCommentSortIdx = 0,
                isLoadingComments = false,
                expandedReplies = emptyMap(),
                loadingReplyIds = emptySet(),
            )
        }

        watchJob = scope.launch {
            try {
                val data = repository.fetchWatch(video.id)
                val qualities = buildQualityOptions(data)
                val defaultQuality = pickDefaultQuality(qualities)
                val defaultAudioIdx = data.audioTracks.indexOfFirst { it.isDefault }.coerceAtLeast(0)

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
                    )
                }

                if (defaultQuality != null) {
                    prepareStream(data, defaultQuality, seekToMs = startMs)
                    startWatchtimeTracking(video.id)
                } else {
                    _state.update {
                        it.copy(
                            isBuffering = false,
                            watchError = "No playable stream found for this video",
                        )
                    }
                }

                data.commentsToken?.let { loadComments(it, reset = true) }
            } catch (e: Exception) {
                _state.update {
                    it.copy(
                        isLoadingWatch = false,
                        isBuffering = false,
                        watchError = e.message ?: "Failed to resolve video stream",
                    )
                }
            }
        }
    }

    private fun startWatchtimeTracking(videoId: String) {
        scope.launch {
            val handle = repository.reportPlay(videoId) ?: return@launch
            watchtimeHandle = handle
            watchtimeStartedAtMs = System.currentTimeMillis()
            lastReportWallMs = watchtimeStartedAtMs
            lastReportedPosSecs = 0.0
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

    private fun buildQualityOptions(data: AndroidWatchData): List<QualityOption> {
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
                val codecScore = when (fmt.codecFamily) {
                    "H.264" -> 300
                    "VP9" -> 250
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

    private fun pickDefaultQuality(options: List<QualityOption>): QualityOption? {
        if (options.isEmpty()) return null
        options.firstOrNull { it.isAutoHls }?.let { return it }
        return options.firstOrNull { it.qualityClass <= 1080u } ?: options.first()
    }

    fun selectQuality(qualityId: String) {
        val data = _state.value.watchData ?: return
        val option = _state.value.qualities.firstOrNull { it.id == qualityId } ?: return
        val pos = exoPlayer.currentPosition.coerceAtLeast(0L)
        _state.update { it.copy(selectedQualityId = option.id, watchError = null) }
        prepareStream(data, option, seekToMs = if (data.isLive) 0L else pos)
    }

    fun selectAudioTrack(index: Int) {
        val data = _state.value.watchData ?: return
        if (index !in data.audioTracks.indices) return
        val option = _state.value.qualities.firstOrNull { it.id == _state.value.selectedQualityId }
            ?: _state.value.qualities.firstOrNull()
            ?: return
        val pos = exoPlayer.currentPosition.coerceAtLeast(0L)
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
        val pos = exoPlayer.currentPosition.coerceAtLeast(0L)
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
        // Re-prepare only if no subtitle source was attached yet
        val option = _state.value.qualities.firstOrNull { it.id == _state.value.selectedQualityId }
            ?: _state.value.qualities.firstOrNull()
            ?: return
        if (next) {
            val pos = exoPlayer.currentPosition.coerceAtLeast(0L)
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
        val pos = exoPlayer.currentPosition.coerceAtLeast(0L)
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
        exoPlayer.trackSelectionParameters = exoPlayer.trackSelectionParameters
            .buildUpon()
            .setTrackTypeDisabled(C.TRACK_TYPE_TEXT, !enabled)
            .build()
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

    private fun prepareStream(data: AndroidWatchData, option: QualityOption, seekToMs: Long) {
        val ua = data.userAgent.ifBlank {
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36"
        }
        val httpFactory = DefaultHttpDataSource.Factory()
            .setUserAgent(ua)
            .setAllowCrossProtocolRedirects(true)
            .setConnectTimeoutMs(10_000)
            .setReadTimeoutMs(15_000)

        val st = _state.value
        val activeAudioUrl = data.audioTracks.getOrNull(st.selectedAudioTrackIndex)?.url ?: data.audioUrl
        val hlsUrl = data.hlsUrl
        val artworkUri = st.activeVideo?.thumbnailUrl?.takeIf { it.isNotBlank() }?.let { Uri.parse(it) }
            ?: Uri.parse("https://i.ytimg.com/vi/${data.id}/hqdefault.jpg")
        val mediaMetadata = MediaMetadata.Builder()
            .setTitle(data.title)
            .setArtist(data.channel)
            .setArtworkUri(artworkUri)
            .build()

        fun buildMediaItem(url: String): MediaItem =
            MediaItem.Builder()
                .setUri(Uri.parse(url))
                .setMediaId(data.id)
                .setMediaMetadata(mediaMetadata)
                .build()

        val baseMediaSource = if (st.audioOnlyMode && !activeAudioUrl.isNullOrBlank()) {
            ProgressiveMediaSource.Factory(httpFactory)
                .createMediaSource(buildMediaItem(activeAudioUrl))
        } else if (option.isAutoHls && !hlsUrl.isNullOrBlank()) {
            HlsMediaSource.Factory(httpFactory)
                .setAllowChunklessPreparation(true)
                .createMediaSource(buildMediaItem(hlsUrl))
        } else {
            val fmt = option.format ?: return
            val isHlsFmt = fmt.url.contains(".m3u8") || fmt.url.contains("/manifest/hls")
            if (isHlsFmt) {
                HlsMediaSource.Factory(httpFactory)
                    .setAllowChunklessPreparation(true)
                    .createMediaSource(buildMediaItem(fmt.url))
            } else if (fmt.hasAudio || activeAudioUrl.isNullOrBlank()) {
                ProgressiveMediaSource.Factory(httpFactory)
                    .createMediaSource(buildMediaItem(fmt.url))
            } else {
                val videoSrc = ProgressiveMediaSource.Factory(httpFactory)
                    .createMediaSource(buildMediaItem(fmt.url))
                val audioSrc = ProgressiveMediaSource.Factory(httpFactory)
                    .createMediaSource(MediaItem.fromUri(Uri.parse(activeAudioUrl)))
                MergingMediaSource(videoSrc, audioSrc)
            }
        }

        val subUrl = resolveSubtitleUrl(data)
        val finalSource = if (!subUrl.isNullOrBlank()) {
            val subCfg = MediaItem.SubtitleConfiguration.Builder(Uri.parse(subUrl))
                .setMimeType(MimeTypes.TEXT_VTT)
                .setSelectionFlags(C.SELECTION_FLAG_DEFAULT)
                .build()
            val subSource = SingleSampleMediaSource.Factory(httpFactory)
                .createMediaSource(subCfg, C.TIME_UNSET)
            MergingMediaSource(baseMediaSource, subSource)
        } else {
            baseMediaSource
        }

        exoPlayer.trackSelectionParameters = exoPlayer.trackSelectionParameters
            .buildUpon()
            .setTrackTypeDisabled(C.TRACK_TYPE_VIDEO, st.audioOnlyMode)
            .setTrackTypeDisabled(C.TRACK_TYPE_TEXT, !st.captionsEnabled)
            .build()

        exoPlayer.setMediaSource(finalSource)
        exoPlayer.playbackParameters = PlaybackParameters(
            if (st.isHolding2x) 2.0f else st.playbackSpeed,
        )
        exoPlayer.prepare()
        if (seekToMs > 0L) {
            exoPlayer.seekTo(seekToMs)
        }
        exoPlayer.playWhenReady = true
        ensureMediaSessionBound()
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
        sleepTimerDeadlineMs = System.currentTimeMillis() + durationMs
        exoPlayer.volume = 1.0f
        _state.update {
            it.copy(
                sleepTimerRemainingMs = durationMs,
                sleepTimerEndOfVideo = false,
            )
        }
        Toast.makeText(appContext, "Sleep timer set for $clamped min", Toast.LENGTH_SHORT).show()
    }

    fun setSleepTimerEndOfVideo() {
        sleepTimerDeadlineMs = 0L
        exoPlayer.volume = 1.0f
        _state.update {
            it.copy(
                sleepTimerRemainingMs = null,
                sleepTimerEndOfVideo = true,
            )
        }
        Toast.makeText(appContext, "Sleep timer set for end of video", Toast.LENGTH_SHORT).show()
    }

    fun cancelSleepTimer() {
        sleepTimerDeadlineMs = 0L
        exoPlayer.volume = 1.0f
        _state.update {
            it.copy(
                sleepTimerRemainingMs = null,
                sleepTimerEndOfVideo = false,
            )
        }
    }

    fun shouldEnterPip(): Boolean {
        val st = _state.value
        return st.activeVideo != null && exoPlayer.isPlaying && !st.audioOnlyMode
    }

    fun pipAspectRatio(): Pair<Int, Int> {
        val fmt = _state.value.watchData?.videoFormats?.firstOrNull { it.width > 0u && it.height > 0u }
        return if (fmt != null) {
            val w = fmt.width.toInt()
            val h = fmt.height.toInt()
            val ratio = w.toFloat() / h.toFloat()
            when {
                ratio > 2.35f -> 235 to 100
                ratio < 0.45f -> 45 to 100
                else -> w to h
            }
        } else {
            16 to 9
        }
    }

    fun togglePlayPause() {
        if (exoPlayer.isPlaying) {
            exoPlayer.pause()
        } else {
            if (exoPlayer.playbackState == Player.STATE_ENDED) {
                exoPlayer.seekTo(0L)
            }
            exoPlayer.play()
        }
    }

    fun seekTo(positionMs: Long) {
        exoPlayer.seekTo(positionMs.coerceAtLeast(0L))
        _state.update { it.copy(positionMs = positionMs.coerceAtLeast(0L)) }
    }

    fun seekBy(deltaMs: Long) {
        val target = (exoPlayer.currentPosition + deltaMs).coerceIn(0L, exoPlayer.duration.coerceAtLeast(0L))
        seekTo(target)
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
        sleepTimerDeadlineMs = 0L
        exoPlayer.volume = 1.0f
        exoPlayer.stop()
        exoPlayer.clearMediaItems()
        _state.value = PlayerUiState(
            backgroundPlaybackEnabled = repository.isBackgroundPlaybackEnabled(),
        )
    }

    fun retryWatch() {
        val active = _state.value.activeVideo ?: return
        openVideoInternal(active, _state.value.queue, _state.value.queueIndex, _state.value.isExpanded)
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
                    repository.createCommentReply(trimmed, rp)
                    val newReply = AndroidCommentItem(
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

    fun release() {
        flushWatchtime(isFinal = true)
        watchJob?.cancel()
        progressJob?.cancel()
        mediaControllerFuture?.let { runCatching { MediaController.releaseFuture(it) } }
        mediaControllerFuture = null
        exoPlayer.release()
    }
}
