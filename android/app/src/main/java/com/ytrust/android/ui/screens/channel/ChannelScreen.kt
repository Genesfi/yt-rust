package com.ytrust.android.ui.screens.channel

import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.NotificationsNone
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ScrollableTabRow
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRowDefaults
import androidx.compose.material3.TabRowDefaults.tabIndicatorOffset
import androidx.compose.material3.Text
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
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewModelScope
import coil3.compose.AsyncImage
import com.ytrust.android.data.YtRepository
import com.ytrust.android.ui.components.ChannelAvatar
import com.ytrust.android.ui.components.CompactShimmerList
import com.ytrust.android.ui.components.CompactVideoCard
import com.ytrust.android.ui.components.SimpleChip
import com.ytrust.android.ui.components.YouTubeFilterChipRow
import com.ytrust.android.ui.screens.shorts.ChannelShortsLaunch
import com.ytrust.android.ui.theme.YtTheme
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.yt_core_ffi.AndroidChannelInfo
import uniffi.yt_core_ffi.AndroidFeedChip
import uniffi.yt_core_ffi.AndroidVideoItem

data class ChannelUiState(
    val channelId: String = "",
    val info: AndroidChannelInfo? = null,
    val videos: List<AndroidVideoItem> = emptyList(),
    val sortChips: List<AndroidFeedChip> = emptyList(),
    val selectedSortIndex: Int = 0,
    val selectedTabIndex: Int = 0,
    val continuation: String? = null,
    val isSubscribedLocal: Boolean = false,
    val notificationLevel: uniffi.yt_core_ffi.AndroidNotificationLevel =
        uniffi.yt_core_ffi.AndroidNotificationLevel.PERSONALIZED,
    val isSearchMode: Boolean = false,
    val searchQuery: String = "",
    val isLoading: Boolean = true,
    val isLoadingTab: Boolean = false,
    val isLoadingMore: Boolean = false,
    val error: String? = null,
)

class ChannelViewModel(
    private val repository: YtRepository,
    channelId: String,
) : ViewModel() {
    private val _uiState = MutableStateFlow(ChannelUiState(channelId = channelId))
    val uiState: StateFlow<ChannelUiState> = _uiState.asStateFlow()

    private var loadJob: kotlinx.coroutines.Job? = null
    var onErrorToast: ((String) -> Unit)? = null

    init {
        loadChannel(params = null, initial = true)
    }

    fun selectTab(index: Int) {
        val info = _uiState.value.info ?: return
        val tab = info.tabs.getOrNull(index) ?: return
        _uiState.update { it.copy(selectedTabIndex = index, isSearchMode = false, selectedSortIndex = 0) }
        loadChannel(params = tab.params, initial = false, requestedTabIndex = index)
    }

    fun selectSortChip(index: Int) {
        val chip = _uiState.value.sortChips.getOrNull(index) ?: return
        _uiState.update { it.copy(selectedSortIndex = index) }
        val cont = chip.continuation
        if (cont != null) {
            loadChannel(params = null, continuationOverride = cont, initial = false)
        } else if (chip.params != null) {
            loadChannel(params = chip.params, initial = false)
        }
    }

    fun toggleSearchMode(active: Boolean) {
        _uiState.update { it.copy(isSearchMode = active, searchQuery = if (!active) "" else it.searchQuery) }
        if (!active) {
            val tab = _uiState.value.info?.tabs?.getOrNull(_uiState.value.selectedTabIndex)
            loadChannel(params = tab?.params, initial = false)
        }
    }

    fun updateSearchQuery(q: String) {
        _uiState.update { it.copy(searchQuery = q) }
    }

    fun submitChannelSearch() {
        val q = _uiState.value.searchQuery.trim()
        if (q.isEmpty()) return
        viewModelScope.launch {
            _uiState.update { it.copy(isLoadingTab = true, error = null) }
            try {
                val page = repository.searchChannel(_uiState.value.channelId, q, null)
                _uiState.update {
                    it.copy(
                        videos = page.items,
                        continuation = page.continuation,
                        sortChips = emptyList(),
                        isLoadingTab = false,
                    )
                }
            } catch (e: Exception) {
                _uiState.update { it.copy(isLoadingTab = false, error = e.message) }
            }
        }
    }

    fun toggleSubscribe() {
        val prev = _uiState.value.isSubscribedLocal
        val next = !prev
        _uiState.update { it.copy(isSubscribedLocal = next) }
        viewModelScope.launch {
            try {
                repository.setSubscribe(_uiState.value.channelId, next)
            } catch (e: Exception) {
                _uiState.update { it.copy(isSubscribedLocal = prev) }
                onErrorToast?.invoke(e.message ?: "Failed to update subscription")
            }
        }
    }

    fun setNotificationLevel(level: uniffi.yt_core_ffi.AndroidNotificationLevel) {
        val notifs = _uiState.value.info?.notifications ?: return
        val params = when (level) {
            uniffi.yt_core_ffi.AndroidNotificationLevel.ALL -> notifs.allParams
            uniffi.yt_core_ffi.AndroidNotificationLevel.PERSONALIZED -> notifs.personalizedParams
            uniffi.yt_core_ffi.AndroidNotificationLevel.NONE -> notifs.noneParams
        } ?: return
        val prev = _uiState.value.notificationLevel
        _uiState.update { it.copy(notificationLevel = level) }
        viewModelScope.launch {
            try {
                repository.modifyChannelNotification(params)
            } catch (e: Exception) {
                _uiState.update { it.copy(notificationLevel = prev) }
                onErrorToast?.invoke(e.message ?: "Failed to update notifications")
            }
        }
    }

    fun retry() {
        val tab = _uiState.value.info?.tabs?.getOrNull(_uiState.value.selectedTabIndex)
        loadChannel(params = tab?.params, initial = _uiState.value.info == null)
    }

    private fun loadChannel(
        params: String?,
        continuationOverride: String? = null,
        initial: Boolean,
        requestedTabIndex: Int? = null,
    ) {
        loadJob?.cancel()
        loadJob = viewModelScope.launch {
            _uiState.update {
                it.copy(
                    isLoading = initial,
                    isLoadingTab = !initial,
                    error = null,
                )
            }
            try {
                val page = repository.fetchChannel(
                    channelId = _uiState.value.channelId,
                    params = params,
                    continuation = continuationOverride,
                )
                val info = if (page.info.tabs.isNotEmpty() || _uiState.value.info == null) {
                    page.info
                } else {
                    _uiState.value.info!!
                }
                val activeTabIdx = requestedTabIndex ?: if (initial || page.info.tabs.isNotEmpty()) {
                    info.tabs.indexOfFirst { it.selected }.takeIf { it >= 0 }
                } else {
                    null
                } ?: _uiState.value.selectedTabIndex
                _uiState.update {
                    it.copy(
                        info = info,
                        isSubscribedLocal = if (initial) info.isSubscribed else it.isSubscribedLocal,
                        notificationLevel = if (initial) info.notifications.level else it.notificationLevel,
                        videos = page.feed.items.distinctBy { v -> v.id },
                        sortChips = if (page.feed.chips.isNotEmpty()) page.feed.chips else if (continuationOverride != null) it.sortChips else emptyList(),
                        selectedTabIndex = activeTabIdx,
                        continuation = page.feed.continuation,
                        isLoading = false,
                        isLoadingTab = false,
                    )
                }
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (e: Exception) {
                _uiState.update {
                    it.copy(
                        isLoading = false,
                        isLoadingTab = false,
                        error = e.message ?: "Failed to load channel",
                    )
                }
            }
        }
    }

    fun loadMore() {
        val current = _uiState.value
        val token = current.continuation ?: return
        if (current.isLoadingMore || current.isLoading || current.isLoadingTab) return

        viewModelScope.launch {
            _uiState.update { it.copy(isLoadingMore = true) }
            try {
                val feed = if (current.isSearchMode && current.searchQuery.isNotBlank()) {
                    repository.searchChannel(current.channelId, current.searchQuery, token)
                } else {
                    repository.fetchChannel(current.channelId, null, token).feed
                }
                val seen = current.videos.mapTo(HashSet()) { it.id }
                _uiState.update {
                    it.copy(
                        videos = it.videos + feed.items.filter { v -> seen.add(v.id) },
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
        fun factory(repository: YtRepository, channelId: String): ViewModelProvider.Factory =
            object : ViewModelProvider.Factory {
                @Suppress("UNCHECKED_CAST")
                override fun <T : ViewModel> create(modelClass: Class<T>): T =
                    ChannelViewModel(repository, channelId) as T
            }
    }
}

@Composable
fun ChannelScreen(
    viewModel: ChannelViewModel,
    onBack: () -> Unit,
    onVideoClick: (AndroidVideoItem) -> Unit,
    onShortClick: (ChannelShortsLaunch) -> Unit = { onVideoClick(it.tappedItem) },
    onMoreClick: (AndroidVideoItem) -> Unit,
    onShareChannel: (String) -> Unit,
    bottomContentPadding: Dp = 0.dp,
    modifier: Modifier = Modifier,
) {
    val state by viewModel.uiState.collectAsState()
    val colors = YtTheme.colors
    val context = LocalContext.current
    val listState = rememberLazyListState()
    val shortsColumns = if (LocalConfiguration.current.screenWidthDp >= 600) 5 else 3
    val searchFocusRequester = remember { FocusRequester() }

    LaunchedEffect(viewModel, context) {
        viewModel.onErrorToast = { msg ->
            Toast.makeText(context, msg, Toast.LENGTH_SHORT).show()
        }
    }
    LaunchedEffect(state.isSearchMode) {
        if (state.isSearchMode) {
            runCatching { searchFocusRequester.requestFocus() }
        }
    }
    BackHandler(enabled = state.isSearchMode) {
        viewModel.toggleSearchMode(false)
    }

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

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(colors.background)
            .statusBarsPadding(),
    ) {
        // Channel TopBar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(54.dp)
                .padding(horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(
                onClick = {
                    if (state.isSearchMode) viewModel.toggleSearchMode(false) else onBack()
                },
            ) {
                Icon(
                    imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                    contentDescription = "Back",
                    tint = colors.textPrimary,
                )
            }

            if (state.isSearchMode) {
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .height(36.dp)
                        .clip(CircleShape)
                        .background(colors.surfaceVariant)
                        .padding(horizontal = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    BasicTextField(
                        value = state.searchQuery,
                        onValueChange = { viewModel.updateSearchQuery(it) },
                        singleLine = true,
                        textStyle = TextStyle(color = colors.textPrimary, fontSize = 14.sp),
                        cursorBrush = SolidColor(colors.textPrimary),
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                        keyboardActions = KeyboardActions(onSearch = { viewModel.submitChannelSearch() }),
                        modifier = Modifier
                            .weight(1f)
                            .focusRequester(searchFocusRequester),
                        decorationBox = { inner ->
                            if (state.searchQuery.isEmpty()) {
                                Text("Search in channel", color = colors.textSecondary, fontSize = 14.sp)
                            }
                            inner()
                        },
                    )
                    if (state.searchQuery.isNotEmpty()) {
                        Icon(
                            imageVector = Icons.Filled.Close,
                            contentDescription = "Clear",
                            tint = colors.textSecondary,
                            modifier = Modifier
                                .size(18.dp)
                                .clickable { viewModel.updateSearchQuery("") },
                        )
                    }
                }
                Spacer(modifier = Modifier.width(8.dp))
            } else {
                Text(
                    text = state.info?.name ?: "",
                    color = colors.textPrimary,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                IconButton(onClick = { viewModel.toggleSearchMode(true) }) {
                    Icon(
                        imageVector = Icons.Filled.Search,
                        contentDescription = "Search channel",
                        tint = colors.textPrimary,
                    )
                }
                IconButton(onClick = { onShareChannel("https://www.youtube.com/channel/${state.channelId}") }) {
                    Icon(
                        imageVector = Icons.Outlined.Share,
                        contentDescription = "Share channel",
                        tint = colors.textPrimary,
                    )
                }
            }
        }

        if (state.isLoading && state.info == null) {
            CompactShimmerList(count = 6)
            return@Column
        }

        LazyColumn(
            state = listState,
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(bottom = bottomContentPadding + 16.dp),
        ) {
            val info = state.info
            if (info != null && !state.isSearchMode) {
                item(key = "channel_header") {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 12.dp),
                    ) {
                        // Modern YouTube Android rounded channel banner
                        if (!info.bannerUrl.isNullOrBlank()) {
                            AsyncImage(
                                model = info.bannerUrl,
                                contentDescription = null,
                                contentScale = ContentScale.Crop,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .aspectRatio(16f / 4.2f)
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(colors.surfaceVariant),
                            )
                            Spacer(modifier = Modifier.height(14.dp))
                        }

                        // Avatar + Name + Handle + Subscribers
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            ChannelAvatar(
                                url = info.avatarUrl,
                                channelName = info.name,
                                size = 70.dp,
                            )
                            Spacer(modifier = Modifier.width(14.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = info.name,
                                    color = colors.textPrimary,
                                    fontSize = 22.sp,
                                    fontWeight = FontWeight.ExtraBold,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                if (info.handle.isNotBlank()) {
                                    Text(
                                        text = info.handle,
                                        color = colors.textPrimary,
                                        fontSize = 13.sp,
                                        fontWeight = FontWeight.Medium,
                                    )
                                }
                                if (info.subscribersText.isNotBlank()) {
                                    Text(
                                        text = info.subscribersText,
                                        color = colors.textSecondary,
                                        fontSize = 12.sp,
                                    )
                                }
                            }
                        }

                        Spacer(modifier = Modifier.height(14.dp))

                        // Full-width YouTube Android Subscribe pill button + Bell menu
                        var showBellMenu by remember { mutableStateOf(false) }
                        Box(modifier = Modifier.fillMaxWidth()) {
                            Button(
                                onClick = {
                                    if (state.isSubscribedLocal) {
                                        showBellMenu = true
                                    } else {
                                        viewModel.toggleSubscribe()
                                    }
                                },
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(38.dp),
                                shape = CircleShape,
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = if (state.isSubscribedLocal) colors.surfaceVariant else colors.chipSelectedBg,
                                    contentColor = if (state.isSubscribedLocal) colors.textPrimary else colors.chipSelectedText,
                                ),
                                contentPadding = PaddingValues(0.dp),
                            ) {
                                if (state.isSubscribedLocal) {
                                    Icon(
                                        imageVector = Icons.Filled.NotificationsNone,
                                        contentDescription = null,
                                        modifier = Modifier.size(18.dp),
                                    )
                                    Spacer(modifier = Modifier.width(6.dp))
                                    Text("Subscribed", fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                                } else {
                                    Text("Subscribe", fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                                }
                            }
                            androidx.compose.material3.DropdownMenu(
                                expanded = showBellMenu,
                                onDismissRequest = { showBellMenu = false },
                                containerColor = colors.surfaceElevated,
                            ) {
                                if (info.notifications.allParams != null) {
                                    androidx.compose.material3.DropdownMenuItem(
                                        text = { Text("All notifications", color = colors.textPrimary) },
                                        onClick = {
                                            showBellMenu = false
                                            viewModel.setNotificationLevel(uniffi.yt_core_ffi.AndroidNotificationLevel.ALL)
                                        },
                                    )
                                }
                                if (info.notifications.personalizedParams != null) {
                                    androidx.compose.material3.DropdownMenuItem(
                                        text = { Text("Personalized", color = colors.textPrimary) },
                                        onClick = {
                                            showBellMenu = false
                                            viewModel.setNotificationLevel(uniffi.yt_core_ffi.AndroidNotificationLevel.PERSONALIZED)
                                        },
                                    )
                                }
                                if (info.notifications.noneParams != null) {
                                    androidx.compose.material3.DropdownMenuItem(
                                        text = { Text("None", color = colors.textPrimary) },
                                        onClick = {
                                            showBellMenu = false
                                            viewModel.setNotificationLevel(uniffi.yt_core_ffi.AndroidNotificationLevel.NONE)
                                        },
                                    )
                                }
                                androidx.compose.material3.DropdownMenuItem(
                                    text = { Text("Unsubscribe", color = colors.ytRed) },
                                    onClick = {
                                        showBellMenu = false
                                        viewModel.toggleSubscribe()
                                    },
                                )
                            }
                        }
                        Spacer(modifier = Modifier.height(8.dp))
                    }
                }

                // Channel tabs (Home, Videos, Shorts, Live, Playlists, Posts)
                if (info.tabs.isNotEmpty()) {
                    item(key = "channel_tabs") {
                        ScrollableTabRow(
                            selectedTabIndex = state.selectedTabIndex.coerceIn(0, info.tabs.lastIndex),
                            containerColor = colors.background,
                            contentColor = colors.textPrimary,
                            edgePadding = 12.dp,
                            indicator = { tabPositions ->
                                val idx = state.selectedTabIndex.coerceIn(0, tabPositions.lastIndex)
                                TabRowDefaults.SecondaryIndicator(
                                    modifier = Modifier.tabIndicatorOffset(tabPositions[idx]),
                                    height = 2.dp,
                                    color = colors.textPrimary,
                                )
                            },
                            divider = { HorizontalDivider(thickness = 0.5.dp, color = colors.divider) },
                        ) {
                            info.tabs.forEachIndexed { idx, tab ->
                                val selected = idx == state.selectedTabIndex
                                Tab(
                                    selected = selected,
                                    onClick = { viewModel.selectTab(idx) },
                                    text = {
                                        Text(
                                            text = tab.title,
                                            color = if (selected) colors.textPrimary else colors.textSecondary,
                                            fontSize = 14.sp,
                                            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                                        )
                                    },
                                )
                            }
                        }
                    }
                }
            }

            if (state.sortChips.isNotEmpty()) {
                item(key = "channel_sort_chips") {
                    YouTubeFilterChipRow(
                        chips = state.sortChips.mapIndexed { idx, c ->
                            SimpleChip(c.title, idx == state.selectedSortIndex)
                        },
                        onChipClick = { viewModel.selectSortChip(it) },
                    )
                }
            }

            when {
                state.isLoadingTab -> {
                    item(key = "tab_shimmer") { CompactShimmerList(count = 5) }
                }

                state.error != null && state.videos.isEmpty() -> {
                    item(key = "ch_err") {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(32.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Text("Failed to load channel content", color = colors.textPrimary)
                            Text(state.error ?: "", color = colors.textSecondary, fontSize = 12.sp)
                            Button(onClick = { viewModel.retry() }) { Text("Retry") }
                        }
                    }
                }

                else -> {
                    val activeTab = state.info?.tabs?.getOrNull(state.selectedTabIndex)
                    val isOnShortsTab = !state.isSearchMode &&
                        activeTab?.title?.equals("Shorts", ignoreCase = true) == true
                    val handleVideoClick: (AndroidVideoItem) -> Unit = { video ->
                        val chInfo = state.info
                        val isPlaylistOrMix = !video.playlistBrowseId.isNullOrBlank() ||
                            !video.mixPlaylistId.isNullOrBlank()
                        if ((video.isShort || isOnShortsTab) && !isPlaylistOrMix) {
                            val shortsTabParams = chInfo?.tabs
                                ?.firstOrNull { it.title.equals("Shorts", ignoreCase = true) }
                                ?.params
                            val channelShorts = if (isOnShortsTab) {
                                state.videos.filter {
                                    it.playlistBrowseId.isNullOrBlank() &&
                                        it.mixPlaylistId.isNullOrBlank()
                                }
                            } else {
                                state.videos.filter {
                                    (it.isShort || it.id == video.id) &&
                                        it.playlistBrowseId.isNullOrBlank() &&
                                        it.mixPlaylistId.isNullOrBlank()
                                }
                            }
                            onShortClick(
                                ChannelShortsLaunch(
                                    tappedItem = video,
                                    channelId = state.channelId,
                                    channelName = chInfo?.name.orEmpty(),
                                    items = channelShorts,
                                    continuation = if (isOnShortsTab || state.isSearchMode) {
                                        state.continuation
                                    } else {
                                        null
                                    },
                                    shortsTabParams = if (isOnShortsTab || state.isSearchMode) {
                                        null
                                    } else {
                                        shortsTabParams
                                    },
                                    searchQuery = if (state.isSearchMode) {
                                        state.searchQuery.trim().takeIf { it.isNotEmpty() }
                                    } else {
                                        null
                                    },
                                    fromShortsTab = isOnShortsTab,
                                ),
                            )
                        } else {
                            onVideoClick(video)
                        }
                    }

                    if (isOnShortsTab) {
                        val rows = state.videos.chunked(shortsColumns)
                        items(
                            items = rows,
                            key = { row -> "chs_row_${row.first().id}" },
                        ) { rowItems ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(bottom = 2.dp),
                                horizontalArrangement = Arrangement.spacedBy(2.dp),
                            ) {
                                rowItems.forEach { video ->
                                    ChannelShortGridTile(
                                        video = video,
                                        onClick = { handleVideoClick(video) },
                                        onMoreClick = { onMoreClick(video) },
                                        modifier = Modifier.weight(1f),
                                    )
                                }
                                repeat((shortsColumns - rowItems.size).coerceAtLeast(0)) {
                                    Spacer(modifier = Modifier.weight(1f))
                                }
                            }
                        }
                    } else {
                        items(state.videos, key = { "chv_${it.id}" }) { video ->
                            CompactVideoCard(
                                video = video,
                                onClick = { handleVideoClick(video) },
                                onMoreClick = { onMoreClick(video) },
                                showChannel = false,
                            )
                        }
                    }
                    if (state.isLoadingMore) {
                        item(key = "ch_more") {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(20.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                CircularProgressIndicator(
                                    color = colors.textSecondary,
                                    strokeWidth = 2.dp,
                                    modifier = Modifier.size(24.dp),
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ChannelShortGridTile(
    video: AndroidVideoItem,
    onClick: () -> Unit,
    onMoreClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = YtTheme.colors
    Box(
        modifier = modifier
            .aspectRatio(9f / 16f)
            .background(colors.surfaceVariant)
            .clickable(onClick = onClick),
    ) {
        AsyncImage(
            model = video.thumbnailUrl,
            contentDescription = video.title,
            contentScale = ContentScale.Crop,
            modifier = Modifier.fillMaxSize(),
        )
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(
                    Brush.verticalGradient(
                        0.58f to Color.Transparent,
                        1.0f to Color(0xCC000000),
                    ),
                ),
        )
        if (video.isLive) {
            Box(
                modifier = Modifier
                    .align(Alignment.TopStart)
                    .padding(6.dp)
                    .clip(RoundedCornerShape(4.dp))
                    .background(colors.liveRed)
                    .padding(horizontal = 5.dp, vertical = 2.dp),
            ) {
                Text(
                    text = "LIVE",
                    color = Color.White,
                    fontSize = 10.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
        }
        Box(
            modifier = Modifier
                .align(Alignment.TopEnd)
                .size(32.dp)
                .clickable(onClick = onMoreClick),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = Icons.Filled.MoreVert,
                contentDescription = "Options",
                tint = Color.White,
                modifier = Modifier.size(18.dp),
            )
        }
        val overlayLabel = video.viewsText.ifBlank { video.title }
        if (overlayLabel.isNotBlank()) {
            Text(
                text = overlayLabel,
                color = Color.White,
                fontSize = 12.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = if (video.viewsText.isNotBlank()) 1 else 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .padding(horizontal = 8.dp, vertical = 7.dp),
            )
        }
    }
}
