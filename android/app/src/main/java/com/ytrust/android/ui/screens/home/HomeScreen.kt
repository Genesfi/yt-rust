package com.ytrust.android.ui.screens.home

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.outlined.Explore
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewModelScope
import com.ytrust.android.data.YtRepository
import com.ytrust.android.ui.components.FeedShimmerList
import com.ytrust.android.ui.components.FullBleedVideoCard
import com.ytrust.android.ui.components.ShortsShelfSection
import com.ytrust.android.ui.components.SimpleChip
import com.ytrust.android.ui.components.YouTubeFilterChipRow
import com.ytrust.android.ui.theme.YtTheme
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.yt_core_ffi.AndroidFeedChip
import uniffi.yt_core_ffi.AndroidVideoItem

data class HomeUiState(
    val videos: List<AndroidVideoItem> = emptyList(),
    val shorts: List<AndroidVideoItem> = emptyList(),
    val chips: List<AndroidFeedChip> = emptyList(),
    val selectedChipIndex: Int = -1,
    val continuation: String? = null,
    val isFallbackTrending: Boolean = false,
    val isLoading: Boolean = true,
    val isRefreshing: Boolean = false,
    val isLoadingMore: Boolean = false,
    val error: String? = null,
)

class HomeViewModel(private val repository: YtRepository) : ViewModel() {
    private val _uiState = MutableStateFlow(HomeUiState())
    val uiState: StateFlow<HomeUiState> = _uiState.asStateFlow()

    private val recentlyShownVideoIds = LinkedHashSet<String>()
    private val recentlyShownShortIds = LinkedHashSet<String>()

    private fun recordShownIds(target: LinkedHashSet<String>, ids: Iterable<String>) {
        for (id in ids) {
            if (id.isNotBlank()) {
                target.remove(id)
                target.add(id)
            }
        }
        while (target.size > 120) {
            val iter = target.iterator()
            if (iter.hasNext()) {
                iter.next()
                iter.remove()
            } else {
                break
            }
        }
    }

    init {
        loadHome(isRefresh = false)
    }

    fun refresh() {
        val current = _uiState.value
        if (current.isLoading || current.isRefreshing || current.isLoadingMore) return
        val selectedChip = current.chips.getOrNull(current.selectedChipIndex)
        loadHome(
            params = selectedChip?.params,
            chipContinuation = selectedChip?.continuation,
            selectedIdx = current.selectedChipIndex,
            keepChips = current.chips.isNotEmpty(),
            isRefresh = true,
        )
    }

    fun hideVideo(videoId: String) {
        _uiState.update { st ->
            st.copy(
                videos = st.videos.filterNot { it.id == videoId },
                shorts = st.shorts.filterNot { it.id == videoId },
            )
        }
    }

    fun hideChannel(channelId: String) {
        _uiState.update { st ->
            st.copy(
                videos = st.videos.filterNot { it.channelId == channelId },
                shorts = st.shorts.filterNot { it.channelId == channelId },
            )
        }
    }

    fun selectChip(index: Int) {
        val current = _uiState.value
        if (index == current.selectedChipIndex && current.videos.isNotEmpty()) return
        if (current.isLoading || current.isRefreshing || current.isLoadingMore) return
        val chip = current.chips.getOrNull(index) ?: return
        loadHome(
            params = chip.params,
            chipContinuation = chip.continuation,
            selectedIdx = index,
            keepChips = true,
            isRefresh = false,
        )
    }

    private fun loadHome(
        params: String? = null,
        chipContinuation: String? = null,
        selectedIdx: Int = -1,
        keepChips: Boolean = false,
        isRefresh: Boolean = false,
    ) {
        viewModelScope.launch {
            var hasCached = _uiState.value.videos.isNotEmpty() || _uiState.value.shorts.isNotEmpty()
            if (!isRefresh && params == null && chipContinuation == null && !hasCached) {
                val cached = repository.loadCachedHome()
                if (cached != null && cached.items.isNotEmpty()) {
                    val (cachedShorts, cachedVideos) = cached.items.partition { it.isShort }
                    _uiState.update {
                        it.copy(
                            videos = cachedVideos,
                            shorts = cachedShorts,
                            chips = cached.chips,
                            selectedChipIndex = cached.chips.indexOfFirst { chip -> chip.selected },
                            continuation = cached.continuation,
                            isFallbackTrending = cached.isFallbackTrending,
                            isLoading = false,
                            isRefreshing = true,
                            error = null,
                        )
                    }
                    hasCached = true
                }
            }
            if (!_uiState.value.isRefreshing) {
                _uiState.update {
                    it.copy(
                        isLoading = !isRefresh && !hasCached,
                        isRefreshing = isRefresh || hasCached,
                        error = null,
                    )
                }
            }
            try {
                val previousVideoIds = if (isRefresh) {
                    (_uiState.value.videos.map { it.id } + recentlyShownVideoIds).toSet()
                } else {
                    emptySet()
                }
                val previousShortIds = if (isRefresh) {
                    (_uiState.value.shorts.map { it.id } + recentlyShownShortIds).toSet()
                } else {
                    emptySet()
                }

                val page = repository.fetchHome(
                    params = if (chipContinuation != null) null else params,
                    continuation = chipContinuation,
                )
                if (page.items.isEmpty() && hasCached) {
                    _uiState.update { it.copy(isRefreshing = false, isLoading = false) }
                    return@launch
                }
                val (rawShorts, rawVideos) = page.items.partition { it.isShort }
                val allShorts = rawShorts.distinctBy { it.id }.toMutableList()
                val allVideos = rawVideos.distinctBy { it.id }.toMutableList()
                val seenVIds = allVideos.mapTo(HashSet()) { it.id }
                val seenSIds = allShorts.mapTo(HashSet()) { it.id }
                var finalContinuation = page.continuation

                if (isRefresh) {
                    var nextCont = page.continuation
                    var hops = 0
                    while (allVideos.count { it.id !in previousVideoIds } < 6 && !nextCont.isNullOrBlank() && hops < 2) {
                        hops++
                        val more = runCatching {
                            repository.fetchHome(params = null, continuation = nextCont)
                        }.getOrNull() ?: break
                        val (moreS, moreV) = more.items.partition { it.isShort }
                        moreV.forEach { v -> if (seenVIds.add(v.id)) allVideos.add(v) }
                        moreS.forEach { s -> if (seenSIds.add(s.id)) allShorts.add(s) }
                        finalContinuation = more.continuation
                        nextCont = more.continuation
                    }
                }

                val videos = if (isRefresh) {
                    val (unseenV, seenV) = allVideos.partition { it.id !in previousVideoIds }
                    if (unseenV.isNotEmpty()) {
                        unseenV + seenV.take((12 - unseenV.size).coerceAtLeast(0))
                    } else {
                        recentlyShownVideoIds.clear()
                        allVideos.shuffled()
                    }
                } else {
                    allVideos
                }
                val shorts = if (isRefresh) {
                    val (unseenS, seenS) = allShorts.partition { it.id !in previousShortIds }
                    if (unseenS.isNotEmpty()) {
                        unseenS + seenS.take((8 - unseenS.size).coerceAtLeast(0))
                    } else {
                        recentlyShownShortIds.clear()
                        allShorts.shuffled()
                    }
                } else {
                    allShorts
                }

                recordShownIds(recentlyShownVideoIds, videos.take(40).map { it.id })
                recordShownIds(recentlyShownShortIds, shorts.take(24).map { it.id })

                val newChips = if (page.chips.isNotEmpty()) {
                    page.chips
                } else if (keepChips) {
                    _uiState.value.chips
                } else {
                    emptyList()
                }
                _uiState.update {
                    it.copy(
                        videos = videos,
                        shorts = shorts,
                        chips = newChips,
                        selectedChipIndex = if (page.chips.isNotEmpty()) {
                            page.chips.indexOfFirst { chip -> chip.selected }
                        } else {
                            selectedIdx.takeIf { idx -> idx in newChips.indices } ?: -1
                        },
                        continuation = finalContinuation,
                        isFallbackTrending = page.isFallbackTrending,
                        isLoading = false,
                        isRefreshing = false,
                        error = null,
                    )
                }
            } catch (e: Exception) {
                _uiState.update {
                    it.copy(
                        isLoading = false,
                        isRefreshing = false,
                        error = if (it.videos.isEmpty()) {
                            e.message ?: "Failed to load Home feed"
                        } else {
                            null
                        },
                    )
                }
            }
        }
    }

    fun loadMore() {
        val current = _uiState.value
        val token = current.continuation ?: return
        if (current.isLoadingMore || current.isLoading || current.isRefreshing) return

        viewModelScope.launch {
            _uiState.update { it.copy(isLoadingMore = true) }
            try {
                val page = repository.fetchHome(params = null, continuation = token)
                val existingIds = current.videos.mapTo(HashSet()) { it.id }
                val existingShortIds = current.shorts.mapTo(HashSet()) { it.id }
                val (moreShorts, moreVideos) = page.items.partition { it.isShort }
                _uiState.update {
                    it.copy(
                        videos = it.videos + moreVideos.filter { v -> existingIds.add(v.id) },
                        shorts = it.shorts + moreShorts.filter { s -> existingShortIds.add(s.id) },
                        continuation = page.continuation,
                        isLoadingMore = false,
                    )
                }
            } catch (_: Exception) {
                _uiState.update { it.copy(isLoadingMore = false) }
            }
        }
    }

    companion object {
        fun factory(repository: YtRepository): ViewModelProvider.Factory =
            object : ViewModelProvider.Factory {
                @Suppress("UNCHECKED_CAST")
                override fun <T : ViewModel> create(modelClass: Class<T>): T =
                    HomeViewModel(repository) as T
            }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HomeScreen(
    viewModel: HomeViewModel,
    onVideoClick: (AndroidVideoItem) -> Unit,
    onChannelClick: (String) -> Unit,
    onMoreClick: (AndroidVideoItem) -> Unit,
    onExploreClick: () -> Unit = {},
    bottomContentPadding: androidx.compose.ui.unit.Dp = 0.dp,
    modifier: Modifier = Modifier,
) {
    val state by viewModel.uiState.collectAsState()
    val colors = YtTheme.colors
    val config = LocalConfiguration.current
    val columns = when {
        config.screenWidthDp >= 840 -> 3
        config.screenWidthDp >= 600 -> 2
        else -> 1
    }
    val listState = rememberLazyGridState()

    val shouldLoadMore by remember {
        derivedStateOf {
            val layout = listState.layoutInfo
            val lastVisible = layout.visibleItemsInfo.lastOrNull()?.index ?: 0
            layout.totalItemsCount > 0 && lastVisible >= layout.totalItemsCount - 4
        }
    }

    LaunchedEffect(shouldLoadMore, state.continuation, state.isRefreshing) {
        if (shouldLoadMore && state.continuation != null && !state.isLoadingMore) {
            viewModel.loadMore()
        }
    }

    PullToRefreshBox(
        isRefreshing = state.isRefreshing,
        onRefresh = { viewModel.refresh() },
        modifier = modifier
            .fillMaxSize()
            .background(colors.background),
    ) {
        LazyVerticalGrid(
            columns = GridCells.Fixed(columns),
            state = listState,
            modifier = Modifier.fillMaxSize(),
            horizontalArrangement = Arrangement.spacedBy(if (columns > 1) 12.dp else 0.dp),
            contentPadding = PaddingValues(
                start = if (columns > 1) 12.dp else 0.dp,
                end = if (columns > 1) 12.dp else 0.dp,
                bottom = bottomContentPadding + 16.dp,
            ),
        ) {
            // Category filter chips with leading Compass/Explore chip (matches official YouTube Android)
            val exploreLeading: @Composable () -> Unit = {
                Box(
                    modifier = Modifier
                        .height(32.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(colors.chipUnselectedBg)
                        .clickable { onExploreClick() }
                        .padding(horizontal = 10.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Outlined.Explore,
                        contentDescription = "Explore",
                        tint = colors.textPrimary,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }
            if (state.chips.isNotEmpty()) {
                item(key = "home_chips", span = { GridItemSpan(maxLineSpan) }) {
                    YouTubeFilterChipRow(
                        chips = state.chips.mapIndexed { idx, chip ->
                            SimpleChip(chip.title, idx == state.selectedChipIndex)
                        },
                        onChipClick = { viewModel.selectChip(it) },
                        leadingContent = exploreLeading,
                    )
                }
            } else if (state.isFallbackTrending && !state.isLoading) {
                item(key = "trending_chip_hint", span = { GridItemSpan(maxLineSpan) }) {
                    YouTubeFilterChipRow(
                        chips = listOf(SimpleChip("Trending", true)),
                        onChipClick = {},
                        leadingContent = exploreLeading,
                    )
                }
            }

            when {
                state.isLoading && state.videos.isEmpty() -> {
                    item(key = "shimmer", span = { GridItemSpan(maxLineSpan) }) { FeedShimmerList(count = 4) }
                }

                state.error != null && state.videos.isEmpty() -> {
                    item(key = "error", span = { GridItemSpan(maxLineSpan) }) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(32.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Text(
                                text = "Couldn't load Home feed",
                                color = colors.textPrimary,
                                fontSize = 16.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                            Text(
                                text = state.error ?: "",
                                color = colors.textSecondary,
                                fontSize = 13.sp,
                                textAlign = TextAlign.Center,
                            )
                            Button(
                                onClick = { viewModel.refresh() },
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = colors.chipSelectedBg,
                                    contentColor = colors.chipSelectedText,
                                ),
                                shape = RoundedCornerShape(20.dp),
                            ) {
                                Text("Retry")
                            }
                        }
                    }
                }

                else -> {
                    // Interleave 2x2 Shorts shelves cleanly across the Home feed so all Shorts appear
                    val shelfCount = if (columns > 1) 8 else 4
                    val shortShelves = state.shorts.chunked(shelfCount)
                    val leadCount = if (columns > 1) columns else 2
                    val firstBatch = state.videos.take(leadCount)
                    val restChunks = state.videos.drop(leadCount).chunked(if (columns > 1) columns * 3 else 5)

                    items(firstBatch, key = { "v_${it.id}" }) { video ->
                        FullBleedVideoCard(
                            video = video,
                            onClick = { onVideoClick(video) },
                            onChannelClick = video.channelId?.let { cid -> { onChannelClick(cid) } },
                            onMoreClick = { onMoreClick(video) },
                        )
                    }

                    var nextShelfIdx = 0
                    if (nextShelfIdx < shortShelves.size) {
                        val shelf = shortShelves[nextShelfIdx++]
                        item(key = "home_shorts_shelf_0", span = { GridItemSpan(maxLineSpan) }) {
                            ShortsShelfSection(
                                shorts = shelf,
                                onShortClick = onVideoClick,
                                onMoreClick = onMoreClick,
                            )
                        }
                    }

                    restChunks.forEachIndexed { chunkIdx, videoChunk ->
                        items(videoChunk, key = { "v_${it.id}" }) { video ->
                            FullBleedVideoCard(
                                video = video,
                                onClick = { onVideoClick(video) },
                                onChannelClick = video.channelId?.let { cid -> { onChannelClick(cid) } },
                                onMoreClick = { onMoreClick(video) },
                            )
                        }
                        if (nextShelfIdx < shortShelves.size) {
                            val shelfIdx = nextShelfIdx++
                            val shelf = shortShelves[shelfIdx]
                            item(key = "home_shorts_shelf_$shelfIdx", span = { GridItemSpan(maxLineSpan) }) {
                                ShortsShelfSection(
                                    shorts = shelf,
                                    onShortClick = onVideoClick,
                                    onMoreClick = onMoreClick,
                                )
                            }
                        }
                    }

                    while (nextShelfIdx < shortShelves.size) {
                        val shelfIdx = nextShelfIdx++
                        val shelf = shortShelves[shelfIdx]
                        item(key = "home_shorts_shelf_$shelfIdx", span = { GridItemSpan(maxLineSpan) }) {
                            ShortsShelfSection(
                                shorts = shelf,
                                onShortClick = onVideoClick,
                                onMoreClick = onMoreClick,
                            )
                        }
                    }

                    if (state.isLoadingMore) {
                        item(key = "loading_more", span = { GridItemSpan(maxLineSpan) }) {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(20.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                CircularProgressIndicator(
                                    color = colors.textSecondary,
                                    strokeWidth = 2.dp,
                                    modifier = Modifier.size(26.dp),
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TrendingScreen(
    repository: YtRepository,
    onBack: () -> Unit,
    onVideoClick: (AndroidVideoItem) -> Unit,
    onChannelClick: (String) -> Unit,
    onMoreClick: (AndroidVideoItem) -> Unit,
    bottomContentPadding: androidx.compose.ui.unit.Dp = 0.dp,
) {
    val colors = YtTheme.colors
    val scope = rememberCoroutineScope()
    val config = LocalConfiguration.current
    val columns = when {
        config.screenWidthDp >= 840 -> 3
        config.screenWidthDp >= 600 -> 2
        else -> 1
    }
    var videos by remember { mutableStateOf<List<AndroidVideoItem>>(emptyList()) }
    var shorts by remember { mutableStateOf<List<AndroidVideoItem>>(emptyList()) }
    var isLoading by remember { mutableStateOf(true) }
    var isRefreshing by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }

    fun load(refresh: Boolean) {
        scope.launch {
            if (refresh) isRefreshing = true else isLoading = true
            error = null
            try {
                val page = repository.fetchTrending()
                val (sh, vid) = page.items.distinctBy { it.id }.partition { it.isShort }
                videos = vid
                shorts = sh
            } catch (e: Exception) {
                error = e.message ?: "Failed to load Trending"
            } finally {
                isLoading = false
                isRefreshing = false
            }
        }
    }

    LaunchedEffect(Unit) { load(refresh = false) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(colors.background)
            .statusBarsPadding(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(54.dp)
                .padding(horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack) {
                Icon(
                    imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                    contentDescription = "Back",
                    tint = colors.textPrimary,
                )
            }
            Text(
                text = "Trending",
                color = colors.textPrimary,
                fontSize = 19.sp,
                fontWeight = FontWeight.Bold,
            )
        }
        HorizontalDivider(thickness = 0.5.dp, color = colors.divider)

        PullToRefreshBox(
            isRefreshing = isRefreshing,
            onRefresh = { load(refresh = true) },
            modifier = Modifier.fillMaxSize(),
        ) {
            LazyVerticalGrid(
                columns = GridCells.Fixed(columns),
                modifier = Modifier.fillMaxSize(),
                horizontalArrangement = Arrangement.spacedBy(if (columns > 1) 12.dp else 0.dp),
                contentPadding = PaddingValues(
                    start = if (columns > 1) 12.dp else 0.dp,
                    end = if (columns > 1) 12.dp else 0.dp,
                    bottom = bottomContentPadding + 16.dp,
                ),
            ) {
                when {
                    isLoading && videos.isEmpty() -> {
                        item(key = "tr_shimmer", span = { GridItemSpan(maxLineSpan) }) { FeedShimmerList(count = 4) }
                    }
                    error != null && videos.isEmpty() -> {
                        item(key = "tr_err", span = { GridItemSpan(maxLineSpan) }) {
                            Column(
                                modifier = Modifier.fillMaxWidth().padding(32.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                Text("Couldn't load Trending", color = colors.textPrimary, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
                                Text(error ?: "", color = colors.textSecondary, fontSize = 13.sp, textAlign = TextAlign.Center)
                                Button(onClick = { load(refresh = false) }) { Text("Retry") }
                            }
                        }
                    }
                    else -> {
                        if (shorts.isNotEmpty()) {
                            item(key = "tr_shorts", span = { GridItemSpan(maxLineSpan) }) {
                                ShortsShelfSection(
                                    shorts = shorts,
                                    onShortClick = onVideoClick,
                                    onMoreClick = onMoreClick,
                                )
                            }
                        }
                        items(videos, key = { "tr_${it.id}" }) { video ->
                            FullBleedVideoCard(
                                video = video,
                                onClick = { onVideoClick(video) },
                                onChannelClick = video.channelId?.let { cid -> { onChannelClick(cid) } },
                                onMoreClick = { onMoreClick(video) },
                            )
                        }
                    }
                }
            }
        }
    }
}
