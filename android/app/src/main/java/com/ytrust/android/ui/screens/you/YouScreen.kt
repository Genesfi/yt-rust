package com.ytrust.android.ui.screens.you

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.automirrored.outlined.PlaylistPlay
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.AutoAwesome
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.ContentCut
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.outlined.AccountCircle
import androidx.compose.material.icons.outlined.BugReport
import androidx.compose.material.icons.outlined.DarkMode
import androidx.compose.material.icons.outlined.DeleteOutline
import androidx.compose.material.icons.outlined.FastForward
import androidx.compose.material.icons.outlined.HighQuality
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.Language
import androidx.compose.material.icons.outlined.Public
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.SwitchAccount
import androidx.compose.material.icons.outlined.ThumbUp
import androidx.compose.material.icons.outlined.Tune
import androidx.compose.material.icons.outlined.Tv
import androidx.compose.material.icons.outlined.WatchLater
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.Surface
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewModelScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import com.ytrust.android.BuildConfig
import com.ytrust.android.data.AndroidUpdateInfo
import com.ytrust.android.data.AndroidUpdater
import com.ytrust.android.data.InstallApkResult
import com.ytrust.android.data.UpdateChannel
import com.ytrust.android.data.YtRepository
import java.io.File
import com.ytrust.android.diag.AndroidDiagnostics
import com.ytrust.android.diag.AndroidDiagnosticsSnapshot
import com.ytrust.android.diag.HealthLevel
import com.ytrust.android.player.YtPlayerController
import com.ytrust.android.ui.components.ChannelAvatar
import com.ytrust.android.ui.components.CreatePlaylistDialog
import com.ytrust.android.ui.components.SimpleChip
import com.ytrust.android.ui.components.YouTubeFilterChipRow
import com.ytrust.android.ui.screens.library.StackedPlaylistRow
import com.ytrust.android.ui.theme.YtTheme
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import uniffi.yt_core_ffi.AndroidAccountInfo
import uniffi.yt_core_ffi.AndroidAiCutConfig
import uniffi.yt_core_ffi.AndroidAiCutPreset
import uniffi.yt_core_ffi.AndroidAiProvider
import uniffi.yt_core_ffi.AndroidAutoCutConfig
import uniffi.yt_core_ffi.AndroidAutoCutMode
import uniffi.yt_core_ffi.AndroidAutoCutPreset
import uniffi.yt_core_ffi.AndroidPlaylistSummary
import uniffi.yt_core_ffi.AndroidSponsorCategory
import uniffi.yt_core_ffi.AndroidTvDeviceCode
import uniffi.yt_core_ffi.AndroidTvPollStatus
import uniffi.yt_core_ffi.AndroidVideoItem

data class YouUiState(
    val isSignedIn: Boolean = false,
    val tvLinked: Boolean = false,
    val accountInfo: AndroidAccountInfo? = null,
    val historyItems: List<AndroidVideoItem> = emptyList(),
    val playlists: List<AndroidPlaylistSummary> = emptyList(),
    val isLoadingHistory: Boolean = false,
    val isLoadingPlaylists: Boolean = false,
    val isRefreshing: Boolean = false,
)

class YouViewModel(
    private val repository: YtRepository,
) : ViewModel() {
    private val _state = MutableStateFlow(YouUiState())
    val state: StateFlow<YouUiState> = _state.asStateFlow()

    private var lastLoadedAtMs: Long = 0L
    private var loadJob: Job? = null

    init {
        // Keep recently watched regular videos at the front of the You tab strip immediately.
        viewModelScope.launch {
            repository.recentWatchedVideos.collect { recent ->
                if (recent.isNotEmpty()) {
                    _state.update { cur ->
                        val merged = (recent + cur.historyItems).distinctBy { it.id }
                        cur.copy(historyItems = merged)
                    }
                }
            }
        }
        loadLibrary(force = true)
    }

    fun refreshIfStale(maxAgeMs: Long = 15_000L) {
        val now = System.currentTimeMillis()
        if (now - lastLoadedAtMs >= maxAgeMs || _state.value.historyItems.isEmpty()) {
            loadLibrary(force = false)
        }
    }

    fun refresh() {
        loadLibrary(force = true, isRefresh = true)
    }

    fun loadLibrary(force: Boolean = true, isRefresh: Boolean = false) {
        if (!force && loadJob?.isActive == true) return
        loadJob?.cancel()
        loadJob = viewModelScope.launch {
            if (isRefresh) {
                _state.update { it.copy(isRefreshing = true) }
            }
            val tv = runCatching { repository.isTvLinked() }.getOrDefault(false)
            val signed = repository.isSignedIn()
            if (!signed) {
                lastLoadedAtMs = System.currentTimeMillis()
                _state.value = YouUiState(isSignedIn = false, tvLinked = tv)
                return@launch
            }
            _state.update { it.copy(isSignedIn = true, tvLinked = tv) }

            // 1. Instantly hydrate History from disk/memory cache (0 ms) so UI never stalls blank.
            if (_state.value.historyItems.isEmpty()) {
                val cachedHist = runCatching { repository.loadCachedHistory() }.getOrDefault(emptyList())
                if (cachedHist.isNotEmpty()) {
                    _state.update { it.copy(historyItems = cachedHist) }
                } else {
                    _state.update { it.copy(isLoadingHistory = true) }
                }
            }

            lastLoadedAtMs = System.currentTimeMillis()

            // 2. Fetch History, Account Info, and Playlists independently so History renders immediately
            // without waiting on account info or 100+ playlist thumbnails.
            val histJob = launch {
                val fresh = runCatching { repository.fetchHistory() }.getOrNull()
                _state.update { cur ->
                    val localRecent = repository.recentWatchedVideos.value
                    val freshItems = fresh?.items.orEmpty()
                    val merged = when {
                        freshItems.isNotEmpty() && isRefresh -> (freshItems + localRecent).distinctBy { it.id }
                        freshItems.isNotEmpty() -> (localRecent + freshItems).distinctBy { it.id }
                        else -> cur.historyItems
                    }
                    cur.copy(historyItems = merged, isLoadingHistory = false)
                }
            }
            val accJob = launch {
                val acc = runCatching { repository.fetchAccountInfo() }.getOrNull()
                if (acc != null) {
                    _state.update { it.copy(accountInfo = acc) }
                }
            }
            val plsJob = launch {
                if (_state.value.playlists.isEmpty()) {
                    _state.update { it.copy(isLoadingPlaylists = true) }
                }
                val pls = runCatching { repository.fetchPlaylists() }.getOrNull()
                _state.update { cur ->
                    cur.copy(
                        playlists = pls ?: cur.playlists,
                        isLoadingPlaylists = false,
                    )
                }
            }
            histJob.join()
            accJob.join()
            plsJob.join()
            if (isRefresh) {
                _state.update { it.copy(isRefreshing = false) }
            }
        }
    }

    fun setTvLinked(linked: Boolean) {
        _state.update { it.copy(tvLinked = linked) }
    }

    fun clearOnSignOut() {
        loadJob?.cancel()
        lastLoadedAtMs = 0L
        _state.value = YouUiState()
    }

    companion object {
        fun factory(repository: YtRepository): ViewModelProvider.Factory =
            object : ViewModelProvider.Factory {
                @Suppress("UNCHECKED_CAST")
                override fun <T : ViewModel> create(modelClass: Class<T>): T {
                    return YouViewModel(repository) as T
                }
            }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun YouScreen(
    repository: YtRepository,
    playerController: YtPlayerController,
    viewModel: YouViewModel,
    themeMode: String,
    authRefreshTrigger: Int,
    onThemeModeChange: (String) -> Unit,
    onOpenSignIn: (chooseAccount: Boolean) -> Unit,
    onSwitchAccount: (String) -> Unit,
    onAuthChanged: () -> Unit,
    onVideoClick: (AndroidVideoItem) -> Unit,
    onOpenChannel: (String) -> Unit,
    onOpenHistory: () -> Unit,
    onOpenPlaylist: (String) -> Unit,
    onOpenPlaylists: () -> Unit = {},
    onOpenSearch: () -> Unit = {},
    onMoreClick: (AndroidVideoItem) -> Unit = {},
    bottomContentPadding: Dp = 0.dp,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val colors = YtTheme.colors
    val scope = rememberCoroutineScope()
    val uiState by viewModel.state.collectAsState()

    val isSignedIn = uiState.isSignedIn
    val tvLinked = uiState.tvLinked
    val accountInfo = uiState.accountInfo
    val historyItems = uiState.historyItems
    val playlists = uiState.playlists
    val isLoadingHistory = uiState.isLoadingHistory
    // Put regular watched videos first on the 16:9 History strip (YouTube's FEhistory puts the
    // Shorts shelf at index 0 ahead of the last regular video you watched).
    val displayHistoryItems = remember(historyItems) {
        val regularVideos = historyItems.filter { !it.isShort }
        if (regularVideos.isNotEmpty()) regularVideos else historyItems
    }
    var selectedLibChip by remember { mutableIntStateOf(0) } // 0=All, 1=Playlists, 2=Watch later, 3=Liked

    var currentRegion by remember { mutableStateOf(repository.getRegion()) }
    var sbEnabled by remember { mutableStateOf(repository.isSponsorBlockEnabled()) }
    var sbAutoSkip by remember { mutableStateOf(repository.isSponsorAutoSkip()) }
    var deArrowEnabled by remember { mutableStateOf(repository.isDeArrowEnabled()) }
    var showRegionDialog by remember { mutableStateOf(false) }
    var showTvLinkDialog by remember { mutableStateOf(false) }
    var tvDeviceCode by remember { mutableStateOf<AndroidTvDeviceCode?>(null) }
    var tvLinkError by remember { mutableStateOf<String?>(null) }
    var showCreatePlaylistDialog by remember { mutableStateOf(false) }
    var showSettingsSheet by remember { mutableStateOf(false) }
    var showAccountsSheet by remember { mutableStateOf(false) }
    var historyCleared by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) {
        viewModel.refreshIfStale()
    }

    LaunchedEffect(authRefreshTrigger) {
        if (authRefreshTrigger > 0) {
            viewModel.loadLibrary(force = true)
        }
    }

    LaunchedEffect(showSettingsSheet) {
        if (showSettingsSheet) {
            historyCleared = repository.getSearchHistory().isEmpty()
        }
    }

    LaunchedEffect(showTvLinkDialog) {
        if (!showTvLinkDialog) return@LaunchedEffect
        tvDeviceCode = null
        tvLinkError = null
        try {
            val dc = repository.startTvLink()
            tvDeviceCode = dc
            val intervalMs = (dc.intervalSecs.toLong().coerceAtLeast(3L)) * 1000L
            while (isActive && showTvLinkDialog) {
                delay(intervalMs)
                when (repository.pollTvLink(dc)) {
                    AndroidTvPollStatus.APPROVED -> {
                        viewModel.setTvLinked(true)
                        showTvLinkDialog = false
                        Toast.makeText(context, "Linked with YouTube TV!", Toast.LENGTH_SHORT).show()
                        break
                    }
                    AndroidTvPollStatus.SLOW_DOWN -> delay(3000L)
                    AndroidTvPollStatus.PENDING -> {}
                }
            }
        } catch (e: Exception) {
            tvLinkError = e.message ?: "TV Link failed"
        }
    }

    val listState = rememberLazyListState()

    PullToRefreshBox(
        isRefreshing = uiState.isRefreshing,
        onRefresh = { viewModel.refresh() },
        modifier = modifier
            .fillMaxSize()
            .background(colors.background),
    ) {
        LazyColumn(
            state = listState,
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(bottom = bottomContentPadding + 24.dp),
        ) {
        // 0. You Tab Clean Top Bar (Accounts v pill + Search + Settings gear)
        item(key = "you_topbar") {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .statusBarsPadding()
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(colors.surfaceVariant)
                        .clickable {
                            if (isSignedIn) showAccountsSheet = true else onOpenSignIn(false)
                        }
                        .padding(horizontal = 12.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = if (isSignedIn) "Accounts" else "Sign in",
                        color = colors.textPrimary,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Medium,
                    )
                    Spacer(modifier = Modifier.width(4.dp))
                    Icon(
                        imageVector = Icons.Filled.KeyboardArrowDown,
                        contentDescription = null,
                        tint = colors.textPrimary,
                        modifier = Modifier.size(16.dp),
                    )
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    IconButton(onClick = onOpenSearch) {
                        Icon(
                            imageVector = Icons.Outlined.Search,
                            contentDescription = "Search",
                            tint = colors.textPrimary,
                        )
                    }
                    IconButton(onClick = { showSettingsSheet = true }) {
                        Icon(
                            imageVector = Icons.Outlined.Settings,
                            contentDescription = "Settings",
                            tint = colors.textPrimary,
                        )
                    }
                }
            }
        }

        // 1. Account Header (matches official YouTube Android "You" tab)
        item(key = "you_header") {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 6.dp),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable(enabled = accountInfo?.channelId != null) {
                            accountInfo?.channelId?.let(onOpenChannel)
                        },
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (isSignedIn && accountInfo != null) {
                        ChannelAvatar(
                            url = accountInfo?.avatarUrl,
                            channelName = accountInfo?.name ?: "You",
                            size = 72.dp,
                        )
                    } else {
                        Box(
                            modifier = Modifier
                                .size(72.dp)
                                .clip(CircleShape)
                                .background(colors.surfaceVariant),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = Icons.Outlined.AccountCircle,
                                contentDescription = null,
                                tint = colors.textPrimary,
                                modifier = Modifier.size(48.dp),
                            )
                        }
                    }
                    Spacer(modifier = Modifier.width(16.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = if (isSignedIn) (accountInfo?.name ?: "Google Account") else "Guest Mode",
                            color = colors.textPrimary,
                            fontSize = 22.sp,
                            fontWeight = FontWeight.Bold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Spacer(modifier = Modifier.height(3.dp))
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(
                                text = if (isSignedIn) {
                                    if (accountInfo?.channelId != null) "View channel" else "Signed in with Google"
                                } else {
                                    "Sign in to sync History, Watch later & Playlists"
                                },
                                color = colors.textSecondary,
                                fontSize = 13.sp,
                            )
                            if (isSignedIn && accountInfo?.channelId != null) {
                                Icon(
                                    imageVector = Icons.AutoMirrored.Filled.KeyboardArrowRight,
                                    contentDescription = null,
                                    tint = colors.textSecondary,
                                    modifier = Modifier.size(16.dp),
                                )
                            }
                        }
                    }
                }

                Spacer(modifier = Modifier.height(16.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    if (isSignedIn && accountInfo?.channelId != null) {
                        Button(
                            onClick = { accountInfo?.channelId?.let(onOpenChannel) },
                            shape = CircleShape,
                            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
                            colors = ButtonDefaults.buttonColors(
                                containerColor = colors.chipSelectedBg,
                                contentColor = colors.chipSelectedText,
                            ),
                            modifier = Modifier
                                .weight(1f)
                                .height(38.dp),
                        ) {
                            Text("View channel", fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                        }
                    } else if (!isSignedIn) {
                        Button(
                            onClick = { onOpenSignIn(false) },
                            shape = CircleShape,
                            colors = ButtonDefaults.buttonColors(
                                containerColor = colors.chipSelectedBg,
                                contentColor = colors.chipSelectedText,
                            ),
                            modifier = Modifier
                                .weight(1f)
                                .height(38.dp),
                        ) {
                            Text("Sign in", fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                        }
                    }

                    Button(
                        onClick = {
                            if (tvLinked) {
                                scope.launch {
                                    repository.unlinkTv()
                                    viewModel.setTvLinked(false)
                                    Toast.makeText(context, "TV link removed", Toast.LENGTH_SHORT).show()
                                }
                            } else {
                                showTvLinkDialog = true
                            }
                        },
                        shape = CircleShape,
                        contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = if (tvLinked) colors.membersGreen.copy(alpha = 0.20f) else colors.surfaceVariant,
                            contentColor = if (tvLinked) colors.membersGreen else colors.textPrimary,
                        ),
                        modifier = Modifier
                            .weight(1f)
                            .height(38.dp),
                    ) {
                        Icon(Icons.Outlined.Tv, null, modifier = Modifier.size(16.dp))
                        Spacer(modifier = Modifier.width(6.dp))
                        Text(
                            text = if (tvLinked) "TV Linked ✓" else "Link with TV",
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                }
            }
        }

        // 2. History Horizontal Strip
        if (isSignedIn) {
            item(key = "you_history_section") {
                SectionHeaderRow(
                    title = "History",
                    actionLabel = "View all",
                    onTitleClick = onOpenHistory,
                    onActionClick = onOpenHistory,
                )
                if (displayHistoryItems.isNotEmpty()) {
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 6.dp),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        items(displayHistoryItems.take(15), key = { "yh_${it.id}" }) { vid ->
                            HorizontalMiniVideoCard(
                                video = vid,
                                onClick = { onVideoClick(vid) },
                                onMoreClick = { onMoreClick(vid) },
                            )
                        }
                    }
                } else if (isLoadingHistory) {
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 6.dp),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        items(3) {
                            Column(modifier = Modifier.width(156.dp)) {
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .aspectRatio(16f / 9f)
                                        .clip(RoundedCornerShape(8.dp))
                                        .background(colors.surfaceVariant),
                                )
                                Spacer(modifier = Modifier.height(6.dp))
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth(0.85f)
                                        .height(12.dp)
                                        .clip(RoundedCornerShape(4.dp))
                                        .background(colors.surfaceVariant),
                                )
                            }
                        }
                    }
                } else {
                    Text(
                        text = "Videos you watch will appear here",
                        color = colors.textSecondary,
                        fontSize = 13.sp,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
                    )
                }
                Spacer(modifier = Modifier.height(10.dp))
            }

            // 3. Library Filter Chips + Stacked Playlist Rows (matches official YouTube Android)
            item(key = "you_playlists_section") {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 16.dp, end = 12.dp, top = 8.dp, bottom = 2.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Library",
                        color = colors.textPrimary,
                        fontSize = 19.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        IconButton(onClick = { showCreatePlaylistDialog = true }) {
                            Icon(Icons.Filled.Add, "New playlist", tint = colors.textPrimary)
                        }
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(16.dp))
                                .border(1.dp, colors.divider, RoundedCornerShape(16.dp))
                                .clickable(onClick = onOpenPlaylists)
                                .padding(horizontal = 12.dp, vertical = 6.dp),
                        ) {
                            Text(
                                text = "View all",
                                color = colors.textPrimary,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Medium,
                            )
                        }
                    }
                }

                YouTubeFilterChipRow(
                    chips = listOf("Recents", "Playlists", "Watch later", "Liked").mapIndexed { idx, label ->
                        SimpleChip(label, idx == selectedLibChip)
                    },
                    onChipClick = { selectedLibChip = it },
                )

                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(top = 6.dp, bottom = 8.dp),
                ) {
                    if (selectedLibChip == 0 || selectedLibChip == 2) {
                        StackedPlaylistRow(
                            title = "Watch later",
                            subtitle = "Private",
                            thumbnailUrl = null,
                            videoCountText = "",
                            fallbackIcon = Icons.Outlined.WatchLater,
                            onClick = { onOpenPlaylist("VLWL") },
                        )
                    }
                    if (selectedLibChip == 0 || selectedLibChip == 3) {
                        StackedPlaylistRow(
                            title = "Liked videos",
                            subtitle = "Private",
                            thumbnailUrl = null,
                            videoCountText = "",
                            fallbackIcon = Icons.Outlined.ThumbUp,
                            onClick = { onOpenPlaylist("VLLL") },
                        )
                    }
                    if (selectedLibChip == 0 || selectedLibChip == 1) {
                        val previewLimit = if (selectedLibChip == 0) 3 else 4
                        val previewPlaylists = playlists.take(previewLimit)
                        previewPlaylists.forEach { pl ->
                            StackedPlaylistRow(
                                title = pl.title,
                                subtitle = pl.subtitle.ifBlank { pl.updatedText }.ifBlank { "Playlist" },
                                thumbnailUrl = pl.thumbnailUrl,
                                videoCountText = pl.videoCountText,
                                fallbackIcon = Icons.AutoMirrored.Outlined.PlaylistPlay,
                                onClick = { onOpenPlaylist(pl.browseId) },
                            )
                        }
                        if (playlists.size > previewLimit) {
                            val remaining = playlists.size - previewLimit
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 16.dp, vertical = 6.dp)
                                    .clip(RoundedCornerShape(18.dp))
                                    .border(1.dp, colors.divider, RoundedCornerShape(18.dp))
                                    .clickable(onClick = onOpenPlaylists)
                                    .padding(vertical = 10.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    text = "Show more ($remaining more playlists)",
                                    color = colors.textPrimary,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.SemiBold,
                                )
                            }
                        }
                    }
                }
            }
        }
        }
    }

    if (showAccountsSheet) {
        var saved by remember { mutableStateOf(emptyList<YtRepository.SavedAccountItem>()) }
        LaunchedEffect(accountInfo?.channelId) {
            saved = repository.savedAccounts()
            val refreshed = repository.discoverBrandAccounts()
            if (refreshed.isNotEmpty()) {
                saved = refreshed
            }
        }
        val activeId = accountInfo?.channelId
        val displayedAccounts = remember(saved, activeId, accountInfo?.name, accountInfo?.avatarUrl) {
            val activeItem = if (activeId != null || accountInfo?.name != null) {
                YtRepository.SavedAccountItem(
                    id = activeId ?: "",
                    name = accountInfo?.name ?: "Account",
                    avatarUrl = accountInfo?.avatarUrl,
                )
            } else {
                null
            }
            if (activeItem == null) {
                saved
            } else {
                val others = saved.filter { item ->
                    if (activeId != null && activeId.isNotBlank()) {
                        item.id != activeId
                    } else {
                        !item.name.equals(activeItem.name, ignoreCase = true)
                    }
                }
                listOf(activeItem) + others
            }
        }
        AlertDialog(
            onDismissRequest = { showAccountsSheet = false },
            containerColor = colors.surfaceElevated,
            shape = RoundedCornerShape(22.dp),
            title = {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    AccountAvatarBadge(
                        name = accountInfo?.name ?: "Account",
                        avatarUrl = accountInfo?.avatarUrl,
                        size = 42.dp,
                    )
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = accountInfo?.name ?: "Account",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.SemiBold,
                            color = colors.textPrimary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = "Active account",
                            style = MaterialTheme.typography.bodySmall,
                            color = colors.textSecondary,
                        )
                    }
                    accountInfo?.channelId?.let { cid ->
                        Surface(
                            onClick = {
                                showAccountsSheet = false
                                onOpenChannel(cid)
                            },
                            color = colors.chipUnselectedBg,
                            shape = RoundedCornerShape(16.dp),
                        ) {
                            Text(
                                text = "Channel",
                                style = MaterialTheme.typography.labelMedium,
                                fontWeight = FontWeight.Medium,
                                color = colors.textPrimary,
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                            )
                        }
                    }
                }
            },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Text(
                            text = "ACCOUNTS",
                            style = MaterialTheme.typography.labelSmall,
                            fontWeight = FontWeight.SemiBold,
                            color = colors.textSecondary,
                            modifier = Modifier.padding(horizontal = 4.dp),
                        )
                        Surface(
                            color = colors.surfaceVariant,
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier
                                .fillMaxWidth()
                                .heightIn(max = 260.dp),
                        ) {
                            Column(
                                modifier = Modifier.verticalScroll(rememberScrollState()),
                            ) {
                                displayedAccounts.forEachIndexed { idx, acct ->
                                    val isCurrent = idx == 0 && (activeId != null || accountInfo?.name != null)
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .background(
                                                if (isCurrent) {
                                                    colors.linkBlue.copy(alpha = 0.14f)
                                                } else {
                                                    Color.Transparent
                                                },
                                            )
                                            .clickable(enabled = !isCurrent) {
                                                showAccountsSheet = false
                                                onSwitchAccount(acct.id)
                                            }
                                            .padding(horizontal = 12.dp, vertical = 9.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                                    ) {
                                        AccountAvatarBadge(
                                            name = acct.name,
                                            avatarUrl = acct.avatarUrl,
                                            size = 34.dp,
                                        )
                                        Text(
                                            text = acct.name,
                                            style = MaterialTheme.typography.bodyMedium,
                                            fontWeight = if (isCurrent) FontWeight.SemiBold else FontWeight.Medium,
                                            color = colors.textPrimary,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                            modifier = Modifier.weight(1f),
                                        )
                                        if (isCurrent) {
                                            Icon(
                                                imageVector = Icons.Filled.Check,
                                                contentDescription = "Active",
                                                tint = colors.linkBlue,
                                                modifier = Modifier.size(18.dp),
                                            )
                                        }
                                    }
                                    if (idx < displayedAccounts.lastIndex) {
                                        HorizontalDivider(
                                            thickness = 0.5.dp,
                                            color = colors.divider,
                                            modifier = Modifier.padding(start = 58.dp),
                                        )
                                    }
                                }
                            }
                        }
                    }

                    Column(
                        modifier = Modifier.fillMaxWidth(),
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(12.dp))
                                .clickable {
                                    showAccountsSheet = false
                                    onOpenSignIn(true)
                                }
                                .padding(horizontal = 8.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(30.dp)
                                    .clip(CircleShape)
                                    .background(colors.chipUnselectedBg),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = Icons.Filled.Add,
                                    contentDescription = null,
                                    tint = colors.textPrimary,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                            Text(
                                text = "Add account",
                                style = MaterialTheme.typography.bodyMedium,
                                fontWeight = FontWeight.Medium,
                                color = colors.textPrimary,
                            )
                        }
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(12.dp))
                                .clickable {
                                    showAccountsSheet = false
                                    scope.launch {
                                        repository.signOut()
                                        viewModel.clearOnSignOut()
                                        onAuthChanged()
                                    }
                                }
                                .padding(horizontal = 8.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(30.dp)
                                    .clip(CircleShape)
                                    .background(colors.ytRed.copy(alpha = 0.14f)),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = Icons.Outlined.DeleteOutline,
                                    contentDescription = null,
                                    tint = colors.ytRed,
                                    modifier = Modifier.size(17.dp),
                                )
                            }
                            Text(
                                text = "Sign out",
                                style = MaterialTheme.typography.bodyMedium,
                                fontWeight = FontWeight.Medium,
                                color = colors.ytRed,
                            )
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { showAccountsSheet = false }) {
                    Text("Close", color = colors.textSecondary)
                }
            },
        )
    }

    if (showSettingsSheet) {
        YouSettingsModalSheet(
            repository = repository,
            playerController = playerController,
            themeMode = themeMode,
            currentRegion = currentRegion,
            tvLinked = tvLinked,
            sbEnabled = sbEnabled,
            sbAutoSkip = sbAutoSkip,
            deArrowEnabled = deArrowEnabled,
            historyCleared = historyCleared,
            onThemeModeChange = onThemeModeChange,
            onOpenRegion = {
                showSettingsSheet = false
                showRegionDialog = true
            },
            onTvLinkClick = {
                showSettingsSheet = false
                if (tvLinked) {
                    scope.launch {
                        repository.unlinkTv()
                        viewModel.setTvLinked(false)
                        Toast.makeText(context, "TV link removed", Toast.LENGTH_SHORT).show()
                    }
                } else {
                    showTvLinkDialog = true
                }
            },
            onSbEnabledChange = {
                sbEnabled = it
                repository.setSponsorBlockEnabled(it)
            },
            onSbAutoSkipChange = {
                sbAutoSkip = it
                repository.setSponsorAutoSkip(it)
            },
            onDeArrowChange = {
                deArrowEnabled = it
                repository.setDeArrowEnabled(it)
            },
            onClearSearchHistory = {
                repository.clearSearchHistory()
                historyCleared = true
            },
            onDismiss = { showSettingsSheet = false },
        )
    }

    if (showCreatePlaylistDialog) {
        CreatePlaylistDialog(
            onDismiss = { showCreatePlaylistDialog = false },
            onCreate = { title, privacy ->
                showCreatePlaylistDialog = false
                scope.launch {
                    runCatching { repository.createPlaylist(title, null, privacy, emptyList()) }
                    viewModel.loadLibrary(force = true)
                }
            },
        )
    }

    if (showRegionDialog) {
        val regions = listOf(
            "ID" to "Indonesia",
            "US" to "United States",
            "JP" to "Japan",
            "GB" to "United Kingdom",
            "KR" to "South Korea",
            "SG" to "Singapore",
            "DE" to "Germany",
            "IN" to "India",
        )
        AlertDialog(
            onDismissRequest = { showRegionDialog = false },
            containerColor = colors.surfaceElevated,
            title = { Text("Content location", color = colors.textPrimary) },
            text = {
                Column {
                    regions.forEach { (code, name) ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(8.dp))
                                .clickable {
                                    showRegionDialog = false
                                    currentRegion = code
                                    scope.launch {
                                        repository.setRegion(code)
                                        onAuthChanged()
                                    }
                                }
                                .padding(horizontal = 12.dp, vertical = 12.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(name, color = colors.textPrimary, fontSize = 15.sp)
                            Text(
                                code,
                                color = if (code == currentRegion) colors.linkBlue else colors.textSecondary,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { showRegionDialog = false }) {
                    Text("Close", color = colors.textSecondary)
                }
            },
        )
    }

    if (showTvLinkDialog) {
        AlertDialog(
            onDismissRequest = { showTvLinkDialog = false },
            containerColor = colors.surfaceElevated,
            title = { Text("Link with YouTube TV", color = colors.textPrimary) },
            text = {
                Column(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    val dc = tvDeviceCode
                    when {
                        tvLinkError != null -> {
                            Text(tvLinkError ?: "", color = colors.ytRed, fontSize = 13.sp)
                        }
                        dc == null -> {
                            CircularProgressIndicator(color = colors.linkBlue, modifier = Modifier.size(28.dp))
                            Text("Generating TV activation code...", color = colors.textSecondary, fontSize = 13.sp)
                        }
                        else -> {
                            Text(
                                text = "Go to youtube.com/activate and enter this code:",
                                color = colors.textSecondary,
                                fontSize = 13.sp,
                            )
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(colors.surfaceVariant)
                                    .clickable {
                                        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                                        cm.setPrimaryClip(ClipData.newPlainText("YouTube TV Code", dc.userCode))
                                        Toast.makeText(context, "Code copied", Toast.LENGTH_SHORT).show()
                                    }
                                    .padding(vertical = 14.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    text = dc.userCode,
                                    color = colors.textPrimary,
                                    fontSize = 24.sp,
                                    fontWeight = FontWeight.Bold,
                                    letterSpacing = 2.sp,
                                )
                            }
                            Text(
                                text = "Tap code to copy · waiting for approval...",
                                color = colors.textSecondary,
                                fontSize = 12.sp,
                            )
                            Button(
                                onClick = {
                                    runCatching {
                                        context.startActivity(
                                            Intent(Intent.ACTION_VIEW, Uri.parse(dc.activateUrl)),
                                        )
                                    }
                                },
                                shape = CircleShape,
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = colors.linkBlue,
                                    contentColor = Color.Black,
                                ),
                            ) {
                                Text("Open youtube.com/activate", fontWeight = FontWeight.SemiBold)
                            }
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { showTvLinkDialog = false }) {
                    Text("Cancel", color = colors.textSecondary)
                }
            },
        )
    }
}

@Composable
private fun SectionHeaderRow(
    title: String,
    actionLabel: String,
    onTitleClick: (() -> Unit)? = null,
    onActionClick: () -> Unit,
) {
    val colors = YtTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = if (onTitleClick != null) Modifier.clickable(onClick = onTitleClick) else Modifier,
        ) {
            Text(
                text = title,
                color = colors.textPrimary,
                fontSize = 19.sp,
                fontWeight = FontWeight.Bold,
            )
            if (onTitleClick != null) {
                Spacer(modifier = Modifier.width(2.dp))
                Icon(
                    imageVector = Icons.AutoMirrored.Filled.KeyboardArrowRight,
                    contentDescription = null,
                    tint = colors.textPrimary,
                    modifier = Modifier.size(20.dp),
                )
            }
        }
        Box(
            modifier = Modifier
                .clip(CircleShape)
                .background(colors.surfaceVariant)
                .clickable(onClick = onActionClick)
                .padding(horizontal = 12.dp, vertical = 6.dp),
        ) {
            Text(
                text = actionLabel,
                color = colors.textPrimary,
                fontSize = 12.sp,
                fontWeight = FontWeight.SemiBold,
            )
        }
    }
}

@Composable
private fun HorizontalMiniVideoCard(
    video: AndroidVideoItem,
    onClick: () -> Unit,
    onMoreClick: () -> Unit = {},
) {
    val colors = YtTheme.colors
    Column(
        modifier = Modifier
            .width(156.dp)
            .clickable(onClick = onClick),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(16f / 9f)
                .clip(RoundedCornerShape(8.dp))
                .background(if (video.isShort) Color(0xFF141414) else colors.surfaceVariant),
        ) {
            AsyncImage(
                model = video.thumbnailUrl,
                contentDescription = video.title,
                contentScale = if (video.isShort) ContentScale.Fit else ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
            if (video.durationText.isNotBlank()) {
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(5.dp)
                        .clip(RoundedCornerShape(4.dp))
                        .background(if (video.isLive) colors.liveRed else Color(0xCC000000))
                        .padding(horizontal = 5.dp, vertical = 1.dp),
                ) {
                    Text(
                        text = video.durationText,
                        color = Color.White,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }
            val progress = video.watchedPercent
            if (progress != null && progress > 0.01f) {
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomStart)
                        .fillMaxWidth()
                        .height(3.dp)
                        .background(Color(0x55FFFFFF)),
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth(progress.coerceIn(0f, 1f))
                            .fillMaxHeight()
                            .background(colors.ytRed),
                    )
                }
            }
        }
        Spacer(modifier = Modifier.height(6.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.Top,
        ) {
            Text(
                text = video.title,
                color = colors.textPrimary,
                fontSize = 13.sp,
                fontWeight = FontWeight.Medium,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                lineHeight = 17.sp,
                modifier = Modifier.weight(1f),
            )
            Box(
                modifier = Modifier
                    .size(24.dp)
                    .clickable(onClick = onMoreClick),
                contentAlignment = Alignment.TopEnd,
            ) {
                Icon(
                    imageVector = Icons.Filled.MoreVert,
                    contentDescription = "Options",
                    tint = colors.textSecondary,
                    modifier = Modifier.size(16.dp),
                )
            }
        }
        if (video.channel.isNotBlank()) {
            Text(
                text = video.channel,
                color = colors.textSecondary,
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun YouSettingsModalSheet(
    repository: YtRepository,
    playerController: YtPlayerController,
    themeMode: String,
    currentRegion: String,
    tvLinked: Boolean,
    sbEnabled: Boolean,
    sbAutoSkip: Boolean,
    deArrowEnabled: Boolean,
    historyCleared: Boolean,
    onThemeModeChange: (String) -> Unit,
    onOpenRegion: () -> Unit,
    onTvLinkClick: () -> Unit,
    onSbEnabledChange: (Boolean) -> Unit,
    onSbAutoSkipChange: (Boolean) -> Unit,
    onDeArrowChange: (Boolean) -> Unit,
    onClearSearchHistory: () -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = YtTheme.colors
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    var section by remember { mutableStateOf("root") }
    var autoCutRunMode by remember { mutableStateOf(repository.getAutoCutRunMode()) }
    var autoRunAiEnabled by remember { mutableStateOf(repository.isAutoRunAiCutEnabled()) }
    var autoCutCfg by remember { mutableStateOf(repository.getAutoCutConfig()) }
    var preferredMaxQuality by remember { mutableIntStateOf(repository.getPreferredMaxQuality()) }
    var seekStepSecs by remember { mutableIntStateOf(repository.getSeekStepSeconds()) }
    var sbShowUndo by remember { mutableStateOf(repository.isSponsorShowUndo()) }
    val sbCategoryActions = remember {
        mutableStateMapOf<AndroidSponsorCategory, String>().apply {
            AndroidSponsorCategory.entries.forEach { cat ->
                this[cat] = repository.getSponsorCategoryAction(cat)
            }
        }
    }
    var currentLocale by remember { mutableStateOf(repository.getLocale()) }
    var showClearHistoryConfirm by remember { mutableStateOf(false) }
    var aiCfg by remember {
        mutableStateOf(
            AndroidAiCutConfig(
                provider = AndroidAiProvider.GEMINI,
                geminiApiKey = "",
                geminiModel = "gemini-2.5-flash",
                openaiBaseUrl = "",
                openaiApiKey = "",
                openaiModel = "",
                autoRotateModels = true,
                fallbackModels = "",
                fallbackSecondaryProvider = true,
                preset = AndroidAiCutPreset.STORYTELLING_ONLY,
                customPrompt = "",
            ),
        )
    }
    var aiCfgLoaded by remember { mutableStateOf(false) }
    var fetchingModels by remember { mutableStateOf(false) }
    var availableModels by remember { mutableStateOf<List<String>>(emptyList()) }
    var modelFetchErr by remember { mutableStateOf<String?>(null) }

    var diagSnapshot by remember { mutableStateOf<AndroidDiagnosticsSnapshot?>(null) }
    var diagLoading by remember { mutableStateOf(false) }
    var diagActionMsg by remember { mutableStateOf<String?>(null) }
    var logFilter by remember { mutableStateOf("All") }

    var updateChannel by remember { mutableStateOf(UpdateChannel.fromKey(repository.getUpdateChannel())) }
    var updateInfo by remember { mutableStateOf<AndroidUpdateInfo?>(null) }
    var isCheckingUpdate by remember { mutableStateOf(false) }
    var updateError by remember { mutableStateOf<String?>(null) }
    var isDownloadingUpdate by remember { mutableStateOf(false) }
    var downloadProgressBytes by remember { mutableStateOf(0L to 0L) }
    var downloadedApkFile by remember { mutableStateOf<File?>(null) }

    fun checkForUpdates(channel: UpdateChannel = updateChannel) {
        if (isCheckingUpdate || isDownloadingUpdate) return
        scope.launch {
            isCheckingUpdate = true
            updateError = null
            downloadedApkFile = null
            try {
                val info = AndroidUpdater.checkLatestRelease(channel)
                updateInfo = info
                repository.setLastUpdateCheckMs(System.currentTimeMillis())
            } catch (e: Exception) {
                updateError = e.message ?: "Failed to check for updates"
            } finally {
                isCheckingUpdate = false
            }
        }
    }

    fun launchApkInstall(file: File, originatingUrl: String? = null) {
        when (AndroidUpdater.installApk(context, file, originatingUrl)) {
            InstallApkResult.LAUNCHED -> Unit
            InstallApkResult.PERMISSION_REQUESTED -> {
                Toast.makeText(
                    context,
                    "Allow 'Install unknown apps', then tap Install APK again",
                    Toast.LENGTH_LONG,
                ).show()
            }
            InstallApkResult.FAILED -> {
                Toast.makeText(context, "Could not open package installer", Toast.LENGTH_SHORT).show()
            }
        }
    }

    fun downloadAndInstall(info: AndroidUpdateInfo) {
        val url = info.assetUrl ?: return
        val name = info.assetName ?: "yt-rust-android.apk"
        if (isDownloadingUpdate) return
        scope.launch {
            isDownloadingUpdate = true
            updateError = null
            downloadProgressBytes = 0L to info.assetSize
            try {
                val file = AndroidUpdater.downloadApk(
                    context = context,
                    url = url,
                    fileName = name,
                    totalHint = info.assetSize,
                ) { got, total ->
                    downloadProgressBytes = got to total
                }
                downloadedApkFile = file
                launchApkInstall(file, info.htmlUrl)
            } catch (e: Exception) {
                updateError = e.message ?: "APK download failed"
            } finally {
                isDownloadingUpdate = false
            }
        }
    }

    LaunchedEffect(Unit) {
        aiCfg = repository.getAiCutConfigAsync()
        aiCfgLoaded = true
    }

    LaunchedEffect(aiCfg, aiCfgLoaded) {
        if (!aiCfgLoaded) return@LaunchedEffect
        delay(350L)
        repository.saveAiCutConfig(aiCfg)
    }

    fun reloadDiagnostics() {
        scope.launch {
            diagLoading = true
            diagSnapshot = AndroidDiagnostics.collectSnapshot(context, repository, playerController)
            diagLoading = false
        }
    }

    LaunchedEffect(section) {
        if (section == "diagnostics") {
            reloadDiagnostics()
        }
    }

    val pageTitle = when (section) {
        "general" -> "General"
        "ai" -> "AI Cut & Auto-Cut"
        "community" -> "SponsorBlock & DeArrow"
        "tv" -> "Connected TV"
        "diagnostics" -> "Health & Diagnostics"
        "about" -> "About"
        else -> "Settings"
    }

    Dialog(
        onDismissRequest = {
            if (section == "root") onDismiss() else section = "root"
        },
        properties = DialogProperties(
            usePlatformDefaultWidth = false,
            decorFitsSystemWindows = false,
        ),
    ) {
        BackHandler {
            if (section == "root") onDismiss() else section = "root"
        }
        Column(
            modifier = Modifier
                .fillMaxSize()
                .background(colors.background)
                .statusBarsPadding()
                .navigationBarsPadding()
                .imePadding(),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 4.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconButton(
                    onClick = {
                        if (section == "root") onDismiss() else section = "root"
                    },
                ) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                        contentDescription = "Back",
                        tint = colors.textPrimary,
                    )
                }
                Spacer(modifier = Modifier.width(6.dp))
                Text(
                    text = pageTitle,
                    color = colors.textPrimary,
                    fontSize = 20.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
            HorizontalDivider(thickness = 0.5.dp, color = colors.divider)

            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(bottom = 32.dp),
            ) {
                when (section) {
                    "root" -> {
                        SettingsCategoryRow(
                            icon = Icons.Outlined.DarkMode,
                            title = "General",
                            subtitle = "Appearance, content location, search history",
                            onClick = { section = "general" },
                        )
                        SettingsCategoryRow(
                            icon = Icons.Filled.AutoAwesome,
                            title = "AI Cut & Auto-Cut",
                            subtitle = if (repository.hasAiCutConfigured()) {
                                "Configured · Storytelling, Highlights & Silence Cut"
                            } else {
                                "Gemini / OpenAI key, presets & Auto-Cut"
                            },
                            onClick = { section = "ai" },
                        )
                        SettingsCategoryRow(
                            icon = Icons.Outlined.Tune,
                            title = "SponsorBlock & DeArrow",
                            subtitle = if (sbEnabled) "SponsorBlock ON · auto-skip ${if (sbAutoSkip) "active" else "manual"}" else "Disabled",
                            onClick = { section = "community" },
                        )
                        SettingsCategoryRow(
                            icon = Icons.Outlined.Tv,
                            title = "Watch on TV (OAuth)",
                            subtitle = if (tvLinked) "Linked with YouTube TV" else "Fallback verification via TV client",
                            onClick = { section = "tv" },
                        )
                        SettingsCategoryRow(
                            icon = Icons.Outlined.BugReport,
                            title = "Health & Diagnostics",
                            subtitle = "RAM, cache telemetry, checks & app logs",
                            onClick = { section = "diagnostics" },
                        )
                        SettingsCategoryRow(
                            icon = Icons.Outlined.Info,
                            title = "About",
                            subtitle = "YT-Rust Android v${BuildConfig.VERSION_NAME} · Check for updates",
                            onClick = { section = "about" },
                        )
                    }

                    "general" -> {
                        SettingsRow(
                            icon = Icons.Outlined.DarkMode,
                            title = "Appearance",
                            subtitle = when (themeMode) {
                                "dark" -> "Dark theme (YouTube default)"
                                "light" -> "Light theme"
                                else -> "Use device theme"
                            },
                            onClick = {
                                val next = when (themeMode) {
                                    "dark" -> "light"
                                    "light" -> "system"
                                    else -> "dark"
                                }
                                repository.setThemeMode(next)
                                onThemeModeChange(next)
                            },
                        )
                        SettingsRow(
                            icon = Icons.Outlined.HighQuality,
                            title = "Preferred max video quality",
                            subtitle = if (preferredMaxQuality >= 2160) "2160p (4K)" else "${preferredMaxQuality}p",
                            onClick = {
                                val steps = listOf(2160, 1440, 1080, 720, 480, 360)
                                val idx = steps.indexOf(preferredMaxQuality)
                                val next = steps[(idx + 1) % steps.size]
                                preferredMaxQuality = next
                                repository.setPreferredMaxQuality(next)
                            },
                        )
                        SettingsRow(
                            icon = Icons.Outlined.FastForward,
                            title = "Double-tap to seek",
                            subtitle = "$seekStepSecs seconds",
                            onClick = {
                                val steps = listOf(5, 10, 15, 20, 30)
                                val idx = steps.indexOf(seekStepSecs)
                                val next = steps[(idx + 1) % steps.size]
                                seekStepSecs = next
                                playerController.setSeekStepSeconds(next)
                            },
                        )
                        SettingsRow(
                            icon = Icons.Outlined.Language,
                            title = "App language",
                            subtitle = if (currentLocale == "id") "Bahasa Indonesia (id)" else "English (en)",
                            onClick = {
                                val next = if (currentLocale == "en") "id" else "en"
                                currentLocale = next
                                scope.launch {
                                    repository.setLocale(next)
                                    Toast.makeText(
                                        context,
                                        "Language set to ${if (next == "id") "Bahasa Indonesia" else "English"}",
                                        Toast.LENGTH_SHORT,
                                    ).show()
                                }
                            },
                        )
                        SettingsRow(
                            icon = Icons.Outlined.Public,
                            title = "Content location",
                            subtitle = currentRegion,
                            onClick = onOpenRegion,
                        )
                        var hideShorts by remember { mutableStateOf(repository.isHideShortsEnabled()) }
                        var spoilerKeywords by remember { mutableStateOf(repository.getSpoilerKeywords()) }
                        var showSpoilerDialog by remember { mutableStateOf(false) }
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    hideShorts = !hideShorts
                                    repository.setHideShortsEnabled(hideShorts)
                                }
                                .padding(horizontal = 20.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Row(
                                modifier = Modifier.weight(1f),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(16.dp),
                            ) {
                                Icon(
                                    imageVector = Icons.Outlined.Tune,
                                    contentDescription = null,
                                    tint = colors.textPrimary,
                                    modifier = Modifier.size(22.dp),
                                )
                                Column {
                                    Text(
                                        text = "Hide Shorts",
                                        color = colors.textPrimary,
                                        fontSize = 15.sp,
                                        fontWeight = FontWeight.Medium,
                                    )
                                    Text(
                                        text = "Hide Shorts from Home, Search, Subscriptions & Up Next (refresh feeds to apply)",
                                        color = colors.textSecondary,
                                        fontSize = 12.sp,
                                    )
                                }
                            }
                            Spacer(modifier = Modifier.width(12.dp))
                            Switch(
                                checked = hideShorts,
                                onCheckedChange = {
                                    hideShorts = it
                                    repository.setHideShortsEnabled(it)
                                },
                            )
                        }
                        SettingsRow(
                            icon = Icons.Outlined.Tune,
                            title = "Spoiler & keyword filter",
                            subtitle = if (spoilerKeywords.isEmpty()) {
                                "Hide videos whose title matches keywords"
                            } else {
                                "${spoilerKeywords.size} keyword(s): ${com.ytrust.android.data.formatSpoilerKeywords(spoilerKeywords)}"
                            },
                            onClick = { showSpoilerDialog = true },
                        )
                        if (showSpoilerDialog) {
                            var draft by remember {
                                mutableStateOf(
                                    com.ytrust.android.data.formatSpoilerKeywords(spoilerKeywords),
                                )
                            }
                            AlertDialog(
                                onDismissRequest = { showSpoilerDialog = false },
                                title = { Text("Spoiler & keyword filter") },
                                text = {
                                    OutlinedTextField(
                                        value = draft,
                                        onValueChange = { draft = it },
                                        label = { Text("Keywords (comma or newline separated)") },
                                        minLines = 3,
                                        maxLines = 6,
                                        modifier = Modifier.fillMaxWidth(),
                                    )
                                },
                                confirmButton = {
                                    TextButton(
                                        onClick = {
                                            val parsed = com.ytrust.android.data.parseSpoilerKeywords(draft)
                                            spoilerKeywords = parsed
                                            repository.setSpoilerKeywords(parsed)
                                            showSpoilerDialog = false
                                        },
                                    ) {
                                        Text("Save")
                                    }
                                },
                                dismissButton = {
                                    Row {
                                        if (spoilerKeywords.isNotEmpty()) {
                                            TextButton(
                                                onClick = {
                                                    spoilerKeywords = emptyList()
                                                    repository.setSpoilerKeywords(emptyList())
                                                    showSpoilerDialog = false
                                                },
                                            ) {
                                                Text("Clear")
                                            }
                                        }
                                        TextButton(onClick = { showSpoilerDialog = false }) {
                                            Text("Cancel")
                                        }
                                    }
                                },
                            )
                        }
                        SettingsRow(
                            icon = Icons.Outlined.DeleteOutline,
                            title = "Clear local search history",
                            subtitle = if (historyCleared) "No saved search queries" else "Remove saved search queries on this device",
                            onClick = { showClearHistoryConfirm = true },
                        )
                    }

                    "ai" -> {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp, vertical = 14.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Text("Auto-Run in Queue / VODs", color = colors.textSecondary, fontSize = 12.sp)
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                listOf(
                                    "off" to "Off",
                                    "queue" to "Queue only",
                                    "all" to "All videos",
                                ).forEach { (mode, label) ->
                                    val active = autoCutRunMode == mode
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(8.dp))
                                            .background(if (active) colors.chipSelectedBg else colors.chipUnselectedBg)
                                            .clickable {
                                                autoCutRunMode = mode
                                                playerController.setAutoCutRunMode(mode)
                                            }
                                            .padding(horizontal = 12.dp, vertical = 7.dp),
                                    ) {
                                        Text(
                                            text = label,
                                            color = if (active) colors.chipSelectedText else colors.chipUnselectedText,
                                            fontSize = 12.sp,
                                            fontWeight = FontWeight.Medium,
                                        )
                                    }
                                }
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text("Auto-run AI Story Cut in Queue / Auto-Run", color = colors.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                                    Text("Automatically run AI Cut alongside Silence Auto-Cut", color = colors.textSecondary, fontSize = 12.sp)
                                }
                                Switch(
                                    checked = autoRunAiEnabled,
                                    onCheckedChange = {
                                        autoRunAiEnabled = it
                                        playerController.setAutoRunAiCutEnabled(it)
                                    },
                                )
                            }

                            Text("Auto-Cut Mode", color = colors.textSecondary, fontSize = 12.sp)
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                listOf(
                                    AndroidAutoCutMode.HYBRID to "Hybrid (Speed + Fade)",
                                    AndroidAutoCutMode.FADE_CUT to "Fade-Cut",
                                ).forEach { (m, label) ->
                                    val active = autoCutCfg.mode == m
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(8.dp))
                                            .background(if (active) colors.chipSelectedBg else colors.chipUnselectedBg)
                                            .clickable {
                                                val updated = autoCutCfg.copy(mode = m)
                                                autoCutCfg = updated
                                                repository.saveAutoCutConfig(updated)
                                            }
                                            .padding(horizontal = 12.dp, vertical = 7.dp),
                                    ) {
                                        Text(
                                            text = label,
                                            color = if (active) colors.chipSelectedText else colors.chipUnselectedText,
                                            fontSize = 12.sp,
                                            fontWeight = FontWeight.Medium,
                                        )
                                    }
                                }
                            }

                            Text("Pause Tightness", color = colors.textSecondary, fontSize = 12.sp)
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                listOf(
                                    AndroidAutoCutPreset.RELAXED to "Relaxed (4s)",
                                    AndroidAutoCutPreset.NORMAL to "Normal (2.5s)",
                                    AndroidAutoCutPreset.TIGHT to "Tight (1.5s)",
                                ).forEach { (p, label) ->
                                    val active = autoCutCfg.preset == p
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(8.dp))
                                            .background(if (active) colors.chipSelectedBg else colors.chipUnselectedBg)
                                            .clickable {
                                                val updated = autoCutCfg.copy(preset = p)
                                                autoCutCfg = updated
                                                repository.saveAutoCutConfig(updated)
                                            }
                                            .padding(horizontal = 10.dp, vertical = 7.dp),
                                    ) {
                                        Text(
                                            text = label,
                                            color = if (active) colors.chipSelectedText else colors.chipUnselectedText,
                                            fontSize = 12.sp,
                                            fontWeight = FontWeight.Medium,
                                        )
                                    }
                                }
                            }

                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text("Skip non-speech cues", color = colors.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                                    Text("Ignore [Music] / [Applause] caption tags", color = colors.textSecondary, fontSize = 12.sp)
                                }
                                Switch(
                                    checked = autoCutCfg.skipNonSpeechCues,
                                    onCheckedChange = {
                                        val updated = autoCutCfg.copy(skipNonSpeechCues = it)
                                        autoCutCfg = updated
                                        repository.saveAutoCutConfig(updated)
                                    },
                                )
                            }

                            HorizontalDivider(thickness = 0.5.dp, color = colors.divider)

                            Text("AI Provider (Storytelling / Highlights)", color = colors.textSecondary, fontSize = 12.sp)
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                listOf(
                                    AndroidAiProvider.GEMINI to "Gemini",
                                    AndroidAiProvider.OPEN_AI_COMPATIBLE to "OpenAI-Compatible",
                                ).forEach { (prov, label) ->
                                    val active = aiCfg.provider == prov
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(8.dp))
                                            .background(if (active) colors.chipSelectedBg else colors.chipUnselectedBg)
                                            .clickable {
                                                aiCfg = aiCfg.copy(provider = prov)
                                                availableModels = emptyList()
                                            }
                                            .padding(horizontal = 12.dp, vertical = 7.dp),
                                    ) {
                                        Text(
                                            text = label,
                                            color = if (active) colors.chipSelectedText else colors.chipUnselectedText,
                                            fontSize = 12.sp,
                                            fontWeight = FontWeight.Medium,
                                        )
                                    }
                                }
                            }

                            if (aiCfg.provider == AndroidAiProvider.GEMINI) {
                                OutlinedTextField(
                                    value = aiCfg.geminiApiKey,
                                    onValueChange = { aiCfg = aiCfg.copy(geminiApiKey = it) },
                                    label = { Text("Gemini API Key") },
                                    singleLine = true,
                                    visualTransformation = PasswordVisualTransformation(),
                                    modifier = Modifier.fillMaxWidth(),
                                )
                                OutlinedTextField(
                                    value = aiCfg.geminiModel,
                                    onValueChange = { aiCfg = aiCfg.copy(geminiModel = it) },
                                    label = { Text("Gemini Model ID") },
                                    singleLine = true,
                                    modifier = Modifier.fillMaxWidth(),
                                )
                            } else {
                                OutlinedTextField(
                                    value = aiCfg.openaiBaseUrl,
                                    onValueChange = { aiCfg = aiCfg.copy(openaiBaseUrl = it) },
                                    label = { Text("Base URL (e.g. https://api.openai.com/v1)") },
                                    singleLine = true,
                                    modifier = Modifier.fillMaxWidth(),
                                )
                                OutlinedTextField(
                                    value = aiCfg.openaiApiKey,
                                    onValueChange = { aiCfg = aiCfg.copy(openaiApiKey = it) },
                                    label = { Text("API Key") },
                                    singleLine = true,
                                    visualTransformation = PasswordVisualTransformation(),
                                    modifier = Modifier.fillMaxWidth(),
                                )
                                OutlinedTextField(
                                    value = aiCfg.openaiModel,
                                    onValueChange = { aiCfg = aiCfg.copy(openaiModel = it) },
                                    label = { Text("Model ID") },
                                    singleLine = true,
                                    modifier = Modifier.fillMaxWidth(),
                                )
                            }

                            Row(
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                OutlinedButton(
                                    enabled = !fetchingModels,
                                    onClick = {
                                        fetchingModels = true
                                        modelFetchErr = null
                                        scope.launch {
                                            try {
                                                availableModels = repository.fetchAiModels(aiCfg)
                                            } catch (e: Exception) {
                                                modelFetchErr = e.message ?: "Failed to fetch models"
                                            } finally {
                                                fetchingModels = false
                                            }
                                        }
                                    },
                                    shape = CircleShape,
                                ) {
                                    Text(if (fetchingModels) "Fetching..." else "Fetch Models", fontSize = 12.sp)
                                }
                                if (availableModels.isNotEmpty()) {
                                    Text("${availableModels.size} models found", color = colors.membersGreen, fontSize = 12.sp)
                                }
                            }
                            modelFetchErr?.let { err ->
                                Text(err, color = colors.ytRed, fontSize = 12.sp)
                            }
                            if (availableModels.isNotEmpty()) {
                                LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                    items(availableModels.take(15)) { modelId ->
                                        val selected = if (aiCfg.provider == AndroidAiProvider.GEMINI) {
                                            aiCfg.geminiModel == modelId
                                        } else {
                                            aiCfg.openaiModel == modelId
                                        }
                                        Box(
                                            modifier = Modifier
                                                .clip(RoundedCornerShape(8.dp))
                                                .background(if (selected) colors.linkBlue.copy(alpha = 0.25f) else colors.surfaceVariant)
                                                .clickable {
                                                    aiCfg = if (aiCfg.provider == AndroidAiProvider.GEMINI) {
                                                        aiCfg.copy(geminiModel = modelId)
                                                    } else {
                                                        aiCfg.copy(openaiModel = modelId)
                                                    }
                                                }
                                                .padding(horizontal = 10.dp, vertical = 5.dp),
                                        ) {
                                            Text(
                                                text = modelId,
                                                color = if (selected) colors.linkBlue else colors.textPrimary,
                                                fontSize = 11.sp,
                                            )
                                        }
                                    }
                                }
                            }

                            Text("Default AI Cut Preset", color = colors.textSecondary, fontSize = 12.sp)
                            LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                items(
                                    listOf(
                                        AndroidAiCutPreset.STORYTELLING_ONLY to "Storytelling only",
                                        AndroidAiCutPreset.SKIP_DONATIONS_AND_BANTER to "Skip banter/donations",
                                        AndroidAiCutPreset.HIGHLIGHTS_ONLY to "Highlights only",
                                        AndroidAiCutPreset.CUSTOM to "Custom",
                                    ),
                                ) { (preset, label) ->
                                    val active = aiCfg.preset == preset
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(8.dp))
                                            .background(if (active) colors.chipSelectedBg else colors.chipUnselectedBg)
                                            .clickable {
                                                aiCfg = aiCfg.copy(preset = preset)
                                            }
                                            .padding(horizontal = 10.dp, vertical = 6.dp),
                                    ) {
                                        Text(
                                            text = label,
                                            color = if (active) colors.chipSelectedText else colors.chipUnselectedText,
                                            fontSize = 12.sp,
                                        )
                                    }
                                }
                            }
                            if (aiCfg.preset == AndroidAiCutPreset.CUSTOM) {
                                OutlinedTextField(
                                    value = aiCfg.customPrompt,
                                    onValueChange = { aiCfg = aiCfg.copy(customPrompt = it) },
                                    label = { Text("Custom AI Cut Prompt") },
                                    maxLines = 3,
                                    modifier = Modifier.fillMaxWidth(),
                                )
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text("Auto-rotate models on rate limit", color = colors.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                                    Text("Switch model IDs automatically when 429 occurs", color = colors.textSecondary, fontSize = 12.sp)
                                }
                                Switch(
                                    checked = aiCfg.autoRotateModels,
                                    onCheckedChange = { aiCfg = aiCfg.copy(autoRotateModels = it) },
                                )
                            }
                            if (aiCfg.autoRotateModels) {
                                OutlinedTextField(
                                    value = aiCfg.fallbackModels,
                                    onValueChange = { aiCfg = aiCfg.copy(fallbackModels = it) },
                                    label = { Text("Fallback model IDs (comma-separated)") },
                                    singleLine = true,
                                    modifier = Modifier.fillMaxWidth(),
                                )
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text("Fallback to secondary provider", color = colors.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                                    Text("Try secondary API key if primary fails", color = colors.textSecondary, fontSize = 12.sp)
                                }
                                Switch(
                                    checked = aiCfg.fallbackSecondaryProvider,
                                    onCheckedChange = { aiCfg = aiCfg.copy(fallbackSecondaryProvider = it) },
                                )
                            }
                        }
                    }

                    "community" -> {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onSbEnabledChange(!sbEnabled) }
                                .padding(horizontal = 16.dp, vertical = 14.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text("SponsorBlock", color = colors.textPrimary, fontSize = 15.sp, fontWeight = FontWeight.Medium)
                                Text(
                                    if (sbEnabled && sbAutoSkip) "Auto-skip sponsors & intros" else if (sbEnabled) "Markers + manual skip" else "Disabled",
                                    color = colors.textSecondary,
                                    fontSize = 12.sp,
                                )
                            }
                            Switch(checked = sbEnabled, onCheckedChange = onSbEnabledChange)
                        }
                        if (sbEnabled) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable { onSbAutoSkipChange(!sbAutoSkip) }
                                    .padding(horizontal = 16.dp, vertical = 12.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text("Auto-skip segments", color = colors.textPrimary, fontSize = 14.sp)
                                Switch(checked = sbAutoSkip, onCheckedChange = onSbAutoSkipChange)
                            }
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable {
                                        val next = !sbShowUndo
                                        sbShowUndo = next
                                        repository.setSponsorShowUndo(next)
                                    }
                                    .padding(horizontal = 16.dp, vertical = 12.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text("Show Undo Skip pill", color = colors.textPrimary, fontSize = 14.sp)
                                    Text("Allow reverting an auto-skipped segment", color = colors.textSecondary, fontSize = 12.sp)
                                }
                                Switch(
                                    checked = sbShowUndo,
                                    onCheckedChange = {
                                        sbShowUndo = it
                                        repository.setSponsorShowUndo(it)
                                    },
                                )
                            }
                            HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
                            Text(
                                text = "Category rules",
                                color = colors.textSecondary,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Medium,
                                modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                            )
                            val catEntries = listOf(
                                AndroidSponsorCategory.SPONSOR to ("Sponsor" to Color(0xFF00D400)),
                                AndroidSponsorCategory.SELF_PROMO to ("Self-Promo" to Color(0xFFFFFF00)),
                                AndroidSponsorCategory.INTERACTION to ("Interaction" to Color(0xFFCC00FF)),
                                AndroidSponsorCategory.INTRO to ("Intro" to Color(0xFF00E5FF)),
                                AndroidSponsorCategory.OUTRO to ("Outro" to Color(0xFF00E5FF)),
                                AndroidSponsorCategory.PREVIEW to ("Preview / Recap" to Color(0xFF008FD6)),
                                AndroidSponsorCategory.MUSIC_OFFTOPIC to ("Non-Music" to Color(0xFFFF9900)),
                                AndroidSponsorCategory.FILLER to ("Filler / Tangents" to Color(0xFF7300FF)),
                                AndroidSponsorCategory.HIGHLIGHT to ("Highlight (POI)" to Color(0xFFFF1744)),
                            )
                            catEntries.forEach { (cat, meta) ->
                                val (catLabel, dotColor) = meta
                                val curAct = sbCategoryActions[cat] ?: repository.getSponsorCategoryAction(cat)
                                val allowed = if (cat == AndroidSponsorCategory.HIGHLIGHT) {
                                    listOf("seekbar" to "Bar", "off" to "Off")
                                } else {
                                    listOf("auto" to "Auto", "manual" to "Manual", "seekbar" to "Bar", "off" to "Off")
                                }
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 16.dp, vertical = 7.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                        modifier = Modifier.weight(1f),
                                    ) {
                                        Box(
                                            modifier = Modifier
                                                .size(8.dp)
                                                .clip(CircleShape)
                                                .background(dotColor),
                                        )
                                        Text(catLabel, color = colors.textPrimary, fontSize = 13.sp)
                                    }
                                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                        allowed.forEach { (code, lbl) ->
                                            val active = curAct == code
                                            Box(
                                                modifier = Modifier
                                                    .clip(RoundedCornerShape(6.dp))
                                                    .background(if (active) colors.chipSelectedBg else colors.chipUnselectedBg)
                                                    .clickable {
                                                        repository.setSponsorCategoryAction(cat, code)
                                                        sbCategoryActions[cat] = repository.getSponsorCategoryAction(cat)
                                                    }
                                                    .padding(horizontal = 8.dp, vertical = 4.dp),
                                            ) {
                                                Text(
                                                    text = lbl,
                                                    color = if (active) colors.chipSelectedText else colors.chipUnselectedText,
                                                    fontSize = 11.sp,
                                                    fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                                                )
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onDeArrowChange(!deArrowEnabled) }
                                .padding(horizontal = 16.dp, vertical = 14.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text("DeArrow", color = colors.textPrimary, fontSize = 15.sp, fontWeight = FontWeight.Medium)
                                Text("Replace clickbait titles & thumbnails on Watch", color = colors.textSecondary, fontSize = 12.sp)
                            }
                            Switch(checked = deArrowEnabled, onCheckedChange = onDeArrowChange)
                        }
                    }

                    "tv" -> {
                        SettingsRow(
                            icon = Icons.Outlined.Tv,
                            title = if (tvLinked) "Linked with YouTube TV" else "Link with YouTube TV",
                            subtitle = if (tvLinked) "Tap to unlink TV OAuth fallback" else "Activate youtube.com/activate for restricted stream fallback",
                            onClick = onTvLinkClick,
                        )
                    }

                    "diagnostics" -> {
                        val snap = diagSnapshot
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp, vertical = 12.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = snap?.let { "Checked at ${it.checkedAtUtc}" } ?: "Collecting diagnostics...",
                                    color = colors.textSecondary,
                                    fontSize = 12.sp,
                                    modifier = Modifier.weight(1f),
                                )
                                OutlinedButton(
                                    enabled = !diagLoading,
                                    onClick = { reloadDiagnostics() },
                                    shape = CircleShape,
                                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
                                ) {
                                    Icon(Icons.Filled.Refresh, contentDescription = null, modifier = Modifier.size(16.dp))
                                    Spacer(modifier = Modifier.width(6.dp))
                                    Text(if (diagLoading) "Checking..." else "Run checks", fontSize = 12.sp)
                                }
                            }

                            diagActionMsg?.let { msg ->
                                Text(msg, color = colors.membersGreen, fontSize = 12.sp)
                            }

                            if (snap != null) {
                                // 1. Runtime & Memory Card
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(12.dp))
                                        .background(colors.surfaceVariant)
                                        .padding(12.dp),
                                    verticalArrangement = Arrangement.spacedBy(4.dp),
                                ) {
                                    Text("Runtime & Memory", color = colors.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                                    Text(
                                        text = "JVM Heap: ${AndroidDiagnostics.formatBytes(snap.memory.jvmUsedBytes)} / ${AndroidDiagnostics.formatBytes(snap.memory.jvmMaxBytes)}",
                                        color = colors.textSecondary,
                                        fontSize = 12.sp,
                                    )
                                    Text(
                                        text = "Native: ${AndroidDiagnostics.formatBytes(snap.memory.nativeHeapBytes)} · RSS: ${AndroidDiagnostics.formatBytes(snap.memory.rssBytes)} · Threads: ${snap.memory.threadCount}",
                                        color = colors.textSecondary,
                                        fontSize = 12.sp,
                                    )
                                    Text(
                                        text = "Startup: ${snap.lastStartupMs} ms · Rebuffers: ${snap.rebufferCount} · Stalls: ${snap.stallCount}",
                                        color = colors.textSecondary,
                                        fontSize = 12.sp,
                                    )
                                    snap.lastPlaybackError?.let { err ->
                                        Text("Last error: $err", color = colors.ytRed, fontSize = 12.sp)
                                    }
                                }

                                // 2. Health Checks
                                Text("System Checks", color = colors.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                                snap.checks.forEach { chk ->
                                    val badgeColor = when (chk.level) {
                                        HealthLevel.OK -> Color(0xFF2E7D32)
                                        HealthLevel.WARN -> Color(0xFFEF6C00)
                                        HealthLevel.ERROR -> colors.ytRed
                                        HealthLevel.INFO -> colors.linkBlue
                                    }
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(10.dp))
                                            .background(colors.surfaceVariant)
                                            .padding(horizontal = 12.dp, vertical = 10.dp),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Column(modifier = Modifier.weight(1f)) {
                                            Text(chk.name, color = colors.textPrimary, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                                            Text(chk.detail, color = colors.textSecondary, fontSize = 11.sp)
                                        }
                                        Spacer(modifier = Modifier.width(8.dp))
                                        Box(
                                            modifier = Modifier
                                                .clip(CircleShape)
                                                .background(badgeColor.copy(alpha = 0.2f))
                                                .padding(horizontal = 8.dp, vertical = 3.dp),
                                        ) {
                                            Text(chk.status, color = badgeColor, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                                        }
                                    }
                                }

                                // 3. Cache & Storage Breakdown
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(12.dp))
                                        .background(colors.surfaceVariant)
                                        .padding(12.dp),
                                    verticalArrangement = Arrangement.spacedBy(4.dp),
                                ) {
                                    Text("Cache & Storage (${AndroidDiagnostics.formatBytes(snap.cache.totalBytes)})", color = colors.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                                    Text(
                                        text = "Media: ${AndroidDiagnostics.formatBytes(snap.cache.mediaCacheBytes)} · Images: ${AndroidDiagnostics.formatBytes(snap.cache.imageCacheBytes)} · Feed: ${AndroidDiagnostics.formatBytes(snap.cache.feedAndConfigBytes)}",
                                        color = colors.textSecondary,
                                        fontSize = 12.sp,
                                    )
                                    Text(
                                        text = "TV EJS: ${AndroidDiagnostics.formatBytes(snap.cache.tvEjsBytes)} · WebView: ${AndroidDiagnostics.formatBytes(snap.cache.webViewBytes)} · Logs: ${AndroidDiagnostics.formatBytes(snap.cache.logsBytes)}",
                                        color = colors.textSecondary,
                                        fontSize = 12.sp,
                                    )
                                    Text(
                                        text = "Hang log lines: ${snap.cache.hangLogLines} · Crash log: ${if (snap.cache.crashLogExists) "Present" else "None"}",
                                        color = colors.textSecondary,
                                        fontSize = 12.sp,
                                    )
                                    Spacer(modifier = Modifier.height(6.dp))
                                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                        OutlinedButton(
                                            onClick = {
                                                scope.launch {
                                                    val freed = AndroidDiagnostics.clearTempCaches(context)
                                                    diagActionMsg = "Cleared ${AndroidDiagnostics.formatBytes(freed)} of temp caches"
                                                    reloadDiagnostics()
                                                }
                                            },
                                            shape = CircleShape,
                                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
                                        ) {
                                            Text("Clear temp cache", fontSize = 12.sp)
                                        }
                                        OutlinedButton(
                                            onClick = {
                                                scope.launch {
                                                    AndroidDiagnostics.clearAllLogs(context, repository)
                                                    diagActionMsg = "Logs cleared"
                                                    reloadDiagnostics()
                                                }
                                            },
                                            shape = CircleShape,
                                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
                                        ) {
                                            Text("Clear logs", fontSize = 12.sp)
                                        }
                                    }
                                }

                                // 4. Actions: Copy Report & Share
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    Button(
                                        onClick = {
                                            val report = AndroidDiagnostics.buildReport(snap)
                                            val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                                            cm.setPrimaryClip(ClipData.newPlainText("YT-Rust Diagnostics", report))
                                            Toast.makeText(context, "Diagnostics report copied", Toast.LENGTH_SHORT).show()
                                        },
                                        shape = CircleShape,
                                        modifier = Modifier.weight(1f),
                                    ) {
                                        Icon(Icons.Filled.ContentCopy, contentDescription = null, modifier = Modifier.size(16.dp))
                                        Spacer(modifier = Modifier.width(6.dp))
                                        Text("Copy Report", fontSize = 12.sp)
                                    }
                                    OutlinedButton(
                                        onClick = {
                                            val report = AndroidDiagnostics.buildReport(snap)
                                            val intent = Intent(Intent.ACTION_SEND).apply {
                                                type = "text/plain"
                                                putExtra(Intent.EXTRA_SUBJECT, "YT-Rust Android Diagnostics")
                                                putExtra(Intent.EXTRA_TEXT, report)
                                            }
                                            context.startActivity(Intent.createChooser(intent, "Share Diagnostics"))
                                        },
                                        shape = CircleShape,
                                        modifier = Modifier.weight(1f),
                                    ) {
                                        Icon(Icons.Filled.Share, contentDescription = null, modifier = Modifier.size(16.dp))
                                        Spacer(modifier = Modifier.width(6.dp))
                                        Text("Share Log", fontSize = 12.sp)
                                    }
                                }

                                // 5. In-App App Log Viewer
                                Text("Recent app.log", color = colors.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                    listOf("All", "WARN/ERR", "Player", "PoToken").forEach { f ->
                                        val active = logFilter == f
                                        Box(
                                            modifier = Modifier
                                                .clip(RoundedCornerShape(8.dp))
                                                .background(if (active) colors.chipSelectedBg else colors.chipUnselectedBg)
                                                .clickable { logFilter = f }
                                                .padding(horizontal = 10.dp, vertical = 5.dp),
                                        ) {
                                            Text(
                                                text = f,
                                                color = if (active) colors.chipSelectedText else colors.chipUnselectedText,
                                                fontSize = 11.sp,
                                            )
                                        }
                                    }
                                }
                                val crashTxt = remember(snap.cache.crashLogExists, snap.checkedAtUtc) {
                                    if (snap.cache.crashLogExists) AndroidDiagnostics.readCrashLog(context) else null
                                }
                                if (!crashTxt.isNullOrBlank()) {
                                    Text("Last crash.log", color = colors.ytRed, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                                    Box(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .heightIn(max = 120.dp)
                                            .clip(RoundedCornerShape(8.dp))
                                            .background(Color(0xFF1A0F0F))
                                            .verticalScroll(rememberScrollState())
                                            .horizontalScroll(rememberScrollState())
                                            .padding(10.dp),
                                    ) {
                                        Text(crashTxt, color = Color(0xFFFFB4AB), fontSize = 10.sp, fontFamily = FontFamily.Monospace)
                                    }
                                }
                                val filteredLogText = remember(snap.recentLogs, logFilter) {
                                    val lines = snap.recentLogs.lines().filter { it.isNotBlank() }
                                    val matching = when (logFilter) {
                                        "WARN/ERR" -> lines.filter { it.contains("WARN", true) || it.contains("ERROR", true) || it.contains("fail", true) }
                                        "Player" -> lines.filter { it.contains("Player", true) || it.contains("Playback", true) || it.contains("Stall", true) || it.contains("watch", true) }
                                        "PoToken" -> lines.filter { it.contains("pot", true) || it.contains("botguard", true) || it.contains("jsc", true) || it.contains("tv", true) }
                                        else -> lines
                                    }
                                    if (matching.isEmpty()) "(No matching log lines)" else matching.takeLast(120).joinToString("\n")
                                }
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .heightIn(min = 140.dp, max = 260.dp)
                                        .clip(RoundedCornerShape(8.dp))
                                        .background(Color(0xFF101010))
                                        .verticalScroll(rememberScrollState())
                                        .horizontalScroll(rememberScrollState())
                                        .padding(10.dp),
                                ) {
                                    Text(
                                        text = filteredLogText,
                                        color = Color(0xFFD7E0EA),
                                        fontSize = 10.sp,
                                        lineHeight = 14.sp,
                                        fontFamily = FontFamily.Monospace,
                                    )
                                }
                            }
                        }
                    }

                    "about" -> {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(16.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                Text("YT-Rust Android", color = colors.textPrimary, fontSize = 18.sp, fontWeight = FontWeight.Bold)
                                Text("Version ${BuildConfig.VERSION_NAME}", color = colors.textSecondary, fontSize = 13.sp)
                                Spacer(modifier = Modifier.height(2.dp))
                                Text(
                                    text = "Native Jetpack Compose + Media3 ExoPlayer client powered by shared Rust InnerTube engine (yt-core via UniFFI), with SponsorBlock, DeArrow, Live Chat, PO Token minter, and AI Storytelling / Silence Auto-Cut.",
                                    color = colors.textSecondary,
                                    fontSize = 13.sp,
                                    lineHeight = 19.sp,
                                )
                            }

                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(14.dp))
                                    .background(colors.surfaceVariant)
                                    .padding(14.dp),
                                verticalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Text(
                                    text = "Software Update",
                                    color = colors.textPrimary,
                                    fontSize = 15.sp,
                                    fontWeight = FontWeight.SemiBold,
                                )

                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    listOf(
                                        UpdateChannel.STABLE to "Stable",
                                        UpdateChannel.BETA to "Beta (Rolling)",
                                    ).forEach { (ch, label) ->
                                        val selected = updateChannel == ch
                                        Box(
                                            modifier = Modifier
                                                .clip(RoundedCornerShape(20.dp))
                                                .background(if (selected) colors.chipSelectedBg else colors.chipUnselectedBg)
                                                .clickable {
                                                    if (updateChannel != ch && !isDownloadingUpdate) {
                                                        updateChannel = ch
                                                        repository.setUpdateChannel(ch.prefKey)
                                                        updateInfo = null
                                                        updateError = null
                                                        downloadedApkFile = null
                                                    }
                                                }
                                                .padding(horizontal = 14.dp, vertical = 7.dp),
                                        ) {
                                            Text(
                                                text = label,
                                                color = if (selected) colors.chipSelectedText else colors.chipUnselectedText,
                                                fontSize = 12.sp,
                                                fontWeight = FontWeight.Medium,
                                            )
                                        }
                                    }
                                }

                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    Button(
                                        onClick = { checkForUpdates(updateChannel) },
                                        enabled = !isCheckingUpdate && !isDownloadingUpdate,
                                        colors = ButtonDefaults.buttonColors(
                                            containerColor = colors.chipSelectedBg,
                                            contentColor = colors.chipSelectedText,
                                        ),
                                        shape = RoundedCornerShape(20.dp),
                                    ) {
                                        if (isCheckingUpdate) {
                                            CircularProgressIndicator(
                                                modifier = Modifier.size(16.dp),
                                                strokeWidth = 2.dp,
                                                color = colors.chipSelectedText,
                                            )
                                            Spacer(modifier = Modifier.width(8.dp))
                                            Text("Checking…", fontSize = 13.sp)
                                        } else {
                                            Text("Check for updates", fontSize = 13.sp)
                                        }
                                    }
                                    OutlinedButton(
                                        onClick = { AndroidUpdater.openUrl(context, updateInfo?.htmlUrl ?: AndroidUpdater.RELEASES_URL) },
                                        shape = RoundedCornerShape(20.dp),
                                    ) {
                                        Text("GitHub", fontSize = 13.sp, color = colors.textPrimary)
                                    }
                                }

                                updateError?.let { err ->
                                    Text(
                                        text = err,
                                        color = colors.ytRed,
                                        fontSize = 12.sp,
                                        lineHeight = 16.sp,
                                    )
                                }

                                updateInfo?.let { info ->
                                    val badgeText = when {
                                        info.channel == UpdateChannel.BETA && info.assetUrl != null -> "Beta build available"
                                        info.isNewer -> "Update available"
                                        else -> "Up to date"
                                    }
                                    val badgeColor = when {
                                        info.isNewer || (info.channel == UpdateChannel.BETA && info.assetUrl != null) -> Color(0xFF1F6FEB)
                                        else -> Color(0xFF2EA043)
                                    }

                                    Column(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(10.dp))
                                            .background(colors.background)
                                            .padding(12.dp),
                                        verticalArrangement = Arrangement.spacedBy(6.dp),
                                    ) {
                                        Row(
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                                        ) {
                                            Box(
                                                modifier = Modifier
                                                    .clip(RoundedCornerShape(6.dp))
                                                    .background(badgeColor.copy(alpha = 0.2f))
                                                    .padding(horizontal = 8.dp, vertical = 3.dp),
                                            ) {
                                                Text(badgeText, color = badgeColor, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                                            }
                                            if (info.publishedAt.isNotBlank()) {
                                                Text(info.publishedAt, color = colors.textSecondary, fontSize = 11.sp)
                                            }
                                        }
                                        Text(
                                            text = AndroidUpdater.displayTitle(info),
                                            color = colors.textPrimary,
                                            fontSize = 14.sp,
                                            fontWeight = FontWeight.SemiBold,
                                        )
                                        if (info.assetName != null) {
                                            val sizeLabel = if (info.assetSize > 0L) " · ${AndroidUpdater.formatBytes(info.assetSize)}" else ""
                                            Text(
                                                text = "${info.assetName}$sizeLabel",
                                                color = colors.textSecondary,
                                                fontSize = 11.sp,
                                                fontFamily = FontFamily.Monospace,
                                            )
                                        } else {
                                            Text(
                                                text = "No Android APK attached to this release yet.",
                                                color = colors.textSecondary,
                                                fontSize = 12.sp,
                                            )
                                        }

                                        val preview = remember(info.body) {
                                            AndroidUpdater.formatReleaseNotesForAndroid(info.body, maxLines = 10, maxChars = 500)
                                        }
                                        if (preview.isNotBlank()) {
                                            Text(
                                                text = preview,
                                                color = colors.textSecondary,
                                                fontSize = 11.sp,
                                                lineHeight = 16.sp,
                                            )
                                        }

                                        if (isDownloadingUpdate) {
                                            val (got, total) = downloadProgressBytes
                                            val frac = if (total > 0L) (got.toFloat() / total.toFloat()).coerceIn(0f, 1f) else null
                                            if (frac != null) {
                                                LinearProgressIndicator(
                                                    progress = { frac },
                                                    modifier = Modifier.fillMaxWidth(),
                                                    color = colors.ytRed,
                                                )
                                            } else {
                                                LinearProgressIndicator(
                                                    modifier = Modifier.fillMaxWidth(),
                                                    color = colors.ytRed,
                                                )
                                            }
                                            Text(
                                                text = if (total > 0L) {
                                                    "Downloading… ${AndroidUpdater.formatBytes(got)} / ${AndroidUpdater.formatBytes(total)}"
                                                } else {
                                                    "Downloading… ${AndroidUpdater.formatBytes(got)}"
                                                },
                                                color = colors.textSecondary,
                                                fontSize = 11.sp,
                                            )
                                        }

                                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                            if (downloadedApkFile != null && !isDownloadingUpdate) {
                                                Button(
                                                    onClick = { launchApkInstall(downloadedApkFile!!, info.htmlUrl) },
                                                    colors = ButtonDefaults.buttonColors(
                                                        containerColor = colors.ytRed,
                                                        contentColor = Color.White,
                                                    ),
                                                    shape = RoundedCornerShape(20.dp),
                                                ) {
                                                    Text("Install APK", fontSize = 13.sp)
                                                }
                                            } else if (info.assetUrl != null && !isDownloadingUpdate) {
                                                val btnLabel = if (info.isNewer || info.channel == UpdateChannel.BETA) {
                                                    "Download & Install"
                                                } else {
                                                    "Re-download APK"
                                                }
                                                Button(
                                                    onClick = { downloadAndInstall(info) },
                                                    colors = ButtonDefaults.buttonColors(
                                                        containerColor = if (info.isNewer || info.channel == UpdateChannel.BETA) {
                                                            colors.ytRed
                                                        } else {
                                                            colors.chipUnselectedBg
                                                        },
                                                        contentColor = if (info.isNewer || info.channel == UpdateChannel.BETA) {
                                                            Color.White
                                                        } else {
                                                            colors.textPrimary
                                                        },
                                                    ),
                                                    shape = RoundedCornerShape(20.dp),
                                                ) {
                                                    Text(btnLabel, fontSize = 13.sp)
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
        }
    }

    if (showClearHistoryConfirm) {
        AlertDialog(
            onDismissRequest = { showClearHistoryConfirm = false },
            containerColor = colors.surfaceElevated,
            title = { Text("Clear local search history?", color = colors.textPrimary) },
            text = {
                Text(
                    "Remove all saved search queries stored on this device?",
                    color = colors.textSecondary,
                    fontSize = 14.sp,
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        showClearHistoryConfirm = false
                        onClearSearchHistory()
                        Toast.makeText(context, "Local search history cleared", Toast.LENGTH_SHORT).show()
                    },
                ) {
                    Text("Clear", color = colors.ytRed)
                }
            },
            dismissButton = {
                TextButton(onClick = { showClearHistoryConfirm = false }) {
                    Text("Cancel", color = colors.textSecondary)
                }
            },
        )
    }
}

@Composable
private fun SettingsCategoryRow(
    icon: ImageVector,
    title: String,
    subtitle: String,
    onClick: () -> Unit,
) {
    val colors = YtTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 15.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = colors.textPrimary,
            modifier = Modifier.size(24.dp),
        )
        Spacer(modifier = Modifier.width(18.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                color = colors.textPrimary,
                fontSize = 15.sp,
                fontWeight = FontWeight.Medium,
            )
            Spacer(modifier = Modifier.height(2.dp))
            Text(
                text = subtitle,
                color = colors.textSecondary,
                fontSize = 12.sp,
            )
        }
        Icon(
            imageVector = Icons.AutoMirrored.Filled.KeyboardArrowRight,
            contentDescription = null,
            tint = colors.textSecondary,
            modifier = Modifier.size(20.dp),
        )
    }
}

@Composable
private fun SettingsRow(
    icon: ImageVector,
    title: String,
    subtitle: String,
    onClick: () -> Unit,
) {
    val colors = YtTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 15.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = colors.textPrimary,
            modifier = Modifier.size(24.dp),
        )
        Spacer(modifier = Modifier.width(18.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                color = colors.textPrimary,
                fontSize = 15.sp,
                fontWeight = FontWeight.Medium,
            )
            Spacer(modifier = Modifier.height(2.dp))
            Text(
                text = subtitle,
                color = colors.textSecondary,
                fontSize = 12.sp,
            )
        }
    }
}

@Composable
private fun AccountAvatarBadge(
    name: String,
    avatarUrl: String?,
    size: Dp,
) {
    val palette = listOf(
        Color(0xFF0F766E),
        Color(0xFF2563EB),
        Color(0xFF7C3AED),
        Color(0xFFB45309),
        Color(0xFFBE123C),
        Color(0xFF15803D),
    )
    val fallbackColor = palette[(name.hashCode() and 0x7fffffff) % palette.size]
    val initial = name.trim().firstOrNull()?.uppercaseChar()?.toString() ?: "?"
    if (!avatarUrl.isNullOrBlank()) {
        AsyncImage(
            model = avatarUrl,
            contentDescription = name,
            contentScale = ContentScale.Crop,
            modifier = Modifier
                .size(size)
                .clip(CircleShape)
                .background(fallbackColor),
        )
    } else {
        Box(
            modifier = Modifier
                .size(size)
                .clip(CircleShape)
                .background(fallbackColor),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = initial,
                color = Color.White,
                fontWeight = FontWeight.SemiBold,
                fontSize = (size.value * 0.44f).sp,
            )
        }
    }
}
