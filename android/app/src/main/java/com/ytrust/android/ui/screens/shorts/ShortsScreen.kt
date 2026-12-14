package com.ytrust.android.ui.screens.shorts

import android.net.Uri
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.Toast
import androidx.annotation.OptIn
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.VerticalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Comment
import androidx.compose.material.icons.filled.FastForward
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.ThumbDown
import androidx.compose.material.icons.filled.ThumbUp
import androidx.compose.material.icons.outlined.ThumbDown
import androidx.compose.material.icons.outlined.ThumbUp
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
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
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.hls.HlsMediaSource
import androidx.media3.exoplayer.source.MediaSource
import androidx.media3.exoplayer.source.MergingMediaSource
import androidx.media3.exoplayer.source.ProgressiveMediaSource
import androidx.media3.ui.AspectRatioFrameLayout
import androidx.media3.ui.PlayerView
import coil3.compose.AsyncImage
import com.ytrust.android.data.YtRepository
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
    val watchCache: Map<String, AndroidWatchData> = emptyMap(),
    val loadingWatchIds: Set<String> = emptySet(),
    val watchErrors: Map<String, String> = emptyMap(),
    val likedOverrides: Map<String, Boolean> = emptyMap(),
    val dislikedOverrides: Map<String, Boolean> = emptyMap(),
    val subscribedOverrides: Map<String, Boolean> = emptyMap(),
    // Comments sheet state
    val commentsSheetVideoId: String? = null,
    val comments: List<AndroidCommentItem> = emptyList(),
    val commentsNextToken: String? = null,
    val isLoadingComments: Boolean = false,
    val commentsError: String? = null,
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

    fun closeComments() {
        _state.update { it.copy(commentsSheetVideoId = null) }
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
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val state by viewModel.state.collectAsState()

    val exoPlayer = remember {
        ExoPlayer.Builder(context).build().apply {
            repeatMode = Player.REPEAT_MODE_ONE
            playWhenReady = true
        }
    }

    var isPlaying by remember { mutableStateOf(true) }
    var firstFrameRendered by remember { mutableStateOf(false) }
    var positionMs by remember { mutableLongStateOf(0L) }
    var durationMs by remember { mutableLongStateOf(0L) }
    var isHolding2x by remember { mutableStateOf(false) }
    var showTapHud by remember { mutableStateOf(false) }
    var tapHudPlaying by remember { mutableStateOf(true) }
    var attachedVideoId by remember { mutableStateOf<String?>(null) }

    DisposableEffect(exoPlayer) {
        val listener = object : Player.Listener {
            override fun onIsPlayingChanged(playing: Boolean) {
                isPlaying = playing
            }

            override fun onRenderedFirstFrame() {
                firstFrameRendered = true
            }
        }
        exoPlayer.addListener(listener)
        onDispose {
            exoPlayer.removeListener(listener)
            exoPlayer.release()
        }
    }

    DisposableEffect(lifecycleOwner, exoPlayer) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_PAUSE || event == Lifecycle.Event.ON_STOP) {
                exoPlayer.pause()
            } else if (event == Lifecycle.Event.ON_RESUME) {
                exoPlayer.play()
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose {
            lifecycleOwner.lifecycle.removeObserver(observer)
        }
    }

    LaunchedEffect(exoPlayer) {
        while (isActive) {
            positionMs = exoPlayer.currentPosition.coerceAtLeast(0L)
            durationMs = exoPlayer.duration.takeIf { it > 0L } ?: 0L
            delay(100L)
        }
    }

    val pagerState = rememberPagerState(
        initialPage = 0,
        pageCount = { state.items.size.coerceAtLeast(1) },
    )

    // Scroll back to page 0 if a new seeded Short or feed refresh replaces the list
    LaunchedEffect(state.items.firstOrNull()?.id, state.mode, state.isSeeded) {
        if (state.items.isNotEmpty() && pagerState.currentPage != 0) {
            pagerState.scrollToPage(0)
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

    // Prepare ExoPlayer whenever currentPage changes or its AndroidWatchData finishes resolving
    LaunchedEffect(activeItem?.id, activeWatch?.id) {
        val item = activeItem
        if (item == null) {
            exoPlayer.stop()
            exoPlayer.clearMediaItems()
            attachedVideoId = null
            return@LaunchedEffect
        }
        if (attachedVideoId != item.id) {
            firstFrameRendered = false
            positionMs = 0L
            durationMs = 0L
            exoPlayer.stop()
            exoPlayer.clearMediaItems()
        }
        val watch = activeWatch ?: return@LaunchedEffect
        if (attachedVideoId == watch.id) return@LaunchedEffect

        val source = buildShortsMediaSource(watch)
        if (source != null) {
            attachedVideoId = watch.id
            exoPlayer.setMediaSource(source)
            exoPlayer.prepare()
            exoPlayer.playWhenReady = true
            exoPlayer.playbackParameters = PlaybackParameters(if (isHolding2x) 2.0f else 1.0f)
        } else {
            Toast.makeText(context, "No playable Short stream found", Toast.LENGTH_SHORT).show()
        }
    }

    LaunchedEffect(isHolding2x) {
        exoPlayer.playbackParameters = PlaybackParameters(if (isHolding2x) 2.0f else 1.0f)
    }

    Box(
        modifier = modifier
            .fillMaxSize()
            .background(Color.Black),
    ) {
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
                        isLoadingWatch = isLoadingWatch && watch == null,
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
                                exoPlayer.pause()
                                tapHudPlaying = false
                            } else {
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

        // Top mode switcher overlay (For You / Subscriptions)
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .background(
                    Brush.verticalGradient(
                        colors = listOf(Color(0x99000000), Color.Transparent),
                    ),
                )
                .statusBarsPadding()
                .padding(horizontal = 16.dp, vertical = 10.dp),
            contentAlignment = Alignment.Center,
        ) {
            Row(
                modifier = Modifier
                    .clip(RoundedCornerShape(20.dp))
                    .background(Color(0x66000000))
                    .padding(3.dp),
                horizontalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                ShortsModePill(
                    label = "For You",
                    selected = state.mode == AndroidShortsFeedMode.RECOMMENDED && !state.isSeeded,
                    onClick = { viewModel.switchMode(AndroidShortsFeedMode.RECOMMENDED) },
                )
                ShortsModePill(
                    label = "Subscriptions",
                    selected = state.mode == AndroidShortsFeedMode.SUBSCRIPTIONS && !state.isSeeded,
                    onClick = { viewModel.switchMode(AndroidShortsFeedMode.SUBSCRIPTIONS) },
                )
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

    if (state.commentsSheetVideoId != null) {
        ShortsCommentsBottomSheet(
            state = state,
            onLoadMore = { viewModel.loadMoreComments() },
            onDismiss = { viewModel.closeComments() },
        )
    }
}

@Composable
private fun ShortsModePill(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(17.dp))
            .background(if (selected) Color(0x40FFFFFF) else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 6.dp),
    ) {
        Text(
            text = label,
            color = if (selected) Color.White else Color.White.copy(alpha = 0.72f),
            fontSize = 13.sp,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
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

        // Right vertical action rail
        Column(
            modifier = Modifier
                .align(Alignment.BottomEnd)
                .padding(end = 10.dp, bottom = 22.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(18.dp),
        ) {
            ShortRailAction(
                icon = if (isLiked) Icons.Filled.ThumbUp else Icons.Outlined.ThumbUp,
                label = watch?.likesText?.takeIf { it.isNotBlank() } ?: "Like",
                tint = if (isLiked) Color(0xFF3EA6FF) else Color.White,
                onClick = onLikeClick,
            )
            ShortRailAction(
                icon = if (isDisliked) Icons.Filled.ThumbDown else Icons.Outlined.ThumbDown,
                label = "Dislike",
                tint = if (isDisliked) Color(0xFF3EA6FF) else Color.White,
                onClick = onDislikeClick,
            )
            ShortRailAction(
                icon = Icons.AutoMirrored.Filled.Comment,
                label = "Comments",
                tint = Color.White,
                onClick = onCommentClick,
            )
            ShortRailAction(
                icon = Icons.Filled.Share,
                label = "Share",
                tint = Color.White,
                onClick = onShareClick,
            )
        }

        // Bottom-left channel, Subscribe pill & title overlay
        Column(
            modifier = Modifier
                .align(Alignment.BottomStart)
                .fillMaxWidth()
                .padding(start = 14.dp, end = 78.dp, bottom = 20.dp),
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
                        size = 34.dp,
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
                    Spacer(modifier = Modifier.width(10.dp))
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(16.dp))
                            .background(if (isSubscribed) Color(0x40FFFFFF) else Color.White)
                            .clickable(onClick = onSubscribeClick)
                            .padding(horizontal = 12.dp, vertical = 6.dp),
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
                .height(2.dp)
                .background(Color(0x4DFFFFFF)),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth(progressFraction)
                    .height(2.dp)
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

@kotlin.OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ShortsCommentsBottomSheet(
    state: ShortsUiState,
    onLoadMore: () -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = YtTheme.colors
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = colors.surfaceElevated,
        shape = RoundedCornerShape(topStart = 16.dp, topEnd = 16.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .height(480.dp),
        ) {
            Text(
                text = "Comments",
                color = colors.textPrimary,
                fontSize = 18.sp,
                fontWeight = FontWeight.Bold,
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
            )
            HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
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
                state.comments.isEmpty() -> {
                    Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Text("No comments yet", color = colors.textSecondary, fontSize = 13.sp)
                    }
                }
                else -> {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(16.dp),
                        verticalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        items(state.comments, key = { it.id }) { c ->
                            Row(modifier = Modifier.fillMaxWidth()) {
                                ChannelAvatar(
                                    url = c.avatarUrl,
                                    channelName = c.author,
                                    size = 32.dp,
                                )
                                Spacer(modifier = Modifier.width(10.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = "${c.author}  •  ${c.publishedText}",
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
                                    if (c.likesText.isNotBlank()) {
                                        Spacer(modifier = Modifier.height(4.dp))
                                        Text(
                                            text = "👍 ${c.likesText}",
                                            color = colors.textSecondary,
                                            fontSize = 12.sp,
                                        )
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
                                        TextButton(onClick = onLoadMore) { Text("Load more") }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@OptIn(UnstableApi::class)
private fun buildShortsMediaSource(watch: AndroidWatchData): MediaSource? {
    val dsFactory = DefaultHttpDataSource.Factory()
        .setUserAgent(watch.userAgent)
        .setAllowCrossProtocolRedirects(true)

    val mergedBest = watch.videoFormats
        .filter { it.hasAudio }
        .sortedByDescending { it.qualityClass }
        .firstOrNull { it.qualityClass <= 1080u }
        ?: watch.videoFormats.filter { it.hasAudio }.maxByOrNull { it.qualityClass }

    val videoOnlyBest = watch.videoFormats
        .filter { !it.hasAudio }
        .sortedByDescending { it.qualityClass }
        .firstOrNull { it.qualityClass <= 1080u }
        ?: watch.videoFormats.filter { !it.hasAudio }.maxByOrNull { it.qualityClass }

    val audioUrl = watch.audioTracks.firstOrNull { it.isDefault }?.url
        ?: watch.audioTracks.firstOrNull()?.url
        ?: watch.audioUrl

    return when {
        videoOnlyBest != null && !audioUrl.isNullOrBlank() -> {
            val vSource = ProgressiveMediaSource.Factory(dsFactory)
                .createMediaSource(MediaItem.fromUri(Uri.parse(videoOnlyBest.url)))
            val aSource = ProgressiveMediaSource.Factory(dsFactory)
                .createMediaSource(MediaItem.fromUri(Uri.parse(audioUrl)))
            MergingMediaSource(true, vSource, aSource)
        }
        mergedBest != null -> {
            ProgressiveMediaSource.Factory(dsFactory)
                .createMediaSource(MediaItem.fromUri(Uri.parse(mergedBest.url)))
        }
        !watch.hlsUrl.isNullOrBlank() -> {
            HlsMediaSource.Factory(dsFactory)
                .createMediaSource(MediaItem.fromUri(Uri.parse(watch.hlsUrl)))
        }
        else -> null
    }
}
