package com.ytrust.android.ui.screens.subscriptions

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Subscriptions
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewModelScope
import com.ytrust.android.data.YtRepository
import com.ytrust.android.ui.components.ChannelAvatar
import com.ytrust.android.ui.components.FeedShimmerList
import com.ytrust.android.ui.components.FullBleedVideoCard
import com.ytrust.android.ui.components.ShortsShelfSection
import com.ytrust.android.ui.components.SimpleChip
import com.ytrust.android.ui.components.YouTubeFilterChipRow
import com.ytrust.android.ui.theme.YtTheme
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.yt_core_ffi.AndroidSubscribedChannel
import uniffi.yt_core_ffi.AndroidVideoItem

enum class SubsFilter(val label: String) {
    All("All"),
    Videos("Videos"),
    Shorts("Shorts"),
    Live("Live"),
    Unwatched("Unwatched"),
}

data class SubscriptionsUiState(
    val isSignedIn: Boolean = false,
    val channels: List<AndroidSubscribedChannel> = emptyList(),
    val items: List<AndroidVideoItem> = emptyList(),
    val selectedFilter: SubsFilter = SubsFilter.All,
    val continuation: String? = null,
    val isLoading: Boolean = true,
    val isRefreshing: Boolean = false,
    val isLoadingMore: Boolean = false,
    val error: String? = null,
)

class SubscriptionsViewModel(private val repository: YtRepository) : ViewModel() {
    private val _uiState = MutableStateFlow(SubscriptionsUiState())
    val uiState: StateFlow<SubscriptionsUiState> = _uiState.asStateFlow()

    init {
        load(isRefresh = false)
    }

    fun selectFilter(filter: SubsFilter) {
        _uiState.update { it.copy(selectedFilter = filter) }
    }

    fun hideVideo(videoId: String) {
        _uiState.update { st -> st.copy(items = st.items.filterNot { it.id == videoId }) }
    }

    fun hideChannel(channelId: String) {
        _uiState.update { st -> st.copy(items = st.items.filterNot { it.channelId == channelId }) }
    }

    fun refresh() = load(isRefresh = true)

    fun load(isRefresh: Boolean = false) {
        viewModelScope.launch {
            val signedIn = repository.isSignedIn()
            if (!signedIn) {
                _uiState.update {
                    it.copy(
                        isSignedIn = false,
                        channels = emptyList(),
                        items = emptyList(),
                        isLoading = false,
                        isRefreshing = false,
                        error = null,
                    )
                }
                return@launch
            }
            _uiState.update {
                it.copy(
                    isSignedIn = true,
                    isLoading = !isRefresh,
                    isRefreshing = isRefresh,
                    error = null,
                )
            }
            try {
                val (channels, feed) = coroutineScope {
                    val channelsDeferred = async {
                        runCatching { repository.fetchSubscribedChannels() }.getOrDefault(emptyList())
                    }
                    val feedDeferred = async { repository.fetchSubscriptions(null) }
                    channelsDeferred.await() to feedDeferred.await()
                }
                _uiState.update {
                    it.copy(
                        channels = channels,
                        items = feed.items,
                        continuation = feed.continuation,
                        isLoading = false,
                        isRefreshing = false,
                    )
                }
            } catch (e: Exception) {
                _uiState.update {
                    it.copy(
                        isLoading = false,
                        isRefreshing = false,
                        error = e.message ?: "Failed to load Subscriptions",
                    )
                }
            }
        }
    }

    fun loadMore() {
        val current = _uiState.value
        val token = current.continuation ?: return
        if (!current.isSignedIn || current.isLoadingMore || current.isLoading) return

        viewModelScope.launch {
            _uiState.update { it.copy(isLoadingMore = true) }
            try {
                val feed = repository.fetchSubscriptions(token)
                val seen = current.items.mapTo(HashSet()) { it.id }
                _uiState.update {
                    it.copy(
                        items = it.items + feed.items.filter { v -> seen.add(v.id) },
                        continuation = feed.continuation,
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
                    SubscriptionsViewModel(repository) as T
            }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SubscriptionsScreen(
    viewModel: SubscriptionsViewModel,
    onVideoClick: (AndroidVideoItem) -> Unit,
    onChannelClick: (String) -> Unit,
    onMoreClick: (AndroidVideoItem) -> Unit,
    onOpenSignIn: () -> Unit,
    bottomContentPadding: Dp = 0.dp,
    modifier: Modifier = Modifier,
) {
    val state by viewModel.uiState.collectAsState()
    val colors = YtTheme.colors
    var showAllChannelsSheet by remember { mutableStateOf(false) }

    if (!state.isSignedIn && !state.isLoading) {
        // Official YouTube Android signed-out Subscriptions prompt
        Column(
            modifier = modifier
                .fillMaxSize()
                .background(colors.background)
                .padding(horizontal = 32.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            Icon(
                imageVector = Icons.Outlined.Subscriptions,
                contentDescription = null,
                tint = colors.textPrimary,
                modifier = Modifier.size(88.dp),
            )
            Spacer(modifier = Modifier.height(20.dp))
            Text(
                text = "Don't miss new videos",
                color = colors.textPrimary,
                fontSize = 20.sp,
                fontWeight = FontWeight.Bold,
                textAlign = TextAlign.Center,
            )
            Spacer(modifier = Modifier.height(8.dp))
            Text(
                text = "Sign in to see updates from your favorite YouTube channels and browse your subscribed channel strip.",
                color = colors.textSecondary,
                fontSize = 14.sp,
                textAlign = TextAlign.Center,
                lineHeight = 20.sp,
            )
            Spacer(modifier = Modifier.height(22.dp))
            Button(
                onClick = onOpenSignIn,
                shape = CircleShape,
                colors = ButtonDefaults.buttonColors(
                    containerColor = colors.linkBlue,
                    contentColor = Color.Black,
                ),
            ) {
                Text(
                    text = "Sign in",
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.padding(horizontal = 12.dp),
                )
            }
        }
        return
    }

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
            val last = layout.visibleItemsInfo.lastOrNull()?.index ?: 0
            layout.totalItemsCount > 0 && last >= layout.totalItemsCount - 4
        }
    }
    LaunchedEffect(shouldLoadMore, state.continuation) {
        if (shouldLoadMore && state.continuation != null && !state.isLoadingMore) {
            viewModel.loadMore()
        }
    }

    val filtered = remember(state.items, state.selectedFilter) {
        when (state.selectedFilter) {
            SubsFilter.All -> state.items
            SubsFilter.Videos -> state.items.filter { !it.isShort && !it.isLive }
            SubsFilter.Shorts -> state.items.filter { it.isShort }
            SubsFilter.Live -> state.items.filter { it.isLive }
            SubsFilter.Unwatched -> state.items.filter { (it.watchedPercent ?: 0f) < 0.05f }
        }
    }
    val (shorts, videos) = remember(filtered) { filtered.partition { it.isShort } }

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
            // Authentic YouTube Android horizontal subscribed channels avatar strip + "All" button
            if (state.channels.isNotEmpty()) {
                item(key = "subs_channel_strip", span = { GridItemSpan(maxLineSpan) }) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 8.dp, bottom = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        LazyRow(
                            modifier = Modifier.weight(1f),
                            contentPadding = PaddingValues(start = 12.dp, end = 6.dp),
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            items(state.channels.take(18), key = { "subch_${it.id}" }) { ch ->
                                Column(
                                    modifier = Modifier
                                        .width(62.dp)
                                        .clickable { onChannelClick(ch.id) },
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                ) {
                                    Box {
                                        ChannelAvatar(
                                            url = ch.avatarUrl,
                                            channelName = ch.title,
                                            size = 54.dp,
                                            modifier = if (ch.isLive) {
                                                Modifier.border(2.dp, colors.liveRed, CircleShape)
                                            } else {
                                                Modifier
                                            },
                                        )
                                        if (ch.isLive) {
                                            Box(
                                                modifier = Modifier
                                                    .align(Alignment.BottomEnd)
                                                    .size(12.dp)
                                                    .clip(CircleShape)
                                                    .background(colors.background)
                                                    .padding(2.dp)
                                                    .clip(CircleShape)
                                                    .background(colors.liveRed),
                                            )
                                        }
                                    }
                                    Spacer(modifier = Modifier.height(5.dp))
                                    Text(
                                        text = ch.title,
                                        color = colors.textSecondary,
                                        fontSize = 11.sp,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            }
                        }
                        Box(
                            modifier = Modifier
                                .clickable { showAllChannelsSheet = true }
                                .padding(horizontal = 14.dp, vertical = 18.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = "All",
                                color = colors.linkBlue,
                                fontSize = 14.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                    }
                    HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
                }
            }

            item(key = "subs_filter_chips", span = { GridItemSpan(maxLineSpan) }) {
                YouTubeFilterChipRow(
                    chips = SubsFilter.entries.map { SimpleChip(it.label, it == state.selectedFilter) },
                    onChipClick = { idx -> viewModel.selectFilter(SubsFilter.entries[idx]) },
                )
            }

            when {
                state.isLoading && state.items.isEmpty() -> {
                    item(key = "subs_shimmer", span = { GridItemSpan(maxLineSpan) }) { FeedShimmerList(count = 4) }
                }

                state.error != null && state.items.isEmpty() -> {
                    item(key = "subs_error", span = { GridItemSpan(maxLineSpan) }) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(32.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Text("Couldn't load Subscriptions", color = colors.textPrimary, fontWeight = FontWeight.SemiBold)
                            Text(state.error ?: "", color = colors.textSecondary, fontSize = 13.sp, textAlign = TextAlign.Center)
                            OutlinedButton(onClick = { viewModel.refresh() }) { Text("Retry") }
                        }
                    }
                }

                else -> {
                    if (shorts.isNotEmpty() && state.selectedFilter != SubsFilter.Videos) {
                        item(key = "subs_shorts", span = { GridItemSpan(maxLineSpan) }) {
                            ShortsShelfSection(
                                shorts = shorts,
                                onShortClick = onVideoClick,
                                onMoreClick = onMoreClick,
                            )
                        }
                    }
                    items(videos, key = { "subv_${it.id}" }) { video ->
                        FullBleedVideoCard(
                            video = video,
                            onClick = { onVideoClick(video) },
                            onChannelClick = video.channelId?.let { cid -> { onChannelClick(cid) } },
                            onMoreClick = { onMoreClick(video) },
                        )
                    }
                    if (state.isLoadingMore) {
                        item(key = "subs_more", span = { GridItemSpan(maxLineSpan) }) {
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

    if (showAllChannelsSheet) {
        ModalBottomSheet(
            onDismissRequest = { showAllChannelsSheet = false },
            sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
            containerColor = colors.surfaceElevated,
            shape = RoundedCornerShape(topStart = 16.dp, topEnd = 16.dp),
        ) {
            Column(modifier = Modifier.fillMaxWidth().padding(bottom = 24.dp)) {
                Text(
                    text = "All subscriptions (${state.channels.size})",
                    color = colors.textPrimary,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                )
                LazyColumn(modifier = Modifier.fillMaxWidth()) {
                    items(state.channels, key = { "allch_${it.id}" }) { ch ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    showAllChannelsSheet = false
                                    onChannelClick(ch.id)
                                }
                                .padding(horizontal = 16.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            ChannelAvatar(url = ch.avatarUrl, channelName = ch.title, size = 40.dp)
                            Spacer(modifier = Modifier.width(14.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = ch.title,
                                    color = colors.textPrimary,
                                    fontSize = 15.sp,
                                    fontWeight = FontWeight.Medium,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                if (ch.subscribersText.isNotBlank()) {
                                    Text(
                                        text = ch.subscribersText,
                                        color = colors.textSecondary,
                                        fontSize = 12.sp,
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
