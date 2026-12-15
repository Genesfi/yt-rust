package com.ytrust.android.ui.screens.shorts

import android.content.Context
import android.net.Uri
import android.os.SystemClock
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.annotation.OptIn
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.VerticalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Comment
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.automirrored.filled.VolumeOff
import androidx.compose.material.icons.automirrored.filled.VolumeUp
import androidx.compose.material.icons.filled.BookmarkBorder
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.FastForward
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.MoreHoriz
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.Subscriptions
import androidx.compose.material.icons.filled.ThumbUp
import androidx.compose.material.icons.filled.ThumbDown
import androidx.compose.material.icons.filled.Whatshot
import androidx.compose.material.icons.outlined.ChatBubbleOutline
import androidx.compose.material.icons.outlined.FavoriteBorder
import androidx.compose.material.icons.outlined.ThumbDown
import androidx.compose.material.icons.outlined.ThumbUp
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.viewModelScope
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.hls.HlsMediaSource
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.source.MediaSource
import androidx.media3.exoplayer.source.MergingMediaSource
import androidx.media3.exoplayer.source.ProgressiveMediaSource
import androidx.media3.ui.AspectRatioFrameLayout
import androidx.media3.ui.PlayerView
import coil3.compose.AsyncImage
import com.ytrust.android.data.AppNetwork
import com.ytrust.android.data.YtRepository
import com.ytrust.android.diag.AndroidDiagnostics
import com.ytrust.android.ui.components.ChannelAvatar
import com.ytrust.android.ui.theme.YtTheme
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import uniffi.yt_core_ffi.AndroidCommentItem
import uniffi.yt_core_ffi.AndroidShortsFeedMode
import uniffi.yt_core_ffi.AndroidVideoItem
import uniffi.yt_core_ffi.AndroidWatchData

data class ShortsUiState(
    val mode: AndroidShortsFeedMode = AndroidShortsFeedMode.RECOMMENDED,
    val items: List<AndroidVideoItem> = emptyList(),
    val continuation: String? = null,
    val isLoadingFeed: Boolean = false,
    val isLoadingMore: Boolean = false,
    val feedError: String? = null,
    val isSeeded: Boolean = false,
    val activePageIndex: Int = 0,
    val watchCache: Map<String, AndroidWatchData> = emptyMap(),
    val loadingWatchIds: Set<String> = emptySet(),
    val watchErrors: Map<String, String> = emptyMap(),
    val likedOverrides: Map<String, Boolean> = emptyMap(),
    val dislikedOverrides: Map<String, Boolean> = emptyMap(),
    val subscribedOverrides: Map<String, Boolean> = emptyMap(),
    // Comments panel state
    val commentsSheetVideoId: String? = null,
    val comments: List<AndroidCommentItem> = emptyList(),
    val commentsNextToken: String? = null,
    val commentsCreateParams: String? = null,
    val isLoadingComments: Boolean = false,
    val commentsError: String? = null,
    val expandedReplies: Map<String, List<AndroidCommentItem>> = emptyMap(),
    val loadingReplyIds: Set<String> = emptySet(),
)

class ShortsViewModel(
    private val repository: YtRepository,
) : ViewModel() {

    private val _state = MutableStateFlow(ShortsUiState())
    val state: StateFlow<ShortsUiState> = _state.asStateFlow()

    private var feedSequenceNonce = 0

    init {
        loadFeed(AndroidShortsFeedMode.RECOMMENDED)
    }

    fun switchMode(mode: AndroidShortsFeedMode) {
        if (_state.value.mode == mode && !_state.value.isSeeded && _state.value.items.isNotEmpty()) return
        loadFeed(mode)
    }

    fun openSeededShort(item: AndroidVideoItem) {
        feedSequenceNonce++
        val nonce = feedSequenceNonce
        _state.update {
            it.copy(
                items = listOf(item),
                continuation = null,
                isLoadingFeed = false,
                isLoadingMore = true,
                feedError = null,
                isSeeded = true,
                activePageIndex = 0,
                commentsSheetVideoId = null,
            )
        }
        prefetchAround(0)
        viewModelScope.launch {
            try {
                val page = repository.fetchShortsSequence(seedVideoId = item.id, continuation = null)
                if (nonce != feedSequenceNonce) return@launch
                val merged = (listOf(item) + page.items.filter { it.id != item.id })
                _state.update {
                    it.copy(
                        items = merged,
                        continuation = page.continuation,
                        isLoadingMore = false,
                    )
                }
                prefetchAround(0)
            } catch (e: Exception) {
                if (nonce != feedSequenceNonce) return@launch
                _state.update {
                    it.copy(
                        isLoadingMore = false,
                        feedError = null, // Keep the seeded Short playable even if continuation fails
                    )
                }
            }
        }
    }

    fun loadFeed(mode: AndroidShortsFeedMode = _state.value.mode) {
        feedSequenceNonce++
        val nonce = feedSequenceNonce
        _state.update {
            it.copy(
                mode = mode,
                items = emptyList(),
                continuation = null,
                isLoadingFeed = true,
                isLoadingMore = false,
                feedError = null,
                isSeeded = false,
                activePageIndex = 0,
                commentsSheetVideoId = null,
            )
        }
        viewModelScope.launch {
            try {
                val page = repository.fetchShortsFeed(mode)
                if (nonce != feedSequenceNonce) return@launch
                _state.update {
                    it.copy(
                        items = page.items,
                        continuation = page.continuation,
                        isLoadingFeed = false,
                        feedError = if (page.items.isEmpty()) "No Shorts available right now" else null,
                    )
                }
                if (page.items.isNotEmpty()) {
                    prefetchAround(0)
                }
            } catch (e: Exception) {
                if (nonce != feedSequenceNonce) return@launch
                _state.update {
                    it.copy(
                        isLoadingFeed = false,
                        feedError = e.message ?: "Failed to load Shorts",
                    )
                }
            }
        }
    }

    fun maybeLoadMore(currentIndex: Int) {
        val st = _state.value
        if (st.isLoadingFeed || st.isLoadingMore) return
        if (st.items.isEmpty() || currentIndex < (st.items.size - 3).coerceAtLeast(0)) return
        val cont = st.continuation ?: return
        val nonce = feedSequenceNonce

        _state.update { it.copy(isLoadingMore = true) }
        viewModelScope.launch {
            try {
                val page = repository.fetchShortsSequence(seedVideoId = null, continuation = cont)
                if (nonce != feedSequenceNonce) return@launch
                val existingIds = _state.value.items.mapTo(HashSet()) { it.id }
                val fresh = page.items.filter { existingIds.add(it.id) }
                _state.update {
                    it.copy(
                        items = it.items + fresh,
                        continuation = page.continuation,
                        isLoadingMore = false,
                    )
                }
            } catch (_: Exception) {
                if (nonce == feedSequenceNonce) {
                    _state.update { it.copy(isLoadingMore = false) }
                }
            }
        }
    }

    fun prefetchAround(index: Int) {
        val items = _state.value.items
        if (items.isEmpty()) return
        val keepWindow = ((index - 3).coerceAtLeast(0)..(index + 4).coerceAtMost(items.lastIndex))
            .mapTo(HashSet()) { items[it].id }
        _state.update { st ->
            val prunedCache = if (st.watchCache.size > 12) {
                st.watchCache.filterKeys { it in keepWindow }
            } else {
                st.watchCache
            }
            st.copy(
                activePageIndex = index,
                watchCache = prunedCache,
            )
        }
        for (offset in 0..2) {
            val targetIdx = index + offset
            if (targetIdx in items.indices) {
                ensureWatchLoaded(items[targetIdx].id)
            }
        }
    }

    fun ensureWatchLoaded(videoId: String, forceRetry: Boolean = false) {
        val st = _state.value
        if (!forceRetry && (st.watchCache.containsKey(videoId) || st.loadingWatchIds.contains(videoId))) {
            return
        }
        _state.update {
            it.copy(
                loadingWatchIds = it.loadingWatchIds + videoId,
                watchErrors = it.watchErrors - videoId,
            )
        }
        viewModelScope.launch {
            try {
                val watch = repository.fetchWatch(videoId)
                _state.update {
                    it.copy(
                        watchCache = it.watchCache + (videoId to watch),
                        loadingWatchIds = it.loadingWatchIds - videoId,
                        watchErrors = it.watchErrors - videoId,
                    )
                }
            } catch (e: Exception) {
                _state.update {
                    it.copy(
                        loadingWatchIds = it.loadingWatchIds - videoId,
                        watchErrors = it.watchErrors + (videoId to (e.message ?: "Failed to load Short")),
                    )
                }
            }
        }
    }

    fun toggleLike(videoId: String) {
        val watch = _state.value.watchCache[videoId]
        val prevLike = _state.value.likedOverrides[videoId] ?: watch?.isLiked ?: false
        val prevDislike = _state.value.dislikedOverrides[videoId] ?: watch?.isDisliked ?: false
        val nextLike = !prevLike
        _state.update {
            it.copy(
                likedOverrides = it.likedOverrides + (videoId to nextLike),
                dislikedOverrides = if (nextLike) it.dislikedOverrides + (videoId to false) else it.dislikedOverrides,
            )
        }
        viewModelScope.launch {
            try {
                repository.setLike(videoId, nextLike)
            } catch (_: Exception) {
                _state.update {
                    it.copy(
                        likedOverrides = it.likedOverrides + (videoId to prevLike),
                        dislikedOverrides = it.dislikedOverrides + (videoId to prevDislike),
                    )
                }
            }
        }
    }

    fun toggleDislike(videoId: String) {
        val watch = _state.value.watchCache[videoId]
        val prevLike = _state.value.likedOverrides[videoId] ?: watch?.isLiked ?: false
        val prevDislike = _state.value.dislikedOverrides[videoId] ?: watch?.isDisliked ?: false
        val nextDislike = !prevDislike
        _state.update {
            it.copy(
                dislikedOverrides = it.dislikedOverrides + (videoId to nextDislike),
                likedOverrides = if (nextDislike) it.likedOverrides + (videoId to false) else it.likedOverrides,
            )
        }
        viewModelScope.launch {
            try {
                repository.setDislike(videoId, nextDislike)
            } catch (_: Exception) {
                _state.update {
                    it.copy(
                        likedOverrides = it.likedOverrides + (videoId to prevLike),
                        dislikedOverrides = it.dislikedOverrides + (videoId to prevDislike),
                    )
                }
            }
        }
    }

    fun toggleSubscribe(channelId: String) {
        val watch = _state.value.watchCache.values.firstOrNull { it.channelId == channelId }
        val prev = _state.value.subscribedOverrides[channelId] ?: watch?.isSubscribed ?: false
        val next = !prev
        _state.update { it.copy(subscribedOverrides = it.subscribedOverrides + (channelId to next)) }
        viewModelScope.launch {
            try {
                repository.setSubscribe(channelId, next)
            } catch (_: Exception) {
                _state.update { it.copy(subscribedOverrides = it.subscribedOverrides + (channelId to prev)) }
            }
        }
    }

    fun openComments(videoId: String) {
        val token = _state.value.watchCache[videoId]?.commentsToken
        _state.update {
            it.copy(
                commentsSheetVideoId = videoId,
                comments = emptyList(),
                commentsNextToken = token,
                commentsCreateParams = null,
                expandedReplies = emptyMap(),
                loadingReplyIds = emptySet(),
                isLoadingComments = token != null,
                commentsError = if (token == null) "Comments are not available for this Short" else null,
            )
        }
        if (token != null) {
            loadCommentsPage(token, reset = true)
        }
    }

    fun loadMoreComments() {
        val tok = _state.value.commentsNextToken ?: return
        if (_state.value.isLoadingComments) return
        loadCommentsPage(tok, reset = false)
    }

    private fun loadCommentsPage(token: String, reset: Boolean) {
        _state.update { it.copy(isLoadingComments = true, commentsError = null) }
        viewModelScope.launch {
            try {
                val page = repository.fetchComments(token)
                _state.update {
                    it.copy(
                        comments = if (reset) page.comments else it.comments + page.comments,
                        commentsNextToken = page.nextToken,
                        commentsCreateParams = page.createParams ?: it.commentsCreateParams,
                        isLoadingComments = false,
                    )
                }
            } catch (e: Exception) {
                _state.update {
                    it.copy(
                        isLoadingComments = false,
                        commentsError = e.message ?: "Failed to load comments",
                    )
                }
            }
        }
    }

    fun toggleCommentLike(comment: AndroidCommentItem) {
        val params = if (comment.isLiked) comment.unlikeActionParams else comment.likeActionParams
        if (params == null) return
        viewModelScope.launch {
            runCatching { repository.performCommentAction(params) }
                .onSuccess {
                    _state.update { st ->
                        st.copy(
                            comments = st.comments.map { c ->
                                if (c.id == comment.id) c.copy(isLiked = !c.isLiked) else c
                            },
                        )
                    }
                }
        }
    }

    fun loadCommentReplies(comment: AndroidCommentItem) {
        val tok = comment.repliesToken ?: return
        if (_state.value.loadingReplyIds.contains(comment.id)) return
        viewModelScope.launch {
            _state.update { it.copy(loadingReplyIds = it.loadingReplyIds + comment.id) }
            runCatching { repository.fetchCommentReplies(tok) }
                .onSuccess { page ->
                    _state.update { st ->
                        val prev = st.expandedReplies[comment.id].orEmpty()
                        st.copy(
                            expandedReplies = st.expandedReplies + (comment.id to (prev + page.comments)),
                            loadingReplyIds = st.loadingReplyIds - comment.id,
                        )
                    }
                }
                .onFailure {
                    _state.update { it.copy(loadingReplyIds = it.loadingReplyIds - comment.id) }
                }
        }
    }

    fun postComment(text: String, replyTo: AndroidCommentItem? = null) {
        val trimmed = text.trim()
        if (trimmed.isEmpty()) return
        val replyParams = replyTo?.replyParams
        val createParams = _state.value.commentsCreateParams
        viewModelScope.launch {
            try {
                if (replyTo != null && replyParams != null) {
                    repository.createCommentReply(trimmed, replyParams)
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
                        val prev = st.expandedReplies[replyTo.id].orEmpty()
                        st.copy(expandedReplies = st.expandedReplies + (replyTo.id to (prev + newReply)))
                    }
                } else if (createParams != null) {
                    repository.createComment(trimmed, createParams)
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
                    _state.update { st ->
                        st.copy(comments = listOf(newComment) + st.comments)
                    }
                }
            } catch (_: Exception) {
            }
        }
    }

    fun closeComments() {
        _state.update {
            it.copy(
                commentsSheetVideoId = null,
                comments = emptyList(),
                commentsNextToken = null,
                commentsCreateParams = null,
                expandedReplies = emptyMap(),
                loadingReplyIds = emptySet(),
            )
        }
    }

    fun reportPlaybackError(msg: String) {
        AndroidDiagnostics.recordPlaybackError(repository, msg)
    }

    fun getPreferredMaxQuality(): Int =
        repository.getPreferredMaxQuality().coerceIn(360, 1080)

    fun reloadWatchWithFallback(videoId: String) {
        if (_state.value.loadingWatchIds.contains(videoId)) return
        _state.update {
            it.copy(
                loadingWatchIds = it.loadingWatchIds + videoId,
                watchErrors = it.watchErrors - videoId,
            )
        }
        viewModelScope.launch {
            try {
                val watch = repository.fetchWatch(videoId, forceFallback = true)
                _state.update {
                    it.copy(
                        watchCache = it.watchCache + (videoId to watch),
                        loadingWatchIds = it.loadingWatchIds - videoId,
                        watchErrors = it.watchErrors - videoId,
                    )
                }
            } catch (e: Exception) {
                _state.update {
                    it.copy(
                        loadingWatchIds = it.loadingWatchIds - videoId,
                        watchErrors = it.watchErrors + (videoId to (e.message ?: "Failed to reload Short")),
                    )
                }
            }
        }
    }

    companion object {
        fun factory(repository: YtRepository): ViewModelProvider.Factory =
            object : ViewModelProvider.Factory {
                @Suppress("UNCHECKED_CAST")
                override fun <T : ViewModel> create(modelClass: Class<T>): T {
                    return ShortsViewModel(repository) as T
                }
            }
    }
}

@OptIn(UnstableApi::class)
@Composable
fun ShortsScreen(
    viewModel: ShortsViewModel,
    onOpenChannel: (String) -> Unit,
    onShareShort: (String, String) -> Unit,
    onOpenSignIn: () -> Unit,
    onSaveShort: (String) -> Unit = {},
    onSearchClick: () -> Unit = {},
    onBackClick: () -> Unit = {},
    isTabActive: Boolean = true,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val state by viewModel.state.collectAsState()

    val exoPlayer = remember {
        val loadControl = DefaultLoadControl.Builder()
            .setBufferDurationsMs(8_000, 30_000, 450, 1_200)
            .setPrioritizeTimeOverSizeThresholds(true)
            .build()
        val cacheFactory = DefaultMediaSourceFactory(
            AppNetwork.buildCachedDataSourceFactory(
                context = context,
                userAgent = "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36",
                useCache = true,
            ),
        )
        val audioAttrs = AudioAttributes.Builder()
            .setUsage(C.USAGE_MEDIA)
            .setContentType(C.AUDIO_CONTENT_TYPE_MOVIE)
            .build()
        ExoPlayer.Builder(context)
            .setLoadControl(loadControl)
            .setMediaSourceFactory(cacheFactory)
            .setAudioAttributes(audioAttrs, true)
            .setHandleAudioBecomingNoisy(true)
            .setWakeMode(C.WAKE_MODE_NETWORK)
            .build()
            .apply {
                repeatMode = Player.REPEAT_MODE_ONE
                playWhenReady = true
            }
    }

    var isPlaying by remember { mutableStateOf(true) }
    var isShortBuffering by remember { mutableStateOf(false) }
    var userPaused by remember { mutableStateOf(false) }
    var isMuted by remember { mutableStateOf(false) }
    var firstFrameRendered by remember { mutableStateOf(false) }
    var positionMs by remember { mutableLongStateOf(0L) }
    var durationMs by remember { mutableLongStateOf(0L) }
    var isHolding2x by remember { mutableStateOf(false) }
    var showTapHud by remember { mutableStateOf(false) }
    var tapHudPlaying by remember { mutableStateOf(true) }
    var attachedVideoId by remember { mutableStateOf<String?>(null) }
    var attachedQualityCap by remember { mutableIntStateOf(viewModel.getPreferredMaxQuality()) }
    var activeMaxHeightCap by remember { mutableIntStateOf(viewModel.getPreferredMaxQuality()) }
    var bufferingStartedElapsedMs by remember { mutableLongStateOf(0L) }
    var retriedFallbackVideoId by remember { mutableStateOf<String?>(null) }
    val recentRebuffersElapsed = remember { ArrayDeque<Long>() }
    var showOverflowMenu by remember { mutableStateOf(false) }
    val density = LocalDensity.current
    val isImeOpen = WindowInsets.ime.getBottom(density) > 0
    val isCommentsOpen = state.commentsSheetVideoId != null

    DisposableEffect(exoPlayer) {
        val listener = object : Player.Listener {
            override fun onIsPlayingChanged(playing: Boolean) {
                isPlaying = playing
            }

            override fun onPlaybackStateChanged(playbackState: Int) {
                val buf = playbackState == Player.STATE_BUFFERING
                isShortBuffering = buf
                val now = SystemClock.elapsedRealtime()
                if (buf) {
                    if (bufferingStartedElapsedMs == 0L) bufferingStartedElapsedMs = now
                    if (firstFrameRendered) {
                        recentRebuffersElapsed.addLast(now)
                        while (recentRebuffersElapsed.isNotEmpty() && now - recentRebuffersElapsed.first() > 18_000L) {
                            recentRebuffersElapsed.removeFirst()
                        }
                    }
                } else {
                    bufferingStartedElapsedMs = 0L
                }
            }

            override fun onRenderedFirstFrame() {
                firstFrameRendered = true
            }

            override fun onPlayerError(error: PlaybackException) {
                val curId = attachedVideoId
                if (curId != null && retriedFallbackVideoId != curId) {
                    retriedFallbackVideoId = curId
                    activeMaxHeightCap = activeMaxHeightCap.coerceAtMost(720)
                    viewModel.reloadWatchWithFallback(curId)
                } else {
                    val msg = error.message?.take(80) ?: "Short playback error"
                    viewModel.reportPlaybackError(msg)
                    Toast.makeText(context, msg, Toast.LENGTH_SHORT).show()
                }
            }
        }
        exoPlayer.addListener(listener)
        onDispose {
            exoPlayer.removeListener(listener)
            exoPlayer.release()
        }
    }

    DisposableEffect(lifecycleOwner, exoPlayer, isTabActive) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_PAUSE || event == Lifecycle.Event.ON_STOP) {
                exoPlayer.pause()
            } else if (event == Lifecycle.Event.ON_RESUME && isTabActive && !userPaused) {
                exoPlayer.play()
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose {
            lifecycleOwner.lifecycle.removeObserver(observer)
        }
    }

    LaunchedEffect(isTabActive, attachedVideoId) {
        if (!isTabActive) {
            exoPlayer.pause()
        } else if (!userPaused && attachedVideoId != null) {
            exoPlayer.play()
        }
    }

    LaunchedEffect(exoPlayer, isPlaying, isCommentsOpen) {
        if (!isPlaying || isCommentsOpen) return@LaunchedEffect
        while (isActive) {
            positionMs = exoPlayer.currentPosition.coerceAtLeast(0L)
            durationMs = exoPlayer.duration.takeIf { it > 0L } ?: 0L
            delay(150L)
        }
    }

    val pagerState = rememberPagerState(
        initialPage = state.activePageIndex.coerceIn(0, (state.items.size - 1).coerceAtLeast(0)),
        pageCount = { state.items.size.coerceAtLeast(1) },
    )

    // Scroll back to activePageIndex (0 on fresh load/seed) only when pager drifted
    LaunchedEffect(state.items.firstOrNull()?.id, state.mode, state.isSeeded) {
        val target = state.activePageIndex.coerceIn(0, (state.items.size - 1).coerceAtLeast(0))
        if (state.items.isNotEmpty() && pagerState.currentPage != target) {
            pagerState.scrollToPage(target)
        }
    }

    val activeItem = state.items.getOrNull(pagerState.currentPage)
    val activeWatch = activeItem?.let { state.watchCache[it.id] }

    LaunchedEffect(pagerState.currentPage, state.items.size) {
        if (state.items.isNotEmpty()) {
            viewModel.prefetchAround(pagerState.currentPage)
            viewModel.maybeLoadMore(pagerState.currentPage)
        }
    }

    // Stall watchdog + adaptive step-down for Shorts (1080 -> 720 -> 480 -> 360)
    LaunchedEffect(isShortBuffering, activeItem?.id, isTabActive, userPaused) {
        if (!isShortBuffering || !isTabActive || userPaused) return@LaunchedEffect
        val item = activeItem ?: return@LaunchedEffect
        while (isActive && isShortBuffering) {
            delay(1_000L)
            val stalledFor = if (bufferingStartedElapsedMs > 0L) {
                SystemClock.elapsedRealtime() - bufferingStartedElapsedMs
            } else {
                0L
            }
            if (stalledFor >= 4_500L || recentRebuffersElapsed.size >= 2) {
                recentRebuffersElapsed.clear()
                bufferingStartedElapsedMs = SystemClock.elapsedRealtime()
                val nextCap = when {
                    activeMaxHeightCap > 720 -> 720
                    activeMaxHeightCap > 480 -> 480
                    activeMaxHeightCap > 360 -> 360
                    else -> activeMaxHeightCap
                }
                if (nextCap < activeMaxHeightCap) {
                    activeMaxHeightCap = nextCap
                } else if (retriedFallbackVideoId != item.id) {
                    retriedFallbackVideoId = item.id
                    viewModel.reloadWatchWithFallback(item.id)
                }
                break
            }
        }
    }

    // Prepare ExoPlayer whenever currentPage, its resolved AndroidWatchData, or ABR quality cap changes
    LaunchedEffect(activeItem?.id, activeWatch, activeMaxHeightCap) {
        val item = activeItem
        if (item == null) {
            exoPlayer.stop()
            exoPlayer.clearMediaItems()
            attachedVideoId = null
            return@LaunchedEffect
        }
        val switchingVideo = attachedVideoId != item.id
        if (switchingVideo) {
            firstFrameRendered = false
            positionMs = 0L
            durationMs = 0L
            bufferingStartedElapsedMs = 0L
            recentRebuffersElapsed.clear()
            exoPlayer.stop()
            exoPlayer.clearMediaItems()
        }
        val watch = activeWatch ?: return@LaunchedEffect
        if (!switchingVideo && attachedQualityCap == activeMaxHeightCap && exoPlayer.mediaItemCount > 0) {
            return@LaunchedEffect
        }

        val resumePos = if (!switchingVideo) exoPlayer.currentPosition.coerceAtLeast(0L) else 0L
        val source = buildShortsMediaSource(context, watch, activeMaxHeightCap)
        if (source != null) {
            attachedVideoId = watch.id
            attachedQualityCap = activeMaxHeightCap
            if (switchingVideo) userPaused = false
            exoPlayer.setMediaSource(source, resumePos)
            exoPlayer.prepare()
            exoPlayer.playWhenReady = !userPaused
            exoPlayer.playbackParameters = PlaybackParameters(if (isHolding2x) 2.0f else 1.0f)
        } else {
            Toast.makeText(context, "No playable Short stream found", Toast.LENGTH_SHORT).show()
        }
    }

    // Pre-buffer next Short media prefix (~1.4 MB video + ~350 KB audio) into SimpleCache once current starts playing
    LaunchedEffect(firstFrameRendered, pagerState.currentPage, state.watchCache, activeMaxHeightCap) {
        if (!firstFrameRendered || !isTabActive) return@LaunchedEffect
        val nextItem = state.items.getOrNull(pagerState.currentPage + 1) ?: return@LaunchedEffect
        val nextWatch = state.watchCache[nextItem.id] ?: return@LaunchedEffect
        val sel = selectShortsStreams(nextWatch, activeMaxHeightCap) ?: return@LaunchedEffect
        AppNetwork.precacheUrlPrefix(context, sel.videoUrl, nextWatch.userAgent, 1_400_000L)
        sel.audioUrl?.let { aUrl ->
            AppNetwork.precacheUrlPrefix(context, aUrl, nextWatch.userAgent, 350_000L)
        }
    }

    LaunchedEffect(isHolding2x) {
        exoPlayer.playbackParameters = PlaybackParameters(if (isHolding2x) 2.0f else 1.0f)
    }

    LaunchedEffect(isMuted) {
        exoPlayer.volume = if (isMuted) 0f else 1f
    }

    BackHandler(enabled = isCommentsOpen) {
        viewModel.closeComments()
    }

    Box(
        modifier = modifier
            .fillMaxSize()
            .background(Color.Black),
    ) {
        if (isCommentsOpen && activeItem != null) {
            // Split-screen Shorts Comments view matching official YouTube Android
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Color.Black)
                    .windowInsetsPadding(WindowInsets.navigationBars.union(WindowInsets.ime)),
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .statusBarsPadding()
                        .height(if (isImeOpen) 130.dp else 210.dp)
                        .background(Color.Black)
                        .clickable { viewModel.closeComments() },
                    contentAlignment = Alignment.Center,
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxHeight()
                            .padding(vertical = 6.dp)
                            .aspectRatio(9f / 16f)
                            .clip(RoundedCornerShape(10.dp))
                            .background(Color(0xFF141414)),
                    ) {
                        AndroidView(
                            factory = { ctx ->
                                PlayerView(ctx).apply {
                                    layoutParams = FrameLayout.LayoutParams(
                                        ViewGroup.LayoutParams.MATCH_PARENT,
                                        ViewGroup.LayoutParams.MATCH_PARENT,
                                    )
                                    useController = false
                                    resizeMode = AspectRatioFrameLayout.RESIZE_MODE_ZOOM
                                    player = exoPlayer
                                }
                            },
                            update = { pv ->
                                if (pv.player !== exoPlayer) pv.player = exoPlayer
                            },
                            modifier = Modifier.fillMaxSize(),
                        )
                    }
                }
                ShortsCommentsPanel(
                    state = state,
                    onLikeComment = { viewModel.toggleCommentLike(it) },
                    onLoadReplies = { viewModel.loadCommentReplies(it) },
                    onPostComment = { text, replyTo -> viewModel.postComment(text, replyTo) },
                    onLoadMore = { viewModel.loadMoreComments() },
                    onDismiss = { viewModel.closeComments() },
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f),
                )
            }
        } else {
            when {
                state.isLoadingFeed && state.items.isEmpty() -> {
                    Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        CircularProgressIndicator(color = Color.White)
                    }
                }

                state.feedError != null && state.items.isEmpty() -> {
                    val needsSignIn = state.feedError.orEmpty().contains("sign", ignoreCase = true) ||
                        state.feedError.orEmpty().contains("login", ignoreCase = true) ||
                        state.mode == AndroidShortsFeedMode.SUBSCRIPTIONS
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(28.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center,
                    ) {
                        Text(
                            text = state.feedError ?: "Unable to load Shorts",
                            color = Color.White,
                            fontSize = 15.sp,
                            textAlign = TextAlign.Center,
                        )
                        Spacer(modifier = Modifier.height(14.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            Button(
                                onClick = { viewModel.loadFeed(state.mode) },
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = Color(0xFF272727),
                                    contentColor = Color.White,
                                ),
                            ) {
                                Icon(Icons.Filled.Refresh, contentDescription = null, modifier = Modifier.size(16.dp))
                                Spacer(modifier = Modifier.width(6.dp))
                                Text("Retry")
                            }
                            if (needsSignIn) {
                                Button(
                                    onClick = onOpenSignIn,
                                    colors = ButtonDefaults.buttonColors(
                                        containerColor = Color.White,
                                        contentColor = Color.Black,
                                    ),
                                ) {
                                    Text("Sign in")
                                }
                            }
                        }
                    }
                }

                state.items.isNotEmpty() -> {
                    VerticalPager(
                        state = pagerState,
                        modifier = Modifier.fillMaxSize(),
                        beyondViewportPageCount = 1,
                        key = { idx -> state.items.getOrNull(idx)?.id ?: "short_empty_$idx" },
                    ) { page ->
                        val item = state.items[page]
                        val isCurrent = page == pagerState.settledPage
                        val watch = state.watchCache[item.id]
                        val isLoadingWatch = state.loadingWatchIds.contains(item.id)
                        val watchErr = state.watchErrors[item.id]

                        ShortPageItem(
                            item = item,
                            watch = watch,
                            isCurrent = isCurrent,
                            firstFrameRendered = firstFrameRendered && attachedVideoId == item.id,
                            exoPlayer = exoPlayer,
                            isLiked = state.likedOverrides[item.id] ?: watch?.isLiked ?: false,
                            isDisliked = state.dislikedOverrides[item.id] ?: watch?.isDisliked ?: false,
                            isSubscribed = item.channelId?.let { cid ->
                                state.subscribedOverrides[cid] ?: watch?.isSubscribed
                            } ?: false,
                            isLoadingWatch = (isLoadingWatch && watch == null) || (isCurrent && isShortBuffering && !userPaused),
                            watchError = watchErr,
                            progressFraction = if (isCurrent && durationMs > 0L) {
                                (positionMs.toFloat() / durationMs.toFloat()).coerceIn(0f, 1f)
                            } else {
                                0f
                            },
                            isHolding2x = isHolding2x && isCurrent,
                            showTapHud = showTapHud && isCurrent,
                            tapHudPlaying = tapHudPlaying,
                            onTogglePlay = {
                                if (exoPlayer.isPlaying) {
                                    userPaused = true
                                    exoPlayer.pause()
                                    tapHudPlaying = false
                                } else {
                                    userPaused = false
                                    exoPlayer.play()
                                    tapHudPlaying = true
                                }
                                showTapHud = true
                            },
                            onHideTapHud = { showTapHud = false },
                            onHold2xChanged = { holding -> isHolding2x = holding },
                            onRetryWatch = { viewModel.ensureWatchLoaded(item.id, forceRetry = true) },
                            onLikeClick = { viewModel.toggleLike(item.id) },
                            onDislikeClick = { viewModel.toggleDislike(item.id) },
                            onCommentClick = { viewModel.openComments(item.id) },
                            onSaveClick = { onSaveShort(item.id) },
                            onShareClick = {
                                onShareShort(item.title, "https://youtube.com/shorts/${item.id}")
                            },
                            onChannelClick = {
                                val cid = watch?.channelId ?: item.channelId
                                if (!cid.isNullOrBlank()) onOpenChannel(cid)
                            },
                            onSubscribeClick = {
                                val cid = watch?.channelId ?: item.channelId
                                if (!cid.isNullOrBlank()) viewModel.toggleSubscribe(cid)
                            },
                        )
                    }
                }
            }

            // Official YouTube Shorts Top Bar: Shorts + Volume / Search / Overflow + Translucent Pill Chips
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(
                        Brush.verticalGradient(
                            colors = listOf(Color(0x99000000), Color.Transparent),
                        ),
                    )
                    .statusBarsPadding()
                    .padding(horizontal = 12.dp, vertical = 6.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        if (state.isSeeded) {
                            IconButton(onClick = onBackClick) {
                                Icon(
                                    imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                                    contentDescription = "Back",
                                    tint = Color.White,
                                )
                            }
                        } else {
                            Spacer(modifier = Modifier.width(6.dp))
                        }
                        Text(
                            text = "Shorts",
                            color = Color.White,
                            fontSize = 20.sp,
                            fontWeight = FontWeight.Bold,
                        )
                    }
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        IconButton(onClick = { isMuted = !isMuted }) {
                            Icon(
                                imageVector = if (isMuted) Icons.AutoMirrored.Filled.VolumeOff else Icons.AutoMirrored.Filled.VolumeUp,
                                contentDescription = if (isMuted) "Unmute" else "Mute",
                                tint = Color.White,
                            )
                        }
                        IconButton(onClick = onSearchClick) {
                            Icon(
                                imageVector = Icons.Filled.Search,
                                contentDescription = "Search",
                                tint = Color.White,
                            )
                        }
                        Box {
                            IconButton(onClick = { showOverflowMenu = true }) {
                                Icon(
                                    imageVector = Icons.Filled.MoreHoriz,
                                    contentDescription = "More options",
                                    tint = Color.White,
                                )
                            }
                            DropdownMenu(
                                expanded = showOverflowMenu,
                                onDismissRequest = { showOverflowMenu = false },
                            ) {
                                DropdownMenuItem(
                                    text = { Text("Refresh Shorts") },
                                    onClick = {
                                        showOverflowMenu = false
                                        viewModel.loadFeed(state.mode)
                                    },
                                )
                                activeItem?.let { cur ->
                                    val isCurDisliked = state.dislikedOverrides[cur.id]
                                        ?: activeWatch?.isDisliked
                                        ?: false
                                    DropdownMenuItem(
                                        text = { Text(if (isCurDisliked) "Remove dislike" else "Dislike") },
                                        onClick = {
                                            showOverflowMenu = false
                                            viewModel.toggleDislike(cur.id)
                                        },
                                    )
                                    DropdownMenuItem(
                                        text = { Text("Save to playlist") },
                                        onClick = {
                                            showOverflowMenu = false
                                            onSaveShort(cur.id)
                                        },
                                    )
                                    DropdownMenuItem(
                                        text = { Text("Share") },
                                        onClick = {
                                            showOverflowMenu = false
                                            onShareShort(cur.title, "https://youtube.com/shorts/${cur.id}")
                                        },
                                    )
                                }
                            }
                        }
                    }
                }

                LazyRow(
                    contentPadding = PaddingValues(start = 6.dp, end = 6.dp, top = 2.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    item(key = "pill_subs") {
                        ShortsModePill(
                            label = "Subscriptions",
                            icon = Icons.Filled.Subscriptions,
                            selected = state.mode == AndroidShortsFeedMode.SUBSCRIPTIONS && !state.isSeeded,
                            onClick = { viewModel.switchMode(AndroidShortsFeedMode.SUBSCRIPTIONS) },
                        )
                    }
                    item(key = "pill_foryou") {
                        ShortsModePill(
                            label = "For You",
                            icon = Icons.Filled.Whatshot,
                            selected = state.mode == AndroidShortsFeedMode.RECOMMENDED && !state.isSeeded,
                            onClick = { viewModel.switchMode(AndroidShortsFeedMode.RECOMMENDED) },
                        )
                    }
                }
            }

            if (isHolding2x) {
                Box(
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .statusBarsPadding()
                        .padding(top = 56.dp)
                        .clip(RoundedCornerShape(16.dp))
                        .background(Color(0xAA000000))
                        .padding(horizontal = 12.dp, vertical = 5.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Text("2x speed", color = Color.White, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                        Icon(
                            imageVector = Icons.Filled.FastForward,
                            contentDescription = null,
                            tint = Color.White,
                            modifier = Modifier.size(14.dp),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun ShortsModePill(
    label: String,
    icon: ImageVector,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(20.dp))
            .background(if (selected) Color(0x88383838) else Color(0x661C1C1C))
            .then(
                if (selected) {
                    Modifier.border(1.dp, Color(0x88FFFFFF), RoundedCornerShape(20.dp))
                } else {
                    Modifier
                },
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(7.dp),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = Color.White,
            modifier = Modifier.size(16.dp),
        )
        Text(
            text = label,
            color = Color.White,
            fontSize = 13.sp,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

@OptIn(UnstableApi::class)
@Composable
private fun ShortPageItem(
    item: AndroidVideoItem,
    watch: AndroidWatchData?,
    isCurrent: Boolean,
    firstFrameRendered: Boolean,
    exoPlayer: ExoPlayer,
    isLiked: Boolean,
    isDisliked: Boolean,
    isSubscribed: Boolean,
    isLoadingWatch: Boolean,
    watchError: String?,
    progressFraction: Float,
    isHolding2x: Boolean,
    showTapHud: Boolean,
    tapHudPlaying: Boolean,
    onTogglePlay: () -> Unit,
    onHideTapHud: () -> Unit,
    onHold2xChanged: (Boolean) -> Unit,
    onRetryWatch: () -> Unit,
    onLikeClick: () -> Unit,
    onDislikeClick: () -> Unit,
    onCommentClick: () -> Unit,
    onSaveClick: () -> Unit,
    onShareClick: () -> Unit,
    onChannelClick: () -> Unit,
    onSubscribeClick: () -> Unit,
) {
    var titleExpanded by remember(item.id) { mutableStateOf(false) }
    val scope = rememberCoroutineScope()

    LaunchedEffect(showTapHud, tapHudPlaying) {
        if (showTapHud) {
            delay(650L)
            onHideTapHud()
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black)
            .pointerInput(item.id) {
                detectTapGestures(
                    onTap = { onTogglePlay() },
                    onPress = {
                        var triggered2x = false
                        val timer = scope.launch {
                            delay(350L)
                            triggered2x = true
                            onHold2xChanged(true)
                        }
                        try {
                            awaitRelease()
                        } finally {
                            timer.cancel()
                            if (triggered2x) {
                                onHold2xChanged(false)
                            }
                        }
                    },
                )
            },
    ) {
        // Video surface mounted strictly for the currently settled Short
        if (isCurrent) {
            val useFit = watch?.videoFormats?.firstOrNull()?.let { it.width > it.height } == true
            AndroidView(
                factory = { ctx ->
                    PlayerView(ctx).apply {
                        layoutParams = FrameLayout.LayoutParams(
                            ViewGroup.LayoutParams.MATCH_PARENT,
                            ViewGroup.LayoutParams.MATCH_PARENT,
                        )
                        useController = false
                        resizeMode = if (useFit) {
                            AspectRatioFrameLayout.RESIZE_MODE_FIT
                        } else {
                            AspectRatioFrameLayout.RESIZE_MODE_ZOOM
                        }
                        player = exoPlayer
                    }
                },
                update = { pv ->
                    if (pv.player !== exoPlayer) pv.player = exoPlayer
                    val targetMode = if (useFit) {
                        AspectRatioFrameLayout.RESIZE_MODE_FIT
                    } else {
                        AspectRatioFrameLayout.RESIZE_MODE_ZOOM
                    }
                    if (pv.resizeMode != targetMode) pv.resizeMode = targetMode
                },
                modifier = Modifier.fillMaxSize(),
            )
        }

        // Thumbnail preview while adjacent or before first video frame renders
        if (!isCurrent || !firstFrameRendered) {
            AsyncImage(
                model = item.thumbnailUrl,
                contentDescription = item.title,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }

        // Bottom gradient scrim so channel/title and right rail stay readable
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(260.dp)
                .align(Alignment.BottomCenter)
                .background(
                    Brush.verticalGradient(
                        colors = listOf(Color.Transparent, Color(0xCC000000)),
                    ),
                ),
        )

        // Loading / Error indicator
        if (isLoadingWatch) {
            CircularProgressIndicator(
                color = Color.White,
                modifier = Modifier
                    .align(Alignment.Center)
                    .size(34.dp),
            )
        } else if (watchError != null && watch == null) {
            Column(
                modifier = Modifier
                    .align(Alignment.Center)
                    .clip(RoundedCornerShape(12.dp))
                    .background(Color(0xAA000000))
                    .padding(16.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(
                    text = watchError,
                    color = Color.White,
                    fontSize = 13.sp,
                    textAlign = TextAlign.Center,
                )
                Spacer(modifier = Modifier.height(8.dp))
                TextButton(onClick = onRetryWatch) {
                    Text("Retry", color = Color.White)
                }
            }
        }

        // Play/Pause tap feedback HUD
        AnimatedVisibility(
            visible = showTapHud && !isHolding2x,
            enter = fadeIn(),
            exit = fadeOut(),
            modifier = Modifier.align(Alignment.Center),
        ) {
            Box(
                modifier = Modifier
                    .size(64.dp)
                    .clip(CircleShape)
                    .background(Color(0x88000000)),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = if (tapHudPlaying) Icons.Filled.PlayArrow else Icons.Filled.Pause,
                    contentDescription = null,
                    tint = Color.White,
                    modifier = Modifier.size(36.dp),
                )
            }
        }

        // Right vertical action rail (matches official YouTube 2026 Shorts screenshot)
        Column(
            modifier = Modifier
                .align(Alignment.BottomEnd)
                .padding(end = 10.dp, bottom = 16.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(18.dp),
        ) {
            ShortRailAction(
                icon = if (isLiked) Icons.Filled.Favorite else Icons.Outlined.FavoriteBorder,
                label = watch?.likesText?.takeIf { it.isNotBlank() } ?: "Like",
                tint = if (isLiked) Color(0xFFFF0033) else Color.White,
                onClick = onLikeClick,
            )
            ShortRailAction(
                icon = if (isDisliked) Icons.Filled.ThumbDown else Icons.Outlined.ThumbDown,
                label = "Dislike",
                tint = if (isDisliked) Color(0xFF3EA6FF) else Color.White,
                onClick = onDislikeClick,
            )
            ShortRailAction(
                icon = Icons.Outlined.ChatBubbleOutline,
                label = "Comments",
                tint = Color.White,
                onClick = onCommentClick,
            )
            ShortRailAction(
                icon = Icons.Filled.BookmarkBorder,
                label = "Save",
                tint = Color.White,
                onClick = onSaveClick,
            )
            ShortRailAction(
                icon = Icons.Filled.Share,
                label = "Share",
                tint = Color.White,
                onClick = onShareClick,
            )
            val soundCover = watch?.channelAvatarUrl ?: item.channelAvatarUrl
            Box(
                modifier = Modifier
                    .size(34.dp)
                    .clip(RoundedCornerShape(7.dp))
                    .border(1.5.dp, Color.White, RoundedCornerShape(7.dp))
                    .background(Color(0xFF272727))
                    .clickable(enabled = !(watch?.channelId ?: item.channelId).isNullOrBlank(), onClick = onChannelClick),
            ) {
                if (!soundCover.isNullOrBlank()) {
                    AsyncImage(
                        model = soundCover,
                        contentDescription = null,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier.fillMaxSize(),
                    )
                }
            }
        }

        // Bottom-left channel, Subscribe pill & clean title overlay (matches official YT Shorts)
        Column(
            modifier = Modifier
                .align(Alignment.BottomStart)
                .fillMaxWidth()
                .padding(start = 14.dp, end = 74.dp, bottom = 16.dp),
        ) {
            val channelName = watch?.channel?.takeIf { it.isNotBlank() } ?: item.channel
            val avatarUrl = watch?.channelAvatarUrl ?: item.channelAvatarUrl
            val hasChannelId = !(watch?.channelId ?: item.channelId).isNullOrBlank()

            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier
                        .weight(1f, fill = false)
                        .clickable(enabled = hasChannelId, onClick = onChannelClick),
                ) {
                    ChannelAvatar(
                        url = avatarUrl,
                        channelName = channelName,
                        size = 30.dp,
                    )
                    Spacer(modifier = Modifier.width(8.dp))
                    Text(
                        text = if (channelName.startsWith("@")) channelName else "@${channelName.replace(" ", "")}",
                        color = Color.White,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }

                if (hasChannelId) {
                    Spacer(modifier = Modifier.width(8.dp))
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(16.dp))
                            .background(if (isSubscribed) Color(0x40FFFFFF) else Color.White)
                            .clickable(onClick = onSubscribeClick)
                            .padding(horizontal = 11.dp, vertical = 4.dp),
                    ) {
                        Text(
                            text = if (isSubscribed) "Subscribed" else "Subscribe",
                            color = if (isSubscribed) Color.White else Color.Black,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
            }

            Spacer(modifier = Modifier.height(8.dp))
            Text(
                text = watch?.title?.takeIf { it.isNotBlank() } ?: item.title,
                color = Color.White,
                fontSize = 14.sp,
                fontWeight = FontWeight.Medium,
                lineHeight = 19.sp,
                maxLines = if (titleExpanded) 6 else 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                ) { titleExpanded = !titleExpanded },
            )
        }

        // Ultra-slim bottom progress bar along the edge
        Box(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .height(2.5.dp)
                .background(Color(0x4DFFFFFF)),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth(progressFraction)
                    .height(2.5.dp)
                    .background(Color(0xFFFF0033)),
            )
        }
    }
}

@Composable
private fun ShortRailAction(
    icon: ImageVector,
    label: String,
    tint: Color,
    onClick: () -> Unit,
) {
    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        modifier = Modifier
            .clip(RoundedCornerShape(8.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 4.dp, vertical = 2.dp),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = label,
            tint = tint,
            modifier = Modifier.size(28.dp),
        )
        Spacer(modifier = Modifier.height(3.dp))
        Text(
            text = label,
            color = Color.White,
            fontSize = 11.sp,
            fontWeight = FontWeight.Medium,
        )
    }
}

@Composable
private fun ShortsCommentsPanel(
    state: ShortsUiState,
    onLikeComment: (AndroidCommentItem) -> Unit,
    onLoadReplies: (AndroidCommentItem) -> Unit,
    onPostComment: (String, AndroidCommentItem?) -> Unit,
    onLoadMore: () -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = YtTheme.colors
    var composerText by remember { mutableStateOf("") }
    var replyTarget by remember { mutableStateOf<AndroidCommentItem?>(null) }
    var searchOpen by remember { mutableStateOf(false) }
    var searchQuery by remember { mutableStateOf("") }
    val searchFocusRequester = remember { FocusRequester() }
    LaunchedEffect(searchOpen) {
        if (searchOpen) searchFocusRequester.requestFocus()
    }
    val density = LocalDensity.current
    val isImeOpen = WindowInsets.ime.getBottom(density) > 0

    BackHandler(enabled = searchOpen || replyTarget != null) {
        if (searchOpen) {
            searchOpen = false
            searchQuery = ""
        } else {
            replyTarget = null
        }
    }
    val shown = remember(state.comments, searchQuery) {
        if (searchQuery.isBlank()) {
            state.comments
        } else {
            val q = searchQuery.trim()
            state.comments.filter {
                it.text.contains(q, ignoreCase = true) || it.author.contains(q, ignoreCase = true)
            }
        }
    }

    Column(
        modifier = modifier
            .clip(RoundedCornerShape(topStart = 16.dp, topEnd = 16.dp))
            .background(colors.surfaceElevated),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 8.dp),
            contentAlignment = Alignment.Center,
        ) {
            Box(
                modifier = Modifier
                    .width(36.dp)
                    .height(4.dp)
                    .clip(CircleShape)
                    .background(colors.textSecondary.copy(alpha = 0.4f)),
            )
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 16.dp, end = 6.dp, top = 2.dp, bottom = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = "Comments",
                    color = colors.textPrimary,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                )
                if (state.comments.isNotEmpty()) {
                    Spacer(modifier = Modifier.width(8.dp))
                    Text(
                        text = "${state.comments.size}",
                        color = colors.textSecondary,
                        fontSize = 14.sp,
                    )
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                IconButton(onClick = { searchOpen = !searchOpen; if (!searchOpen) searchQuery = "" }) {
                    Icon(Icons.Filled.Search, contentDescription = "Search comments", tint = colors.textPrimary)
                }
                IconButton(onClick = onDismiss) {
                    Icon(Icons.Filled.Close, contentDescription = "Close", tint = colors.textPrimary)
                }
            }
        }
        if (searchOpen) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 4.dp)
                    .clip(RoundedCornerShape(18.dp))
                    .background(colors.surfaceVariant)
                    .padding(horizontal = 14.dp, vertical = 8.dp),
            ) {
                if (searchQuery.isEmpty()) {
                    Text("Search comments...", color = colors.textSecondary, fontSize = 13.sp)
                }
                BasicTextField(
                    value = searchQuery,
                    onValueChange = { searchQuery = it },
                    singleLine = true,
                    textStyle = TextStyle(color = colors.textPrimary, fontSize = 13.sp),
                    cursorBrush = SolidColor(colors.textPrimary),
                    modifier = Modifier
                        .fillMaxWidth()
                        .focusRequester(searchFocusRequester),
                )
            }
        }
        HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            when {
                state.isLoadingComments && state.comments.isEmpty() -> {
                    Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        CircularProgressIndicator(color = colors.textPrimary)
                    }
                }
                state.commentsError != null && state.comments.isEmpty() -> {
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(24.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = state.commentsError,
                            color = colors.textSecondary,
                            fontSize = 13.sp,
                            textAlign = TextAlign.Center,
                        )
                    }
                }
                shown.isEmpty() -> {
                    Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Text("No comments yet", color = colors.textSecondary, fontSize = 13.sp)
                    }
                }
                else -> {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(14.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        items(shown, key = { it.id }) { c ->
                            Column(modifier = Modifier.fillMaxWidth()) {
                                Row(modifier = Modifier.fillMaxWidth()) {
                                    ChannelAvatar(
                                        url = c.avatarUrl,
                                        channelName = c.author,
                                        size = 32.dp,
                                    )
                                    Spacer(modifier = Modifier.width(10.dp))
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            text = "${c.author}  ·  ${c.publishedText}",
                                            color = colors.textSecondary,
                                            fontSize = 12.sp,
                                        )
                                        Spacer(modifier = Modifier.height(3.dp))
                                        Text(
                                            text = c.text,
                                            color = colors.textPrimary,
                                            fontSize = 14.sp,
                                            lineHeight = 19.sp,
                                        )
                                        Spacer(modifier = Modifier.height(6.dp))
                                        Row(
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(16.dp),
                                        ) {
                                            Row(
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.spacedBy(4.dp),
                                                modifier = Modifier
                                                    .clip(CircleShape)
                                                    .clickable { onLikeComment(c) }
                                                    .padding(horizontal = 4.dp, vertical = 2.dp),
                                            ) {
                                                Icon(
                                                    imageVector = if (c.isLiked) Icons.Filled.ThumbUp else Icons.Outlined.ThumbUp,
                                                    contentDescription = "Like comment",
                                                    tint = if (c.isLiked) colors.linkBlue else colors.textSecondary,
                                                    modifier = Modifier.size(15.dp),
                                                )
                                                if (c.likesText.isNotBlank()) {
                                                    Text(
                                                        text = c.likesText,
                                                        color = if (c.isLiked) colors.linkBlue else colors.textSecondary,
                                                        fontSize = 12.sp,
                                                    )
                                                }
                                            }
                                            if (c.replyParams != null) {
                                                Text(
                                                    text = "Reply",
                                                    color = colors.textSecondary,
                                                    fontSize = 12.sp,
                                                    fontWeight = FontWeight.Medium,
                                                    modifier = Modifier
                                                        .clip(CircleShape)
                                                        .clickable { replyTarget = c }
                                                        .padding(horizontal = 6.dp, vertical = 2.dp),
                                                )
                                            }
                                        }
                                        val replies = state.expandedReplies[c.id].orEmpty()
                                        if (replies.isNotEmpty()) {
                                            Spacer(modifier = Modifier.height(6.dp))
                                            Column(
                                                modifier = Modifier.padding(start = 8.dp),
                                                verticalArrangement = Arrangement.spacedBy(8.dp),
                                            ) {
                                                replies.forEach { r ->
                                                    Row(modifier = Modifier.fillMaxWidth()) {
                                                        ChannelAvatar(url = r.avatarUrl, channelName = r.author, size = 24.dp)
                                                        Spacer(modifier = Modifier.width(8.dp))
                                                        Column(modifier = Modifier.weight(1f)) {
                                                            Text(
                                                                text = "${r.author} · ${r.publishedText}",
                                                                color = colors.textSecondary,
                                                                fontSize = 11.sp,
                                                            )
                                                            Text(
                                                                text = r.text,
                                                                color = colors.textPrimary,
                                                                fontSize = 13.sp,
                                                                lineHeight = 18.sp,
                                                            )
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        if (c.repliesToken != null && replies.isEmpty()) {
                                            val isLoadingRep = state.loadingReplyIds.contains(c.id)
                                            Spacer(modifier = Modifier.height(4.dp))
                                            Text(
                                                text = if (isLoadingRep) "Loading replies..." else c.replyCountText.ifBlank { "View replies" },
                                                color = colors.linkBlue,
                                                fontSize = 12.sp,
                                                fontWeight = FontWeight.SemiBold,
                                                modifier = Modifier
                                                    .clip(CircleShape)
                                                    .clickable(enabled = !isLoadingRep) { onLoadReplies(c) }
                                                    .padding(vertical = 4.dp),
                                            )
                                        }
                                    }
                                }
                            }
                        }
                        if (state.commentsNextToken != null) {
                            item {
                                Box(
                                    modifier = Modifier.fillMaxWidth(),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    if (state.isLoadingComments) {
                                        CircularProgressIndicator(
                                            color = colors.textPrimary,
                                            modifier = Modifier.size(22.dp),
                                        )
                                    } else {
                                        TextButton(onClick = onLoadMore) { Text("Load more", color = colors.linkBlue) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if (state.commentsCreateParams != null || replyTarget != null) {
            HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
            if (replyTarget != null) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(colors.surfaceVariant)
                        .padding(horizontal = 14.dp, vertical = 6.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Replying to ${replyTarget?.author}",
                        color = colors.textSecondary,
                        fontSize = 12.sp,
                    )
                    Icon(
                        imageVector = Icons.Filled.Close,
                        contentDescription = "Cancel reply",
                        tint = colors.textSecondary,
                        modifier = Modifier
                            .size(16.dp)
                            .clickable { replyTarget = null },
                    )
                }
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 4.dp),
                horizontalArrangement = Arrangement.SpaceEvenly,
            ) {
                listOf("❤️", "😂", "🎉", "😢", "😮", "😅", "😊").forEach { emoji ->
                    Text(
                        text = emoji,
                        fontSize = 18.sp,
                        modifier = Modifier
                            .clip(CircleShape)
                            .clickable { composerText += emoji }
                            .padding(horizontal = 8.dp, vertical = 2.dp),
                    )
                }
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(20.dp))
                        .background(colors.surfaceVariant)
                        .padding(horizontal = 14.dp, vertical = 10.dp),
                ) {
                    if (composerText.isEmpty()) {
                        Text(
                            text = if (replyTarget != null) "Add a reply..." else "Comment...",
                            color = colors.textSecondary,
                            fontSize = 14.sp,
                        )
                    }
                    BasicTextField(
                        value = composerText,
                        onValueChange = { composerText = it },
                        textStyle = TextStyle(color = colors.textPrimary, fontSize = 14.sp),
                        cursorBrush = SolidColor(colors.textPrimary),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                Spacer(modifier = Modifier.width(6.dp))
                IconButton(
                    enabled = composerText.trim().isNotEmpty(),
                    onClick = {
                        onPostComment(composerText, replyTarget)
                        composerText = ""
                        replyTarget = null
                    },
                ) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Filled.Send,
                        contentDescription = "Send comment",
                        tint = if (composerText.trim().isNotEmpty()) colors.linkBlue else colors.textSecondary,
                    )
                }
            }
        }
    }
}

private data class SelectedShortsStream(
    val videoUrl: String,
    val audioUrl: String?,
)

private fun selectShortsStreams(watch: AndroidWatchData, maxHeightCap: Int): SelectedShortsStream? {
    val cap = maxHeightCap.coerceIn(360, 1080).toUInt()
    val mergedBest = watch.videoFormats
        .filter { it.hasAudio && it.qualityClass <= cap }
        .maxByOrNull { it.qualityClass }
        ?: watch.videoFormats.filter { it.hasAudio }.minByOrNull { it.qualityClass }

    val audioUrl = watch.audioTracks.firstOrNull { it.isDefault }?.url
        ?: watch.audioTracks.firstOrNull()?.url
        ?: watch.audioUrl

    // Prefer single-connection progressive muxed (usually 720p22 / 360p18) when stepped down <= 720p
    // to eliminate dual-socket MergingMediaSource overhead under slow connections.
    if (cap <= 720u && mergedBest != null && mergedBest.qualityClass >= 360u) {
        return SelectedShortsStream(mergedBest.url, null)
    }

    // Prefer hardware-friendly AVC1/VP9 over heavy AV1 at identical resolution to cut decode/rebuffer stalls
    val videoOnlyBest = watch.videoFormats
        .filter { !it.hasAudio && it.qualityClass <= cap }
        .sortedWith(
            compareByDescending<uniffi.yt_core_ffi.AndroidVideoFormat> { it.qualityClass }
                .thenBy { if (it.mime.contains("av01", ignoreCase = true)) 1 else 0 },
        )
        .firstOrNull()
        ?: watch.videoFormats.filter { !it.hasAudio }.minByOrNull { it.qualityClass }

    val hls = watch.hlsUrl
    return when {
        videoOnlyBest != null && !audioUrl.isNullOrBlank() ->
            SelectedShortsStream(videoOnlyBest.url, audioUrl)
        mergedBest != null ->
            SelectedShortsStream(mergedBest.url, null)
        !hls.isNullOrBlank() ->
            SelectedShortsStream(hls, null)
        else -> null
    }
}

@OptIn(UnstableApi::class)
private fun buildShortsMediaSource(
    context: Context,
    watch: AndroidWatchData,
    maxHeightCap: Int,
): MediaSource? {
    val dsFactory = AppNetwork.buildCachedDataSourceFactory(
        context = context,
        userAgent = watch.userAgent,
        useCache = true,
    )
    val sel = selectShortsStreams(watch, maxHeightCap) ?: return null
    val isHls = sel.videoUrl.contains(".m3u8", ignoreCase = true)
    if (isHls) {
        return HlsMediaSource.Factory(dsFactory)
            .createMediaSource(MediaItem.fromUri(Uri.parse(sel.videoUrl)))
    }
    val vSource = ProgressiveMediaSource.Factory(dsFactory)
        .createMediaSource(MediaItem.fromUri(Uri.parse(sel.videoUrl)))
    val aUrl = sel.audioUrl
    if (aUrl.isNullOrBlank()) {
        return vSource
    }
    val aSource = if (aUrl.contains(".m3u8", ignoreCase = true)) {
        HlsMediaSource.Factory(dsFactory)
            .createMediaSource(MediaItem.fromUri(Uri.parse(aUrl)))
    } else {
        ProgressiveMediaSource.Factory(dsFactory)
            .createMediaSource(MediaItem.fromUri(Uri.parse(aUrl)))
    }
    return MergingMediaSource(true, vSource, aSource)
}
