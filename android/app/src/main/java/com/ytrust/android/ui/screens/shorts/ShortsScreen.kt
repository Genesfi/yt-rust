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
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.IntOffset
import kotlin.math.roundToInt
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
import com.ytrust.android.ui.components.CommentRichText
import com.ytrust.android.ui.components.mergeCommentEmotes
import com.ytrust.android.ui.theme.YtTheme
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import com.ytrust.android.data.encodeMention
import com.ytrust.android.data.nestedTarget
import uniffi.yt_core_ffi.AndroidCommentItem
import uniffi.yt_core_ffi.AndroidLiveChatEmote
import uniffi.yt_core_ffi.AndroidShortsFeedMode
import uniffi.yt_core_ffi.AndroidVideoItem
import uniffi.yt_core_ffi.AndroidWatchData

data class ChannelShortsLaunch(
    val tappedItem: AndroidVideoItem,
    val channelId: String,
    val channelName: String,
    val items: List<AndroidVideoItem>,
    val continuation: String?,
    val shortsTabParams: String?,
    val searchQuery: String?,
    val fromShortsTab: Boolean,
)

data class ShortsUiState(
    val mode: AndroidShortsFeedMode = AndroidShortsFeedMode.RECOMMENDED,
    val items: List<AndroidVideoItem> = emptyList(),
    val continuation: String? = null,
    val isLoadingFeed: Boolean = false,
    val isLoadingMore: Boolean = false,
    val feedError: String? = null,
    val isSeeded: Boolean = false,
    val feedNonce: Int = 0,
    val initialPageIndex: Int = 0,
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
    val commentEmotes: List<AndroidLiveChatEmote> = emptyList(),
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

    private sealed interface ShortsFeedSource {
        data object GlobalFeed : ShortsFeedSource
        data object SeededSequence : ShortsFeedSource
        data class ChannelShorts(
            val channelId: String,
            val channelName: String,
            val shortsTabParams: String?,
            val searchQuery: String?,
            val fromShortsTab: Boolean,
            val fetchedShortsTabInitial: Boolean,
        ) : ShortsFeedSource
    }

    private val _state = MutableStateFlow(ShortsUiState())
    val state: StateFlow<ShortsUiState> = _state.asStateFlow()

    private var feedSequenceNonce = 0
    private var feedSource: ShortsFeedSource = ShortsFeedSource.GlobalFeed
    private val reportedPlayIds = HashSet<String>()

    init {
        loadFeed(AndroidShortsFeedMode.RECOMMENDED)
    }

    private fun normalizeChannelShort(
        item: AndroidVideoItem,
        channelId: String,
        channelName: String,
    ): AndroidVideoItem {
        val resolvedChannelId = item.channelId?.takeIf { it.isNotBlank() } ?: channelId
        val resolvedChannelName = item.channel.ifBlank { channelName }
        return if (item.channelId != resolvedChannelId || item.channel != resolvedChannelName || !item.isShort) {
            item.copy(
                channelId = resolvedChannelId,
                channel = resolvedChannelName,
                isShort = true,
            )
        } else {
            item
        }
    }

    fun openChannelShorts(launch: ChannelShortsLaunch) {
        feedSequenceNonce++
        val nonce = feedSequenceNonce
        val deduped = launch.items.ifEmpty { listOf(launch.tappedItem) }.distinctBy { it.id }
        val rawList = if (deduped.any { it.id == launch.tappedItem.id }) {
            deduped
        } else {
            listOf(launch.tappedItem) + deduped
        }
        val normalized = rawList.map { normalizeChannelShort(it, launch.channelId, launch.channelName) }
        val startIdx = normalized.indexOfFirst { it.id == launch.tappedItem.id }.coerceAtLeast(0)
        feedSource = ShortsFeedSource.ChannelShorts(
            channelId = launch.channelId,
            channelName = launch.channelName,
            shortsTabParams = launch.shortsTabParams,
            searchQuery = launch.searchQuery,
            fromShortsTab = launch.fromShortsTab,
            fetchedShortsTabInitial = launch.fromShortsTab || !launch.searchQuery.isNullOrBlank(),
        )
        _state.update {
            it.copy(
                items = normalized,
                continuation = launch.continuation,
                isLoadingFeed = false,
                isLoadingMore = false,
                feedError = null,
                isSeeded = true,
                feedNonce = nonce,
                initialPageIndex = startIdx,
                activePageIndex = startIdx,
                commentsSheetVideoId = null,
            )
        }
        prefetchAround(startIdx)
        maybeLoadMore(startIdx)
    }

    fun markShortWatched(videoId: String) {
        if (videoId.isBlank()) return
        repository.markShortWatched(videoId)
        if (reportedPlayIds.add(videoId)) {
            viewModelScope.launch {
                runCatching { repository.reportPlay(videoId) }
            }
        }
    }

    // Only explicit bottom navigation leaves a channel sequence. Swiping
    // and returning from an overlay must keep the channel's position.
    fun onShortsTabSelected() {
        if (feedSource is ShortsFeedSource.ChannelShorts) {
            loadFeed(AndroidShortsFeedMode.RECOMMENDED)
        }
    }

    fun switchMode(mode: AndroidShortsFeedMode) {
        if (_state.value.mode == mode && !_state.value.isSeeded && _state.value.items.isNotEmpty()) return
        loadFeed(mode)
    }

    fun openSeededShort(item: AndroidVideoItem) {
        feedSequenceNonce++
        val nonce = feedSequenceNonce
        feedSource = ShortsFeedSource.SeededSequence
        _state.update {
            it.copy(
                items = listOf(item),
                continuation = null,
                isLoadingFeed = false,
                isLoadingMore = true,
                feedError = null,
                isSeeded = true,
                feedNonce = nonce,
                initialPageIndex = 0,
                activePageIndex = 0,
                commentsSheetVideoId = null,
            )
        }
        prefetchAround(0)
        viewModelScope.launch {
            try {
                val watchedIds = repository.getWatchedShortIds()
                val page = repository.fetchShortsSequence(seedVideoId = item.id, continuation = null)
                if (nonce != feedSequenceNonce) return@launch
                val candidates = page.items.filter { it.id != item.id && !it.isMembersOnly }
                val unseen = candidates.filterNot { it.id in watchedIds }
                val tail = if (unseen.isNotEmpty()) unseen else candidates
                val merged = (listOf(item) + tail).distinctBy { it.id }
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

    fun loadFeed(mode: AndroidShortsFeedMode = _state.value.mode, isRefresh: Boolean = false) {
        feedSequenceNonce++
        val nonce = feedSequenceNonce
        feedSource = ShortsFeedSource.GlobalFeed
        val previousItemIds = if (isRefresh) _state.value.items.map { it.id } else emptyList()
        _state.update {
            it.copy(
                mode = mode,
                items = emptyList(),
                continuation = null,
                isLoadingFeed = true,
                isLoadingMore = false,
                feedError = null,
                isSeeded = false,
                feedNonce = nonce,
                initialPageIndex = 0,
                activePageIndex = 0,
                commentsSheetVideoId = null,
            )
        }
        viewModelScope.launch {
            try {
                val excludedIds = repository.getWatchedShortIds().toMutableSet().apply {
                    if (isRefresh) addAll(previousItemIds)
                }
                val page = repository.fetchShortsFeed(mode)
                if (nonce != feedSequenceNonce) return@launch

                val seenAll = HashSet<String>()
                val allFetched = mutableListOf<AndroidVideoItem>()
                val unseen = mutableListOf<AndroidVideoItem>()
                fun ingest(items: List<AndroidVideoItem>) {
                    for (it in items) {
                        if (it.isMembersOnly) continue
                        if (seenAll.add(it.id)) {
                            allFetched.add(it)
                            if (it.id !in excludedIds) {
                                unseen.add(it)
                            }
                        }
                    }
                }
                ingest(page.items)
                var cont = page.continuation
                var hops = 0
                while (unseen.size < 5 && !cont.isNullOrBlank() && hops < 4) {
                    hops++
                    val more = runCatching {
                        repository.fetchShortsSequence(seedVideoId = null, continuation = cont)
                    }.getOrNull() ?: break
                    if (nonce != feedSequenceNonce) return@launch
                    ingest(more.items)
                    cont = more.continuation
                }

                val finalItems = if (unseen.isNotEmpty()) unseen else allFetched.shuffled()
                _state.update {
                    it.copy(
                        items = finalItems,
                        continuation = cont,
                        isLoadingFeed = false,
                        feedError = if (finalItems.isEmpty()) "No Shorts available right now" else null,
                    )
                }
                if (finalItems.isNotEmpty()) {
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
        val nonce = feedSequenceNonce

        val source = feedSource
        if (source is ShortsFeedSource.ChannelShorts) {
            val needsInitialShortsTab = !source.fetchedShortsTabInitial && !source.shortsTabParams.isNullOrBlank()
            if (!needsInitialShortsTab && st.continuation.isNullOrBlank()) return

            _state.update { it.copy(isLoadingMore = true) }
            viewModelScope.launch {
                try {
                    val existingIds = _state.value.items.mapTo(HashSet()) { it.id }
                    val fresh = mutableListOf<AndroidVideoItem>()
                    var cont: String? = st.continuation
                    var fetchInitial = needsInitialShortsTab
                    var curSource: ShortsFeedSource.ChannelShorts = source
                    var hops = 0
                    while (fresh.isEmpty() && (fetchInitial || !cont.isNullOrBlank()) && hops < 3) {
                        hops++
                        val searchQuery = curSource.searchQuery
                        if (fetchInitial) {
                            fetchInitial = false
                            val chPage = repository.fetchChannel(
                                channelId = curSource.channelId,
                                params = curSource.shortsTabParams,
                                continuation = null,
                            )
                            if (nonce != feedSequenceNonce) return@launch
                            curSource = curSource.copy(fromShortsTab = true, fetchedShortsTabInitial = true)
                            feedSource = curSource
                            for (item in chPage.feed.items) {
                                if (item.playlistBrowseId.isNullOrBlank() &&
                                    item.mixPlaylistId.isNullOrBlank() &&
                                    existingIds.add(item.id)
                                ) {
                                    fresh.add(normalizeChannelShort(item, curSource.channelId, curSource.channelName))
                                }
                            }
                            cont = chPage.feed.continuation
                        } else if (!searchQuery.isNullOrBlank()) {
                            val page = repository.searchChannel(
                                channelId = curSource.channelId,
                                query = searchQuery,
                                continuation = cont,
                            )
                            if (nonce != feedSequenceNonce) return@launch
                            for (item in page.items) {
                                if (item.isShort && existingIds.add(item.id)) {
                                    fresh.add(normalizeChannelShort(item, curSource.channelId, curSource.channelName))
                                }
                            }
                            cont = page.continuation
                        } else {
                            val chPage = repository.fetchChannel(
                                channelId = curSource.channelId,
                                params = null,
                                continuation = cont,
                            )
                            if (nonce != feedSequenceNonce) return@launch
                            for (item in chPage.feed.items) {
                                if ((item.isShort || curSource.fromShortsTab) &&
                                    item.playlistBrowseId.isNullOrBlank() &&
                                    item.mixPlaylistId.isNullOrBlank() &&
                                    existingIds.add(item.id)
                                ) {
                                    fresh.add(normalizeChannelShort(item, curSource.channelId, curSource.channelName))
                                }
                            }
                            cont = chPage.feed.continuation
                        }
                    }
                    if (nonce != feedSequenceNonce) return@launch
                    _state.update {
                        it.copy(
                            items = it.items + fresh,
                            continuation = cont,
                            isLoadingMore = false,
                        )
                    }
                    if (fresh.isNotEmpty()) {
                        prefetchAround(_state.value.activePageIndex)
                    }
                } catch (_: Exception) {
                    if (nonce == feedSequenceNonce) {
                        _state.update { it.copy(isLoadingMore = false) }
                    }
                }
            }
            return
        }

        val initialCont = st.continuation ?: return
        _state.update { it.copy(isLoadingMore = true) }
        viewModelScope.launch {
            try {
                val existingIds = _state.value.items.mapTo(HashSet()) { it.id }
                val watchedIds = repository.getWatchedShortIds()
                val fresh = mutableListOf<AndroidVideoItem>()
                var cont: String? = initialCont
                var hops = 0
                while (fresh.isEmpty() && !cont.isNullOrBlank() && hops < 3) {
                    hops++
                    val page = repository.fetchShortsSequence(seedVideoId = null, continuation = cont)
                    if (nonce != feedSequenceNonce) return@launch
                    for (item in page.items) {
                        if (!item.isMembersOnly && item.id !in watchedIds && existingIds.add(item.id)) {
                            fresh.add(item)
                        }
                    }
                    cont = page.continuation
                }
                _state.update {
                    it.copy(
                        items = it.items + fresh,
                        continuation = cont,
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
                commentEmotes = emptyList(),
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
                        commentEmotes = if (reset) page.customEmojis else mergeCommentEmotes(it.commentEmotes, page.customEmojis),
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
                    val encoded = replyTo.encodeMention(trimmed)
                    repository.createCommentReply(encoded, replyParams)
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
                        val prev = st.expandedReplies[replyTo.id].orEmpty()
                        st.copy(expandedReplies = st.expandedReplies + (replyTo.id to (prev + newReply)))
                    }
                } else if (createParams != null) {
                    repository.createComment(trimmed, createParams)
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
                commentEmotes = emptyList(),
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

    fun logPlaybackWarning(msg: String) {
        repository.appendAppLog("WARN", "Shorts", msg)
    }

    fun recordRebuffer(videoId: String, reason: String) {
        AndroidDiagnostics.recordRebuffer(repository, videoId, "short: $reason")
    }

    fun recordBufferingStall(context: Context, videoId: String, detail: String) {
        AndroidDiagnostics.recordBufferingStall(context, repository, videoId, "short: $detail")
    }

    fun getPreferredMaxQuality(): Int =
        repository.getPreferredMaxQuality().coerceIn(360, 1080)

    suspend fun proxyStreamUrl(
        rawUrl: String,
        contentLength: Long,
        userAgent: String,
        prefetchBlocks: Int = 0,
    ): String = repository.proxyStreamUrl(rawUrl, contentLength, userAgent, prefetchBlocks)

    suspend fun proxyHlsUrl(rawUrl: String, maxHeight: Int): String =
        repository.proxyHlsUrl(rawUrl, maxHeight, isLive = false)

    suspend fun prefetchHlsShort(hlsUrl: String, maxHeight: Int) =
        repository.prefetchHlsShort(hlsUrl, maxHeight)

    suspend fun cancelIdleProxySessions(keepUrls: List<String>) =
        repository.cancelIdleProxySessions(keepUrls)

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
            .setBufferDurationsMs(12_000, 35_000, 800, 1_800)
            .setBackBuffer(5_000, true)
            .setPrioritizeTimeOverSizeThresholds(true)
            .build()
        val cacheFactory = DefaultMediaSourceFactory(
            AppNetwork.buildHttpDataSourceFactory(
                userAgent = "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36",
            ),
        ).setLoadErrorHandlingPolicy(AppNetwork.buildLoadErrorHandlingPolicy())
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
    var attachedWatchRef by remember { mutableStateOf<AndroidWatchData?>(null) }
    var attachedQualityCap by remember { mutableIntStateOf(viewModel.getPreferredMaxQuality()) }
    var activeMaxHeightCap by remember { mutableIntStateOf(viewModel.getPreferredMaxQuality()) }
    var bufferingStartedElapsedMs by remember { mutableLongStateOf(0L) }
    var retriedFallbackVideoId by remember { mutableStateOf<String?>(null) }
    var shortStepDownCount by remember { mutableIntStateOf(0) }
    val prefetchedProxyByRawUrl = remember { HashMap<String, String>() }
    var activeShortProxyUrls by remember { mutableStateOf<List<String>>(emptyList()) }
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
                        attachedVideoId?.let { viewModel.recordRebuffer(it, "STATE_BUFFERING") }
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
                val detail = "short vid=$curId code=${error.errorCodeName}: ${error.localizedMessage ?: error.message}"
                if (curId != null && retriedFallbackVideoId != curId) {
                    viewModel.logPlaybackWarning("$detail (retrying fallback)")
                    retriedFallbackVideoId = curId
                    shortStepDownCount = 0
                    activeMaxHeightCap = viewModel.getPreferredMaxQuality()
                    viewModel.reloadWatchWithFallback(curId)
                } else {
                    viewModel.reportPlaybackError(detail)
                    val msg = error.message?.take(80) ?: "Short playback error"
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

    var syncedFeedNonce by remember { mutableIntStateOf(state.feedNonce) }
    val isSyncingNewFeed = syncedFeedNonce != state.feedNonce

    LaunchedEffect(state.feedNonce, state.items.isNotEmpty()) {
        if (syncedFeedNonce != state.feedNonce) {
            if (state.items.isNotEmpty()) {
                val target = state.initialPageIndex.coerceIn(0, state.items.lastIndex)
                if (pagerState.currentPage != target) {
                    pagerState.scrollToPage(target)
                }
                syncedFeedNonce = state.feedNonce
            } else if (pagerState.currentPage != 0) {
                pagerState.scrollToPage(0)
            }
        }
    }

    val effectivePage = if (isSyncingNewFeed && state.items.isNotEmpty()) {
        state.initialPageIndex.coerceIn(0, state.items.lastIndex)
    } else {
        pagerState.currentPage
    }
    val activeItem = state.items.getOrNull(effectivePage)
    val activeWatch = activeItem?.let { state.watchCache[it.id] }

    LaunchedEffect(activeItem?.id, isTabActive, isPlaying) {
        val itemId = activeItem?.id ?: return@LaunchedEffect
        if (!isTabActive || !isPlaying) return@LaunchedEffect
        delay(1_500L)
        viewModel.markShortWatched(itemId)
    }

    LaunchedEffect(pagerState.currentPage, state.items.size, isSyncingNewFeed) {
        if (!isSyncingNewFeed && state.items.isNotEmpty()) {
            viewModel.prefetchAround(pagerState.currentPage)
            viewModel.maybeLoadMore(pagerState.currentPage)
        }
    }

    // Stall watchdog & smart fallback recovery for Shorts (recover source before crushing to 360p)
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
            if (stalledFor >= 7_500L || recentRebuffersElapsed.size >= 3) {
                viewModel.recordBufferingStall(
                    context,
                    item.id,
                    "stalled ${stalledFor}ms at ${exoPlayer.currentPosition.coerceAtLeast(0L)}ms (cap=${activeMaxHeightCap}p)",
                )
                recentRebuffersElapsed.clear()
                bufferingStartedElapsedMs = SystemClock.elapsedRealtime()
                val canFallback = retriedFallbackVideoId != item.id
                if (canFallback && (!firstFrameRendered || shortStepDownCount >= 1)) {
                    // Startup stall or repeated stall -> switch to TV OAuth / WEB+BotGuard at preferred quality.
                    retriedFallbackVideoId = item.id
                    shortStepDownCount = 0
                    activeMaxHeightCap = viewModel.getPreferredMaxQuality()
                    viewModel.reloadWatchWithFallback(item.id)
                } else {
                    val nextCap = when {
                        activeMaxHeightCap > 720 -> 720
                        activeMaxHeightCap > 480 -> 480
                        !canFallback && activeMaxHeightCap > 360 -> 360
                        else -> activeMaxHeightCap
                    }
                    if (nextCap < activeMaxHeightCap) {
                        shortStepDownCount++
                        activeMaxHeightCap = nextCap
                    } else if (canFallback) {
                        retriedFallbackVideoId = item.id
                        shortStepDownCount = 0
                        activeMaxHeightCap = viewModel.getPreferredMaxQuality()
                        viewModel.reloadWatchWithFallback(item.id)
                    }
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
            attachedWatchRef = null
            activeShortProxyUrls = emptyList()
            viewModel.cancelIdleProxySessions(emptyList())
            return@LaunchedEffect
        }
        val switchingVideo = attachedVideoId != item.id
        if (switchingVideo) {
            firstFrameRendered = false
            positionMs = 0L
            durationMs = 0L
            bufferingStartedElapsedMs = 0L
            shortStepDownCount = 0
            recentRebuffersElapsed.clear()
            val preferredCap = viewModel.getPreferredMaxQuality()
            if (activeMaxHeightCap != preferredCap) {
                activeMaxHeightCap = preferredCap
            }
            exoPlayer.stop()
            exoPlayer.clearMediaItems()
        }
        val watch = activeWatch ?: return@LaunchedEffect
        val watchChanged = attachedWatchRef !== watch
        if (!switchingVideo && !watchChanged && attachedQualityCap == activeMaxHeightCap && exoPlayer.mediaItemCount > 0) {
            return@LaunchedEffect
        }

        val resumePos = if (!switchingVideo) exoPlayer.currentPosition.coerceAtLeast(0L) else 0L
        val built = buildShortsMediaSource(
            context = context,
            watch = watch,
            maxHeightCap = activeMaxHeightCap,
            viewModel = viewModel,
            prefetchedProxyByRawUrl = prefetchedProxyByRawUrl,
        )
        if (built != null) {
            attachedVideoId = watch.id
            attachedWatchRef = watch
            attachedQualityCap = activeMaxHeightCap
            activeShortProxyUrls = built.proxyUrls
            if (switchingVideo) userPaused = false
            exoPlayer.setMediaSource(built.source, resumePos)
            exoPlayer.prepare()
            exoPlayer.playWhenReady = !userPaused
            exoPlayer.playbackParameters = PlaybackParameters(if (isHolding2x) 2.0f else 1.0f)
            // Keep active Short + prefetched upcoming Short sessions alive, evict older idle ones.
            val keep = (activeShortProxyUrls + prefetchedProxyByRawUrl.values).distinct()
            viewModel.cancelIdleProxySessions(keep)
        } else {
            Toast.makeText(context, "No playable Short stream found", Toast.LENGTH_SHORT).show()
        }
    }

    // Pre-buffer next Short into StreamProxy bounded RAM cache (0ms swipe start, zero SimpleCache disk churn)
    // only after the active Short has enough buffer ahead so it never starves playback.
    LaunchedEffect(firstFrameRendered, pagerState.currentPage, state.watchCache, activeMaxHeightCap) {
        if (!firstFrameRendered || !isTabActive) return@LaunchedEffect
        delay(800L)
        repeat(6) {
            val ahead = exoPlayer.bufferedPosition - exoPlayer.currentPosition
            if (ahead >= 1_800L) return@repeat
            delay(350L)
        }
        val nextItem = state.items.getOrNull(pagerState.currentPage + 1) ?: return@LaunchedEffect
        val nextWatch = state.watchCache[nextItem.id] ?: return@LaunchedEffect
        val sel = selectShortsStreams(nextWatch, activeMaxHeightCap) ?: return@LaunchedEffect
        if (sel.isHlsMaster) {
            viewModel.prefetchHlsShort(sel.videoUrl, activeMaxHeightCap)
        } else {
            if (!prefetchedProxyByRawUrl.containsKey(sel.videoUrl)) {
                val pv = viewModel.proxyStreamUrl(
                    rawUrl = sel.videoUrl,
                    contentLength = sel.videoContentLength,
                    userAgent = nextWatch.userAgent,
                    prefetchBlocks = 2,
                )
                if (pv.startsWith("http://127.0.0.1:")) {
                    if (prefetchedProxyByRawUrl.size >= 8) prefetchedProxyByRawUrl.clear()
                    prefetchedProxyByRawUrl[sel.videoUrl] = pv
                }
            }
            sel.audioUrl?.let { aUrl ->
                if (!prefetchedProxyByRawUrl.containsKey(aUrl)) {
                    val pa = viewModel.proxyStreamUrl(
                        rawUrl = aUrl,
                        contentLength = sel.audioContentLength,
                        userAgent = nextWatch.userAgent,
                        prefetchBlocks = 1,
                    )
                    if (pa.startsWith("http://127.0.0.1:")) {
                        prefetchedProxyByRawUrl[aUrl] = pa
                    }
                }
            }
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
                                pv.keepScreenOn = isTabActive && (isPlaying || isShortBuffering)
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
                            keepScreenOn = isTabActive && (isPlaying || isShortBuffering),
                            isLiked = state.likedOverrides[item.id] ?: watch?.isLiked ?: false,
                            isDisliked = state.dislikedOverrides[item.id] ?: watch?.isDisliked ?: false,
                            isSubscribed = item.channelId?.let { cid ->
                                state.subscribedOverrides[cid] ?: watch?.isSubscribed
                            } ?: false,
                            isLoadingWatch = (isLoadingWatch && watch == null) || (isCurrent && isShortBuffering && !userPaused),
                            watchError = watchErr,
                            positionMs = if (isCurrent) positionMs else 0L,
                            durationMs = if (isCurrent) {
                                durationMs.takeIf { it > 0L }
                                    ?: ((watch?.durationSecs ?: 0.0) * 1000.0).toLong().coerceAtLeast(0L)
                            } else {
                                0L
                            },
                            onSeekTo = { targetMs ->
                                val clamped = targetMs.coerceAtLeast(0L)
                                positionMs = clamped
                                exoPlayer.seekTo(clamped)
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

            // Compact single-row Shorts Top Bar so controls stay sleek and never block the video
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(
                        Brush.verticalGradient(
                            colors = listOf(Color(0x66000000), Color.Transparent),
                        ),
                    )
                    .statusBarsPadding()
                    .padding(horizontal = 10.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    if (state.isSeeded) {
                        Box(
                            modifier = Modifier
                                .size(32.dp)
                                .clip(CircleShape)
                                .background(Color(0x55000000))
                                .clickable(onClick = onBackClick),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                                contentDescription = "Back",
                                tint = Color.White,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }
                    ShortsModePill(
                        label = "For You",
                        icon = Icons.Filled.Whatshot,
                        selected = state.mode == AndroidShortsFeedMode.RECOMMENDED && !state.isSeeded,
                        onClick = { viewModel.switchMode(AndroidShortsFeedMode.RECOMMENDED) },
                    )
                    ShortsModePill(
                        label = "Subs",
                        icon = Icons.Filled.Subscriptions,
                        selected = state.mode == AndroidShortsFeedMode.SUBSCRIPTIONS && !state.isSeeded,
                        onClick = { viewModel.switchMode(AndroidShortsFeedMode.SUBSCRIPTIONS) },
                    )
                }

                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(34.dp)
                            .clip(CircleShape)
                            .background(Color(0x44000000))
                            .clickable { isMuted = !isMuted },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = if (isMuted) Icons.AutoMirrored.Filled.VolumeOff else Icons.AutoMirrored.Filled.VolumeUp,
                            contentDescription = if (isMuted) "Unmute" else "Mute",
                            tint = Color.White,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                    Box(
                        modifier = Modifier
                            .size(34.dp)
                            .clip(CircleShape)
                            .background(Color(0x44000000))
                            .clickable(onClick = onSearchClick),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Filled.Search,
                            contentDescription = "Search",
                            tint = Color.White,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                    Box {
                        Box(
                            modifier = Modifier
                                .size(34.dp)
                                .clip(CircleShape)
                                .background(Color(0x44000000))
                                .clickable { showOverflowMenu = true },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = Icons.Filled.MoreHoriz,
                                contentDescription = "More options",
                                tint = Color.White,
                                modifier = Modifier.size(18.dp),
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
                                    viewModel.loadFeed(state.mode, isRefresh = true)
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

            if (isHolding2x) {
                Box(
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .statusBarsPadding()
                        .padding(top = 44.dp)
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
            .clip(RoundedCornerShape(16.dp))
            .background(if (selected) Color(0x88383838) else Color(0x4D1C1C1C))
            .then(
                if (selected) {
                    Modifier.border(0.8.dp, Color(0x88FFFFFF), RoundedCornerShape(16.dp))
                } else {
                    Modifier
                },
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = Color.White,
            modifier = Modifier.size(13.dp),
        )
        Text(
            text = label,
            color = Color.White,
            fontSize = 11.5.sp,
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
    keepScreenOn: Boolean,
    isLiked: Boolean,
    isDisliked: Boolean,
    isSubscribed: Boolean,
    isLoadingWatch: Boolean,
    watchError: String?,
    positionMs: Long,
    durationMs: Long,
    onSeekTo: (Long) -> Unit,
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
                    pv.keepScreenOn = keepScreenOn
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

        // Compact bottom gradient scrim so text stays readable without darkening the whole frame
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(185.dp)
                .align(Alignment.BottomCenter)
                .background(
                    Brush.verticalGradient(
                        colors = listOf(Color.Transparent, Color(0xB8000000)),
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

        // Sleek compact right vertical action rail hugging the edge
        Column(
            modifier = Modifier
                .align(Alignment.BottomEnd)
                .padding(end = 6.dp, bottom = 22.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(12.dp),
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
                label = watch?.commentsCountText?.takeIf { it.isNotBlank() } ?: "Comments",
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
                    .size(30.dp)
                    .clip(RoundedCornerShape(6.dp))
                    .border(1.2.dp, Color.White, RoundedCornerShape(6.dp))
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

        // Bottom-left channel, Subscribe pill & clean title overlay
        Column(
            modifier = Modifier
                .align(Alignment.BottomStart)
                .fillMaxWidth()
                .padding(start = 12.dp, end = 64.dp, bottom = 22.dp),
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

        // Interactive scrubbable bottom seekbar (tap or drag horizontally to seek)
        ShortsScrubSeekbar(
            positionMs = positionMs,
            durationMs = durationMs,
            enabled = isCurrent && durationMs > 0L,
            onSeekTo = onSeekTo,
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth(),
        )
    }
}

private fun formatShortDuration(ms: Long): String {
    val totalSecs = (ms.coerceAtLeast(0L) / 1000L)
    val mins = totalSecs / 60L
    val secs = totalSecs % 60L
    return "$mins:${secs.toString().padStart(2, '0')}"
}

@Composable
private fun ShortsScrubSeekbar(
    positionMs: Long,
    durationMs: Long,
    enabled: Boolean,
    onSeekTo: (Long) -> Unit,
    modifier: Modifier = Modifier,
) {
    var barWidthPx by remember { mutableIntStateOf(0) }
    var isScrubbing by remember { mutableStateOf(false) }
    var scrubFraction by remember { mutableFloatStateOf(0f) }

    val playbackFraction = if (durationMs > 0L) {
        (positionMs.toFloat() / durationMs.toFloat()).coerceIn(0f, 1f)
    } else {
        0f
    }
    val displayFraction = if (isScrubbing) scrubFraction else playbackFraction
    val displayPosMs = if (isScrubbing) {
        (scrubFraction * durationMs.toFloat()).toLong()
    } else {
        positionMs
    }

    Column(
        modifier = modifier,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        if (isScrubbing && durationMs > 0L) {
            Box(
                modifier = Modifier
                    .padding(bottom = 8.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(Color(0xCC000000))
                    .padding(horizontal = 10.dp, vertical = 4.dp),
            ) {
                Text(
                    text = "${formatShortDuration(displayPosMs)} / ${formatShortDuration(durationMs)}",
                    color = Color.White,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                )
            }
        }

        // Generous 24dp touch strip at bottom edge so thumb scrubbing works smoothly without fighting vertical pager
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(24.dp)
                .onSizeChanged { barWidthPx = it.width }
                .pointerInput(enabled, durationMs) {
                    if (!enabled) return@pointerInput
                    detectTapGestures { offset ->
                        val w = barWidthPx.coerceAtLeast(1)
                        val frac = (offset.x / w.toFloat()).coerceIn(0f, 1f)
                        onSeekTo((frac * durationMs.toFloat()).toLong())
                    }
                }
                .pointerInput(enabled, durationMs) {
                    if (!enabled) return@pointerInput
                    detectHorizontalDragGestures(
                        onDragStart = { offset ->
                            val w = barWidthPx.coerceAtLeast(1)
                            isScrubbing = true
                            scrubFraction = (offset.x / w.toFloat()).coerceIn(0f, 1f)
                        },
                        onHorizontalDrag = { change, _ ->
                            change.consume()
                            val w = barWidthPx.coerceAtLeast(1)
                            scrubFraction = (change.position.x / w.toFloat()).coerceIn(0f, 1f)
                        },
                        onDragEnd = {
                            val targetMs = (scrubFraction * durationMs.toFloat()).toLong()
                            isScrubbing = false
                            onSeekTo(targetMs)
                        },
                        onDragCancel = {
                            isScrubbing = false
                        },
                    )
                },
            contentAlignment = Alignment.BottomStart,
        ) {
            if (isScrubbing) {
                val barHeight = 4.dp
                val thumbSize = 12.dp
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomStart)
                        .fillMaxWidth()
                        .height(thumbSize),
                    contentAlignment = Alignment.CenterStart,
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(barHeight)
                            .background(Color(0x55FFFFFF)),
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth(displayFraction)
                                .height(barHeight)
                                .background(Color(0xFFFF0033)),
                        )
                    }
                    if (barWidthPx > 0) {
                        val thumbSizePx = with(LocalDensity.current) { thumbSize.roundToPx() }
                        val xPx = ((displayFraction * barWidthPx) - thumbSizePx / 2f)
                            .roundToInt()
                            .coerceIn(0, (barWidthPx - thumbSizePx).coerceAtLeast(0))
                        Box(
                            modifier = Modifier
                                .offset { IntOffset(xPx, 0) }
                                .size(thumbSize)
                                .clip(CircleShape)
                                .background(Color(0xFFFF0033))
                                .border(1.5.dp, Color.White, CircleShape),
                        )
                    }
                }
            } else {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(3.dp)
                        .background(Color(0x55FFFFFF)),
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth(displayFraction)
                            .height(3.dp)
                            .background(Color(0xFFFF0033)),
                    )
                }
            }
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
            .padding(horizontal = 4.dp, vertical = 1.dp),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = label,
            tint = tint,
            modifier = Modifier.size(24.dp),
        )
        Spacer(modifier = Modifier.height(2.dp))
        Text(
            text = label,
            color = Color.White,
            fontSize = 10.5.sp,
            fontWeight = FontWeight.Medium,
            style = TextStyle(
                shadow = Shadow(
                    color = Color(0xAA000000),
                    offset = Offset(0f, 1f),
                    blurRadius = 3f,
                ),
            ),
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
                                        CommentRichText(
                                            text = c.text,
                                            hasReplyMention = c.hasReplyMention,
                                            emotes = state.commentEmotes,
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
                                                        .clickable { replyTarget = c.copy(replyMention = null) }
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
                                                            CommentRichText(
                                                                text = r.text,
                                                                hasReplyMention = r.hasReplyMention,
                                                                emotes = state.commentEmotes,
                                                                color = colors.textPrimary,
                                                                fontSize = 13.sp,
                                                                lineHeight = 18.sp,
                                                            )
                                                            if (c.replyParams != null || r.replyParams != null) {
                                                                Text("Reply", color = colors.linkBlue, fontSize = 12.sp,
                                                                    modifier = Modifier.clickable {
                                                                        replyTarget = c.nestedTarget(r)
                                                                        composerText = r.authorHandle?.let { "$it " }.orEmpty() + composerText
                                                                    }.padding(vertical = 6.dp),
                                                                )
                                                            }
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
    val videoContentLength: Long = 0L,
    val audioContentLength: Long = 0L,
    val isHlsMaster: Boolean = false,
)

private data class BuiltShortsSource(
    val source: MediaSource,
    val proxyUrls: List<String>,
)

private fun isShortsHlsUrl(url: String): Boolean =
    url.contains(".m3u8", ignoreCase = true) || url.contains("/manifest/hls", ignoreCase = true)

private fun selectShortsStreams(watch: AndroidWatchData, maxHeightCap: Int): SelectedShortsStream? {
    val cap = maxHeightCap.coerceIn(360, 1080).toUInt()
    val mergedBest = watch.videoFormats
        .filter { it.hasAudio && it.qualityClass <= cap }
        .maxByOrNull { it.qualityClass }
        ?: watch.videoFormats.filter { it.hasAudio }.minByOrNull { it.qualityClass }

    val audioTrack = watch.audioTracks.firstOrNull { it.isDefault }
        ?: watch.audioTracks.firstOrNull()
    val audioUrl = audioTrack?.url ?: watch.audioUrl
    val audioLen = audioTrack?.contentLength?.toLong() ?: 0L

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
    // If formats came from an HLS master manifest (VisionOS/Safari HLS), play the single trimmed
    // master HLS playlist so video & audio stay natively synced instead of dropping audio or merging two HLS sources.
    val chosenIsHls = videoOnlyBest?.let { isShortsHlsUrl(it.url) } == true ||
        (videoOnlyBest == null && mergedBest?.let { isShortsHlsUrl(it.url) } == true) ||
        watch.playerClientLabel.contains("VisionOS", ignoreCase = true) ||
        watch.playerClientLabel.contains("iOS", ignoreCase = true)
    if (chosenIsHls && !hls.isNullOrBlank()) {
        return SelectedShortsStream(videoUrl = hls, audioUrl = null, isHlsMaster = true)
    }

    // Prefer single-connection progressive muxed (usually 720p22 / 360p18) when stepped down <= 720p
    // and no higher non-HLS quality is needed.
    if (cap <= 720u && mergedBest != null && !isShortsHlsUrl(mergedBest.url) && mergedBest.qualityClass >= 360u) {
        return SelectedShortsStream(
            videoUrl = mergedBest.url,
            audioUrl = null,
            videoContentLength = mergedBest.contentLength.toLong(),
        )
    }

    return when {
        videoOnlyBest != null && !audioUrl.isNullOrBlank() ->
            SelectedShortsStream(
                videoUrl = videoOnlyBest.url,
                audioUrl = audioUrl,
                videoContentLength = videoOnlyBest.contentLength.toLong(),
                audioContentLength = audioLen,
            )
        mergedBest != null ->
            SelectedShortsStream(
                videoUrl = mergedBest.url,
                audioUrl = null,
                videoContentLength = mergedBest.contentLength.toLong(),
            )
        !hls.isNullOrBlank() ->
            SelectedShortsStream(videoUrl = hls, audioUrl = null, isHlsMaster = true)
        else -> null
    }
}

@OptIn(UnstableApi::class)
private suspend fun buildShortsMediaSource(
    context: Context,
    watch: AndroidWatchData,
    maxHeightCap: Int,
    viewModel: ShortsViewModel,
    prefetchedProxyByRawUrl: MutableMap<String, String>,
): BuiltShortsSource? {
    val loadErrorPolicy = AppNetwork.buildLoadErrorHandlingPolicy()
    val sel = selectShortsStreams(watch, maxHeightCap) ?: return null
    val proxyUrls = mutableListOf<String>()

    fun buildDs(url: String): androidx.media3.datasource.DataSource.Factory {
        val isLocalProxy = url.startsWith("http://127.0.0.1:")
        val isHls = isShortsHlsUrl(url)
        return AppNetwork.buildCachedDataSourceFactory(
            context = context,
            userAgent = watch.userAgent,
            useCache = !isLocalProxy && !isHls,
        )
    }

    if (sel.isHlsMaster) {
        val proxiedHls = viewModel.proxyHlsUrl(sel.videoUrl, maxHeightCap)
        if (proxiedHls.startsWith("http://127.0.0.1:")) proxyUrls.add(proxiedHls)
        val src = HlsMediaSource.Factory(buildDs(proxiedHls))
            .setLoadErrorHandlingPolicy(loadErrorPolicy)
            .setAllowChunklessPreparation(true)
            .createMediaSource(MediaItem.fromUri(Uri.parse(proxiedHls)))
        return BuiltShortsSource(src, proxyUrls)
    }

    suspend fun resolveUrl(raw: String, len: Long): String {
        if (isShortsHlsUrl(raw)) return raw
        prefetchedProxyByRawUrl.remove(raw)?.let { cachedProxy ->
            proxyUrls.add(cachedProxy)
            return cachedProxy
        }
        val proxied = viewModel.proxyStreamUrl(raw, len, watch.userAgent, prefetchBlocks = 0)
        if (proxied.startsWith("http://127.0.0.1:")) proxyUrls.add(proxied)
        return proxied
    }

    val finalVideoUrl = resolveUrl(sel.videoUrl, sel.videoContentLength)
    val aUrl = sel.audioUrl
    val finalAudioUrl = if (!aUrl.isNullOrBlank()) resolveUrl(aUrl, sel.audioContentLength) else null
    val vIsHls = isShortsHlsUrl(finalVideoUrl)
    val aIsHls = finalAudioUrl != null && isShortsHlsUrl(finalAudioUrl)

    val vSource: MediaSource = if (vIsHls) {
        HlsMediaSource.Factory(buildDs(finalVideoUrl))
            .setLoadErrorHandlingPolicy(loadErrorPolicy)
            .setAllowChunklessPreparation(!aIsHls)
            .createMediaSource(MediaItem.fromUri(Uri.parse(finalVideoUrl)))
    } else {
        ProgressiveMediaSource.Factory(buildDs(finalVideoUrl))
            .setLoadErrorHandlingPolicy(loadErrorPolicy)
            .createMediaSource(MediaItem.fromUri(Uri.parse(finalVideoUrl)))
    }
    if (finalAudioUrl.isNullOrBlank()) {
        return BuiltShortsSource(vSource, proxyUrls)
    }
    val aSource: MediaSource = if (aIsHls) {
        HlsMediaSource.Factory(buildDs(finalAudioUrl))
            .setLoadErrorHandlingPolicy(loadErrorPolicy)
            .setAllowChunklessPreparation(!vIsHls)
            .createMediaSource(MediaItem.fromUri(Uri.parse(finalAudioUrl)))
    } else {
        ProgressiveMediaSource.Factory(buildDs(finalAudioUrl))
            .setLoadErrorHandlingPolicy(loadErrorPolicy)
            .createMediaSource(MediaItem.fromUri(Uri.parse(finalAudioUrl)))
    }
    return BuiltShortsSource(MergingMediaSource(true, vSource, aSource), proxyUrls)
}
