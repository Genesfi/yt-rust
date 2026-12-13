package com.ytrust.android.player

import android.content.Context
import android.net.Uri
import androidx.annotation.OptIn
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.hls.HlsMediaSource
import androidx.media3.exoplayer.source.MergingMediaSource
import androidx.media3.exoplayer.source.ProgressiveMediaSource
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
import uniffi.yt_core_ffi.AndroidVideoFormat
import uniffi.yt_core_ffi.AndroidVideoItem
import uniffi.yt_core_ffi.AndroidWatchData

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
    val qualities: List<QualityOption> = emptyList(),
    val selectedQualityId: String = "auto",
    val queue: List<AndroidVideoItem> = emptyList(),
    val queueIndex: Int = -1,
    val isLikedLocal: Boolean = false,
    val isDislikedLocal: Boolean = false,
    val isSubscribedLocal: Boolean = false,
    val comments: List<AndroidCommentItem> = emptyList(),
    val commentsNextToken: String? = null,
    val isLoadingComments: Boolean = false,
)

@OptIn(UnstableApi::class)
class YtPlayerController(
    context: Context,
    private val repository: YtRepository,
) {
    private val appContext = context.applicationContext
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    val exoPlayer: ExoPlayer = ExoPlayer.Builder(appContext).build()

    private val _state = MutableStateFlow(PlayerUiState())
    val state: StateFlow<PlayerUiState> = _state.asStateFlow()

    private var watchJob: Job? = null
    private var progressJob: Job? = null

    init {
        exoPlayer.addListener(object : Player.Listener {
            override fun onIsPlayingChanged(isPlaying: Boolean) {
                _state.update { it.copy(isPlaying = isPlaying) }
            }

            override fun onPlaybackStateChanged(playbackState: Int) {
                _state.update {
                    it.copy(
                        isBuffering = playbackState == Player.STATE_BUFFERING,
                        durationMs = exoPlayer.duration.coerceAtLeast(0L),
                    )
                }
                if (playbackState == Player.STATE_ENDED) {
                    playNextInQueue()
                }
            }

            override fun onPlayerError(error: PlaybackException) {
                // Fallback to HLS master if a specific adaptive stream fails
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
                if (_state.value.activeVideo != null) {
                    _state.update {
                        it.copy(
                            positionMs = exoPlayer.currentPosition.coerceAtLeast(0L),
                            durationMs = exoPlayer.duration.coerceAtLeast(
                                ((it.watchData?.durationSecs ?: 0.0) * 1000.0).toLong(),
                            ),
                            bufferedPositionMs = exoPlayer.bufferedPosition.coerceAtLeast(0L),
                        )
                    }
                }
                delay(400)
            }
        }
    }

    fun playVideo(video: AndroidVideoItem, expand: Boolean = true) {
        val currentQueue = _state.value.queue
        val existingIdx = currentQueue.indexOfFirst { it.id == video.id }
        val (newQueue, newIdx) = if (existingIdx >= 0) {
            currentQueue to existingIdx
        } else {
            (currentQueue + video) to currentQueue.size
        }
        openVideoInternal(video, newQueue, newIdx, expand)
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
    ) {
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
                qualities = emptyList(),
                queue = queue,
                queueIndex = queueIndex,
                comments = emptyList(),
                commentsNextToken = null,
                isLoadingComments = false,
            )
        }

        watchJob = scope.launch {
            try {
                val data = repository.fetchWatch(video.id)
                val qualities = buildQualityOptions(data)
                val defaultQuality = pickDefaultQuality(qualities)

                _state.update {
                    it.copy(
                        watchData = data,
                        isLoadingWatch = false,
                        watchError = null,
                        qualities = qualities,
                        selectedQualityId = defaultQuality?.id ?: "auto",
                        isLikedLocal = data.isLiked,
                        isDislikedLocal = data.isDisliked,
                        isSubscribedLocal = data.isSubscribed,
                        commentsNextToken = data.commentsToken,
                    )
                }

                if (defaultQuality != null) {
                    prepareStream(data, defaultQuality, seekToMs = 0L)
                } else {
                    _state.update {
                        it.copy(
                            isBuffering = false,
                            watchError = "No playable stream found for this video",
                        )
                    }
                }

                // Preload initial comments lazily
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

        // Deduplicate formats by (qualityClass, fps > 45) preferring H.264/VP9 for smooth Android HW decode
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
        // Prefer Auto HLS when available (fast start & adaptive), otherwise best <= 1080p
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

    private fun prepareStream(data: AndroidWatchData, option: QualityOption, seekToMs: Long) {
        val ua = data.userAgent.ifBlank {
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36"
        }
        val httpFactory = DefaultHttpDataSource.Factory()
            .setUserAgent(ua)
            .setAllowCrossProtocolRedirects(true)
            .setConnectTimeoutMs(10_000)
            .setReadTimeoutMs(15_000)

        val mediaSource = if (option.isAutoHls && !data.hlsUrl.isNullOrBlank()) {
            HlsMediaSource.Factory(httpFactory)
                .setAllowChunklessPreparation(true)
                .createMediaSource(MediaItem.fromUri(Uri.parse(data.hlsUrl)))
        } else {
            val fmt = option.format ?: return
            val isHlsFmt = fmt.url.contains(".m3u8") || fmt.url.contains("/manifest/hls")
            if (isHlsFmt) {
                HlsMediaSource.Factory(httpFactory)
                    .setAllowChunklessPreparation(true)
                    .createMediaSource(MediaItem.fromUri(Uri.parse(fmt.url)))
            } else if (fmt.hasAudio || data.audioUrl.isNullOrBlank()) {
                ProgressiveMediaSource.Factory(httpFactory)
                    .createMediaSource(MediaItem.fromUri(Uri.parse(fmt.url)))
            } else {
                val videoSrc = ProgressiveMediaSource.Factory(httpFactory)
                    .createMediaSource(MediaItem.fromUri(Uri.parse(fmt.url)))
                val audioSrc = ProgressiveMediaSource.Factory(httpFactory)
                    .createMediaSource(MediaItem.fromUri(Uri.parse(data.audioUrl)))
                MergingMediaSource(videoSrc, audioSrc)
            }
        }

        exoPlayer.setMediaSource(mediaSource)
        exoPlayer.playbackParameters = PlaybackParameters(_state.value.playbackSpeed)
        exoPlayer.prepare()
        if (seekToMs > 0L) {
            exoPlayer.seekTo(seekToMs)
        }
        exoPlayer.playWhenReady = true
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
        _state.update { it.copy(playbackSpeed = speed) }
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
        watchJob?.cancel()
        exoPlayer.stop()
        exoPlayer.clearMediaItems()
        _state.value = PlayerUiState()
    }

    fun retryWatch() {
        val active = _state.value.activeVideo ?: return
        openVideoInternal(active, _state.value.queue, _state.value.queueIndex, _state.value.isExpanded)
    }

    fun toggleLikeLocal() {
        _state.update {
            val next = !it.isLikedLocal
            it.copy(isLikedLocal = next, isDislikedLocal = if (next) false else it.isDislikedLocal)
        }
    }

    fun toggleDislikeLocal() {
        _state.update {
            val next = !it.isDislikedLocal
            it.copy(isDislikedLocal = next, isLikedLocal = if (next) false else it.isLikedLocal)
        }
    }

    fun toggleSubscribeLocal() {
        _state.update { it.copy(isSubscribedLocal = !it.isSubscribedLocal) }
    }

    fun loadMoreComments() {
        val token = _state.value.commentsNextToken ?: return
        if (_state.value.isLoadingComments) return
        loadComments(token, reset = false)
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
                        isLoadingComments = false,
                    )
                }
            } catch (_: Exception) {
                _state.update { it.copy(isLoadingComments = false) }
            }
        }
    }

    fun release() {
        watchJob?.cancel()
        progressJob?.cancel()
        exoPlayer.release()
    }
}
