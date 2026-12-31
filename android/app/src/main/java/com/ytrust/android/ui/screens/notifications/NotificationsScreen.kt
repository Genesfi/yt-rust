package com.ytrust.android.ui.screens.notifications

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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.outlined.NotificationsNone
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import com.ytrust.android.data.YtRepository
import com.ytrust.android.ui.components.ChannelAvatar
import com.ytrust.android.ui.components.CompactShimmerList
import com.ytrust.android.ui.components.SimpleChip
import com.ytrust.android.ui.components.YouTubeFilterChipRow
import com.ytrust.android.ui.theme.YtTheme
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.yt_core_ffi.AndroidNotificationKind
import uniffi.yt_core_ffi.AndroidNotificationItem
import uniffi.yt_core_ffi.AndroidVideoItem

private enum class BellFilter(val label: String) {
    ALL("All"), LIVE("Live"), VIDEOS("Videos"), MEMBERS("Members"),
    COMMENTS("Comments"), MENTIONS("Mentions"), REPLIES("Replies");

    fun matches(item: AndroidNotificationItem): Boolean = when (this) {
        ALL -> true
        LIVE -> item.isLive
        VIDEOS -> !item.isLive && item.kind == AndroidNotificationKind.REGULAR &&
            item.videoId != null && !COMMENTS.matches(item)
        MEMBERS -> item.kind == AndroidNotificationKind.MEMBERS
        COMMENTS -> item.kind == AndroidNotificationKind.REPLY ||
            item.message.substringBefore(':').let {
                it.contains("comment", ignoreCase = true) || it.contains("komentar", ignoreCase = true)
            }
        MENTIONS -> item.kind == AndroidNotificationKind.MENTION
        REPLIES -> item.kind == AndroidNotificationKind.REPLY
    }
}

data class NotificationsUiState(
    val isSignedIn: Boolean = true,
    val items: List<AndroidNotificationItem> = emptyList(),
    val selectedFilter: Int = 0,
    val isLoading: Boolean = true,
    val isRefreshing: Boolean = false,
    val error: String? = null,
)

class NotificationsViewModel(private val repository: YtRepository) : ViewModel() {
    private val _uiState = MutableStateFlow(NotificationsUiState())
    val uiState: StateFlow<NotificationsUiState> = _uiState.asStateFlow()

    init {
        load(refresh = false)
    }

    fun selectFilter(idx: Int) {
        _uiState.update { it.copy(selectedFilter = idx) }
    }

    fun markRead(item: AndroidNotificationItem) {
        if (item.read) return
        _uiState.update { st ->
            st.copy(
                items = st.items.map { n ->
                    if (n.videoId == item.videoId && n.message == item.message) n.copy(read = true) else n
                },
            )
        }
        item.videoId?.let { repository.markNotificationIdsSeen(listOf(it)) }
    }

    fun load(refresh: Boolean, onSeenCleared: () -> Unit = {}) {
        viewModelScope.launch {
            val signed = repository.isSignedIn()
            _uiState.update { it.copy(isSignedIn = signed) }
            if (!signed) {
                _uiState.update { it.copy(isLoading = false, isRefreshing = false, items = emptyList()) }
                return@launch
            }
            if (!refresh && _uiState.value.items.isEmpty()) {
                val cached = repository.loadCachedNotifications()
                if (cached != null && cached.items.isNotEmpty()) {
                    _uiState.update {
                        it.copy(items = cached.items, isLoading = false, isRefreshing = true)
                    }
                }
            }
            _uiState.update { st ->
                if (st.items.isEmpty() && !refresh) st.copy(isLoading = true, error = null)
                else st.copy(isRefreshing = true, error = null)
            }
            try {
                val page = repository.fetchNotifications()
                val fetchedIds = page.items.mapNotNull { it.videoId }
                repository.markNotificationIdsSeen(fetchedIds)
                _uiState.update {
                    it.copy(
                        items = page.items,
                        isLoading = false,
                        isRefreshing = false,
                        error = null,
                    )
                }
                val seenTok = page.seenToken
                if (!seenTok.isNullOrBlank()) {
                    runCatching { repository.markNotificationsSeen(seenTok) }
                }
                onSeenCleared()
            } catch (e: Exception) {
                _uiState.update { st ->
                    st.copy(
                        isLoading = false,
                        isRefreshing = false,
                        error = if (st.items.isEmpty()) (e.message ?: "Failed to load notifications") else st.error,
                    )
                }
            }
        }
    }

    companion object {
        fun factory(repository: YtRepository): ViewModelProvider.Factory =
            object : ViewModelProvider.Factory {
                @Suppress("UNCHECKED_CAST")
                override fun <T : ViewModel> create(modelClass: Class<T>): T =
                    NotificationsViewModel(repository) as T
            }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NotificationsScreen(
    repository: YtRepository,
    onBack: () -> Unit,
    onPlayVideo: (AndroidVideoItem) -> Unit,
    onOpenChannel: (String) -> Unit,
    onOpenSignIn: () -> Unit,
    onSeenCleared: () -> Unit,
    showTopBar: Boolean = false,
    bottomContentPadding: Dp = 0.dp,
    viewModel: NotificationsViewModel = viewModel(factory = NotificationsViewModel.factory(repository)),
) {
    val colors = YtTheme.colors
    val ui by viewModel.uiState.collectAsState()
    val isSignedIn = ui.isSignedIn
    val items = ui.items
    val selectedFilter = ui.selectedFilter
    val isLoading = ui.isLoading
    val isRefreshing = ui.isRefreshing
    val error = ui.error

    fun load(refresh: Boolean) {
        viewModel.load(refresh = refresh, onSeenCleared = onSeenCleared)
    }

    LaunchedEffect(Unit) {
        if (items.isEmpty()) load(refresh = false)
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(colors.background)
            .then(if (showTopBar) Modifier.statusBarsPadding() else Modifier),
    ) {
        if (showTopBar) {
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
                    text = "Notifications",
                    color = colors.textPrimary,
                    fontSize = 19.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
            HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
        }

        if (!isSignedIn && !isLoading) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(32.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                Icon(
                    imageVector = Icons.Outlined.NotificationsNone,
                    contentDescription = null,
                    tint = colors.textPrimary,
                    modifier = Modifier.size(80.dp),
                )
                Spacer(modifier = Modifier.height(16.dp))
                Text(
                    text = "Your notifications live here",
                    color = colors.textPrimary,
                    fontSize = 19.sp,
                    fontWeight = FontWeight.Bold,
                    textAlign = TextAlign.Center,
                )
                Spacer(modifier = Modifier.height(8.dp))
                Text(
                    text = "Sign in to receive upload alerts and live notifications from your subscribed channels.",
                    color = colors.textSecondary,
                    fontSize = 14.sp,
                    textAlign = TextAlign.Center,
                )
                Spacer(modifier = Modifier.height(20.dp))
                Button(
                    onClick = onOpenSignIn,
                    shape = CircleShape,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = colors.linkBlue,
                        contentColor = Color.Black,
                    ),
                ) {
                    Text("Sign in", fontWeight = FontWeight.SemiBold)
                }
            }
            return@Column
        }

        val filters = remember(items) {
            BellFilter.entries.map { filter -> items.filter(filter::matches) }
        }
        val filteredItems = filters[selectedFilter]

        PullToRefreshBox(
            isRefreshing = isRefreshing,
            onRefresh = { load(refresh = true) },
            modifier = Modifier.fillMaxSize(),
        ) {
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(bottom = bottomContentPadding + 16.dp),
            ) {
                item(key = "notif_chips") {
                    YouTubeFilterChipRow(
                        chips = BellFilter.entries.mapIndexed { idx, filter ->
                            SimpleChip("${filter.label} (${filters[idx].size})", idx == selectedFilter)
                        },
                        onChipClick = { viewModel.selectFilter(it) },
                    )
                }
                when {
                    isLoading && items.isEmpty() -> {
                        item(key = "notif_shimmer") { CompactShimmerList(count = 7) }
                    }

                    error != null && items.isEmpty() -> {
                        item(key = "notif_err") {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(32.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Text("Failed to load notifications", color = colors.textPrimary)
                                Text(error ?: "", color = colors.textSecondary, fontSize = 13.sp)
                                Button(onClick = { load(refresh = true) }) { Text("Retry") }
                            }
                        }
                    }

                    filteredItems.isEmpty() -> {
                        item(key = "notif_empty") {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(48.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text("No notifications yet", color = colors.textSecondary)
                            }
                        }
                    }

                    else -> {
                        var lastSection: String? = null
                        filteredItems.forEachIndexed { idx, item ->
                            val sec = item.section ?: when {
                                idx == 0 -> "Important"
                                item.sentTimeText.contains("day", ignoreCase = true) ||
                                    item.sentTimeText.contains("week", ignoreCase = true) ||
                                    item.sentTimeText.contains("hari", ignoreCase = true) -> "Earlier"
                                else -> "Today"
                            }
                            if (sec != lastSection) {
                                lastSection = sec
                                item(key = "sec_${idx}_$sec") {
                                    Text(
                                        text = sec,
                                        color = colors.textSecondary,
                                        fontSize = 13.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                                    )
                                }
                            }
                            item(key = "notif_${idx}_${item.videoId}_${item.sentTimeText}") {
                                NotificationRow(
                                    item = item,
                                    onClick = {
                                        val vid = item.videoId
                                        val cid = item.channelId
                                        if (!item.read) {
                                            viewModel.markRead(item)
                                        }
                                        if (!vid.isNullOrBlank()) {
                                            onPlayVideo(
                                                AndroidVideoItem(
                                                    id = vid,
                                                    title = item.message,
                                                    channel = "",
                                                    channelId = cid,
                                                    channelAvatarUrl = item.channelAvatarUrl,
                                                    viewsText = "",
                                                    publishedText = item.sentTimeText,
                                                    durationText = if (item.isLive) "LIVE" else "",
                                                    thumbnailUrl = item.videoThumbnailUrl
                                                        ?: "https://i.ytimg.com/vi/$vid/hqdefault.jpg",
                                                    isLive = item.isLive,
                                                    isShort = false,
                                                    isUpcoming = false,
                                                    upcomingText = "",
                                                    isMembersOnly = item.kind == AndroidNotificationKind.MEMBERS,
                                                    watchedPercent = null,
                                                    playlistBrowseId = null,
                                                    mixPlaylistId = null,
                                                    playlistSetVideoId = null,
                                                    notInterestedToken = null,
                                                    dontRecommendChannelToken = null,
                                                ),
                                            )
                                        } else if (!cid.isNullOrBlank()) {
                                            onOpenChannel(cid)
                                        }
                                    },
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
private fun NotificationRow(
    item: AndroidNotificationItem,
    onClick: () -> Unit,
) {
    val colors = YtTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 10.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Box(
            modifier = Modifier
                .width(12.dp)
                .padding(top = 14.dp),
            contentAlignment = Alignment.Center,
        ) {
            if (!item.read) {
                Box(
                    modifier = Modifier
                        .size(6.dp)
                        .clip(CircleShape)
                        .background(colors.linkBlue),
                )
            }
        }
        ChannelAvatar(
            url = item.channelAvatarUrl,
            channelName = item.message,
            size = 40.dp,
        )
        Spacer(modifier = Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = item.message,
                color = colors.textPrimary,
                fontSize = 14.sp,
                lineHeight = 19.sp,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
            )
            if (item.sentTimeText.isNotBlank()) {
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = item.sentTimeText,
                    color = colors.textSecondary,
                    fontSize = 12.sp,
                )
            }
        }
        if (!item.videoThumbnailUrl.isNullOrBlank()) {
            Spacer(modifier = Modifier.width(10.dp))
            Box(
                modifier = Modifier
                    .width(96.dp)
                    .aspectRatio(16f / 9f)
                    .clip(RoundedCornerShape(6.dp))
                    .background(colors.surfaceVariant),
            ) {
                AsyncImage(
                    model = item.videoThumbnailUrl,
                    contentDescription = null,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize(),
                )
            }
        }
    }
}
