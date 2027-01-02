package com.ytrust.android.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.movableContentOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.media3.common.util.UnstableApi
import androidx.media3.ui.AspectRatioFrameLayout
import androidx.media3.ui.PlayerView
import com.ytrust.android.data.AndroidUpdateInfo
import com.ytrust.android.data.AndroidUpdater
import com.ytrust.android.data.InstallApkResult
import com.ytrust.android.data.UpdateChannel
import kotlinx.coroutines.delay
import java.io.File
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.LocalViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.viewModel
import com.ytrust.android.data.YtRepository
import com.ytrust.android.player.YtPlayerController
import com.ytrust.android.ui.components.BottomTab
import com.ytrust.android.ui.components.SaveToPlaylistBottomSheet
import com.ytrust.android.ui.components.VideoOptionsBottomSheet
import com.ytrust.android.ui.components.YouTubeBottomBar
import com.ytrust.android.ui.components.YouTubeTopBar
import com.ytrust.android.ui.screens.auth.GoogleSignInOverlay
import com.ytrust.android.ui.screens.channel.ChannelScreen
import com.ytrust.android.ui.screens.channel.ChannelViewModel
import com.ytrust.android.ui.screens.home.HomeScreen
import com.ytrust.android.ui.screens.home.HomeViewModel
import com.ytrust.android.ui.screens.home.TrendingScreen
import com.ytrust.android.ui.screens.library.HistoryScreen
import com.ytrust.android.ui.screens.library.PlaylistDetailScreen
import com.ytrust.android.ui.screens.library.PlaylistsScreen
import com.ytrust.android.ui.screens.notifications.NotificationsScreen
import com.ytrust.android.ui.screens.notifications.NotificationsViewModel
import com.ytrust.android.ui.screens.search.SearchScreen
import com.ytrust.android.ui.screens.search.SearchViewModel
import com.ytrust.android.ui.screens.shorts.ChannelShortsLaunch
import com.ytrust.android.ui.screens.shorts.ShortsScreen
import com.ytrust.android.ui.screens.shorts.ShortsViewModel
import com.ytrust.android.ui.screens.subscriptions.SubscriptionsScreen
import com.ytrust.android.ui.screens.subscriptions.SubscriptionsViewModel
import com.ytrust.android.ui.screens.watch.FloatingVideoMiniPlayer
import com.ytrust.android.ui.screens.watch.WatchPlayerOverlay
import com.ytrust.android.ui.screens.you.YouScreen
import com.ytrust.android.ui.screens.you.YouViewModel
import com.ytrust.android.ui.theme.YtTheme
import kotlinx.coroutines.launch
import uniffi.yt_core_ffi.AndroidVideoItem

sealed interface OverlayRoute {
    data object Search : OverlayRoute
    data object Notifications : OverlayRoute
    data object Trending : OverlayRoute
    data object History : OverlayRoute
    data object Playlists : OverlayRoute
    data class Channel(val channelId: String) : OverlayRoute
    data class PlaylistDetail(val browseId: String) : OverlayRoute
}

@OptIn(ExperimentalMaterial3Api::class)
@androidx.annotation.OptIn(UnstableApi::class)
@Composable
fun YtRustRoot(
    repository: YtRepository,
    playerController: YtPlayerController,
    themeMode: String,
    onThemeModeChange: (String) -> Unit,
    onFullscreenChanged: (Boolean) -> Unit,
    isInPipMode: Boolean = false,
    onEnterPipRequested: () -> Unit = {},
    onVideoBoundsChanged: (android.graphics.Rect?) -> Unit = {},
    pendingDeepLink: DeepLinkTarget? = null,
    onDeepLinkConsumed: () -> Unit = {},
) {
    val context = LocalContext.current
    val colors = YtTheme.colors
    val scope = rememberCoroutineScope()
    val playerState by playerController.state.collectAsState()

    var selectedTab by remember { mutableStateOf(BottomTab.Home) }
    val overlayStack = remember { mutableStateListOf<OverlayRoute>() }
    var returnTabFromShorts by remember { mutableStateOf<BottomTab?>(null) }
    var returnOverlayFromShorts by remember { mutableStateOf<List<OverlayRoute>?>(null) }
    var optionsSheetVideo by remember { mutableStateOf<AndroidVideoItem?>(null) }
    var saveToPlaylistVideoId by remember { mutableStateOf<String?>(null) }

    var showSignInOverlay by remember { mutableStateOf(false) }
    var signInChooseAccount by remember { mutableStateOf(false) }
    var authRefreshTrigger by remember { mutableIntStateOf(0) }
    var unseenNotifications by remember { mutableIntStateOf(0) }
    var userAvatarUrl by remember { mutableStateOf<String?>(null) }

    var pendingUpdateDialog by remember { mutableStateOf<AndroidUpdateInfo?>(null) }
    var isDownloadingStartupUpdate by remember { mutableStateOf(false) }
    var startupDownloadBytes by remember { mutableStateOf(0L to 0L) }
    var startupDownloadedApk by remember { mutableStateOf<File?>(null) }
    var startupUpdateError by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(Unit) {
        delay(4_000L)
        val now = System.currentTimeMillis()
        if (now - repository.getLastUpdateCheckMs() >= 12L * 3600L * 1000L) {
            repository.setLastUpdateCheckMs(now)
            val info = runCatching { AndroidUpdater.checkLatestRelease(UpdateChannel.STABLE) }.getOrNull()
            if (info != null &&
                info.isNewer &&
                info.assetUrl != null &&
                repository.getDismissedUpdateKey() != info.releaseKey
            ) {
                pendingUpdateDialog = info
            }
        }
    }

    // Dispose outstanding account-specific screen jobs together on a switch.
    val accountOwner = remember(authRefreshTrigger) {
        object : ViewModelStoreOwner {
            override val viewModelStore = ViewModelStore()
        }
    }
    DisposableEffect(accountOwner) {
        onDispose { accountOwner.viewModelStore.clear() }
    }
    var switching by remember { mutableStateOf(false) }
    fun changeAccount(action: suspend () -> String) {
        if (switching) return
        switching = true
        scope.launch {
            try {
                val name = action()
                unseenNotifications = 0
                userAvatarUrl = null
                authRefreshTrigger++
                Toast.makeText(context, "Signed in as $name", Toast.LENGTH_SHORT).show()
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (_: Exception) {
                Toast.makeText(context, "Could not verify account. Retry or use Add account.", Toast.LENGTH_LONG).show()
            } finally {
                switching = false
            }
        }
    }

    val homeVm: HomeViewModel = viewModel(viewModelStoreOwner = accountOwner, factory = HomeViewModel.factory(repository))
    val shortsVm: ShortsViewModel = viewModel(viewModelStoreOwner = accountOwner, factory = ShortsViewModel.factory(repository))
    val searchVm: SearchViewModel = viewModel(viewModelStoreOwner = accountOwner, factory = SearchViewModel.factory(repository))
    val subsVm: SubscriptionsViewModel = viewModel(viewModelStoreOwner = accountOwner, factory = SubscriptionsViewModel.factory(repository))
    val notifsVm: NotificationsViewModel = viewModel(viewModelStoreOwner = accountOwner, factory = NotificationsViewModel.factory(repository))
    val youVm: YouViewModel = viewModel(viewModelStoreOwner = accountOwner, factory = YouViewModel.factory(repository))
    val channelStores = remember { mutableStateMapOf<String, ViewModelStore>() }

    LaunchedEffect(overlayStack.toList(), returnOverlayFromShorts) {
        val activeChannels = (overlayStack + returnOverlayFromShorts.orEmpty())
            .filterIsInstance<OverlayRoute.Channel>()
            .mapTo(HashSet()) { it.channelId }
        val stale = channelStores.keys.filter { it !in activeChannels }
        stale.forEach { cid -> channelStores.remove(cid)?.clear() }
    }
    DisposableEffect(Unit) {
        onDispose {
            channelStores.values.forEach { it.clear() }
            channelStores.clear()
        }
    }

    LaunchedEffect(authRefreshTrigger) {
        unseenNotifications = runCatching {
            repository.fetchUnseenNotificationCount().toInt()
        }.getOrDefault(0)
        userAvatarUrl = runCatching {
            if (repository.isSignedIn()) repository.fetchAccountInfo()?.avatarUrl else null
        }.getOrNull()
    }

    LaunchedEffect(playerState.isFullscreen) {
        onFullscreenChanged(playerState.isFullscreen)
    }

    LaunchedEffect(pendingDeepLink) {
        val link = pendingDeepLink ?: return@LaunchedEffect
        when (link) {
            is DeepLinkTarget.Video -> {
                val seed = DeepLinkParser.placeholderVideoItem(link.videoId)
                val lid = link.listId
                if (!lid.isNullOrBlank() && lid.startsWith("RD")) {
                    playerController.startMix(lid, seed)
                } else {
                    playerController.playVideo(
                        video = seed,
                        expand = true,
                        startMs = link.startSecs * 1000L,
                    )
                    if (!lid.isNullOrBlank()) {
                        val bid = if (lid.startsWith("VL")) lid else "VL$lid"
                        playerController.queuePlaylistById(bid, playNext = true)
                    }
                }
            }
            is DeepLinkTarget.Short -> {
                playerController.exoPlayer.pause()
                if (playerState.isExpanded) playerController.minimize()
                returnTabFromShorts = null
                returnOverlayFromShorts = null
                overlayStack.clear()
                selectedTab = BottomTab.Shorts
                shortsVm.openSeededShort(DeepLinkParser.placeholderVideoItem(link.videoId, isShort = true))
            }
            is DeepLinkTarget.Playlist -> {
                if (playerState.isExpanded) playerController.minimize()
                overlayStack.add(OverlayRoute.PlaylistDetail(link.browseId))
            }
            is DeepLinkTarget.Channel -> {
                if (playerState.isExpanded) playerController.minimize()
                overlayStack.add(OverlayRoute.Channel(link.channelId))
            }
            is DeepLinkTarget.Search -> {
                if (playerState.isExpanded) playerController.minimize()
                searchVm.submitSearch(link.query)
                if (overlayStack.lastOrNull() !is OverlayRoute.Search) {
                    overlayStack.add(OverlayRoute.Search)
                }
            }
        }
        onDeepLinkConsumed()
    }

    val openChannel: (String) -> Unit = { channelId ->
        returnTabFromShorts = null
        returnOverlayFromShorts = null
        if (playerState.isExpanded) playerController.minimize()
        overlayStack.add(OverlayRoute.Channel(channelId))
    }

    val openPlaylist: (String) -> Unit = { browseId ->
        returnTabFromShorts = null
        returnOverlayFromShorts = null
        if (playerState.isExpanded) playerController.minimize()
        overlayStack.add(OverlayRoute.PlaylistDetail(browseId))
    }

    val openChannelShorts: (ChannelShortsLaunch) -> Unit = { launch ->
        playerController.exoPlayer.pause()
        if (playerState.isExpanded) playerController.minimize()
        returnTabFromShorts = selectedTab
        returnOverlayFromShorts = overlayStack.toList().takeIf { it.isNotEmpty() }
        overlayStack.clear()
        selectedTab = BottomTab.Shorts
        shortsVm.openChannelShorts(launch)
    }

    val exitShortsToReturnTarget: () -> Unit = {
        val savedTab = returnTabFromShorts
        val savedOverlays = returnOverlayFromShorts
        returnTabFromShorts = null
        returnOverlayFromShorts = null
        if ((savedTab != null || !savedOverlays.isNullOrEmpty()) && shortsVm.state.value.isSeeded) {
            if (savedTab != null) selectedTab = savedTab
            if (!savedOverlays.isNullOrEmpty()) {
                overlayStack.clear()
                overlayStack.addAll(savedOverlays)
            }
        } else {
            selectedTab = BottomTab.Home
        }
    }

    val handleVideoOrPlaylistTap: (AndroidVideoItem) -> Unit = { item ->
        val mixId = item.mixPlaylistId
        val plId = item.playlistBrowseId
        when {
            !mixId.isNullOrBlank() -> {
                playerController.startMix(mixId, item)
            }
            !plId.isNullOrBlank() -> {
                openPlaylist(plId)
            }
            item.isShort -> {
                playerController.exoPlayer.pause()
                if (playerState.isExpanded) playerController.minimize()
                if (selectedTab != BottomTab.Shorts || overlayStack.isNotEmpty()) {
                    returnTabFromShorts = selectedTab
                    returnOverlayFromShorts = overlayStack.toList().takeIf { it.isNotEmpty() }
                }
                overlayStack.clear()
                selectedTab = BottomTab.Shorts
                shortsVm.openSeededShort(item)
            }
            else -> {
                playerController.playVideo(item)
            }
        }
    }

    val openSearch: () -> Unit = {
        returnTabFromShorts = null
        returnOverlayFromShorts = null
        if (playerState.isExpanded) playerController.minimize()
        searchVm.startEditing()
        if (overlayStack.lastOrNull() !is OverlayRoute.Search) {
            overlayStack.add(OverlayRoute.Search)
        }
    }

    val openSignIn: (Boolean) -> Unit = { choose ->
        signInChooseAccount = choose
        showSignInOverlay = true
    }

    val shareText: (String, String) -> Unit = { title, url ->
        val intent = Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_SUBJECT, title)
            putExtra(Intent.EXTRA_TEXT, url)
        }
        context.startActivity(Intent.createChooser(intent, "Share"))
    }

    val copyUrl: (String) -> Unit = { url ->
        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        cm.setPrimaryClip(ClipData.newPlainText("YouTube URL", url))
        Toast.makeText(context, "Link copied", Toast.LENGTH_SHORT).show()
    }

    val canHandleBack = showSignInOverlay ||
        playerState.isFullscreen ||
        playerState.isExpanded ||
        overlayStack.isNotEmpty() ||
        selectedTab != BottomTab.Home

    BackHandler(enabled = canHandleBack) {
        when {
            showSignInOverlay -> showSignInOverlay = false
            playerState.isFullscreen -> playerController.setFullscreen(false)
            playerState.isExpanded -> playerController.minimize()
            overlayStack.isNotEmpty() -> overlayStack.removeAt(overlayStack.lastIndex)
            selectedTab == BottomTab.Shorts &&
                (returnTabFromShorts != null || !returnOverlayFromShorts.isNullOrEmpty()) &&
                shortsVm.state.value.isSeeded ->
                exitShortsToReturnTarget()
            selectedTab != BottomTab.Home -> selectedTab = BottomTab.Home
        }
    }

    val topBarScrollBehavior = TopAppBarDefaults.enterAlwaysScrollBehavior()
    val currentOverlay = overlayStack.lastOrNull()
    val isShortsActive = currentOverlay == null && selectedTab == BottomTab.Shorts
    val hasMiniPlayer = playerState.activeVideo != null && !playerState.isExpanded && !isShortsActive && !isInPipMode
    val miniPlayerHeight = 0.dp
    val currentController by rememberUpdatedState(playerController)
    val currentZoomFill by rememberUpdatedState(playerState.isZoomFill)
    val currentIsExpandedOrPip by rememberUpdatedState(playerState.isExpanded || isInPipMode)
    val currentKeepScreenOn by rememberUpdatedState(
        (playerState.isPlaying || playerState.isBuffering) && !playerState.audioOnlyMode,
    )
    val sharedVideoView = remember {
        movableContentOf { viewMod: Modifier ->
            AndroidView(
                factory = { ctx ->
                    PlayerView(ctx).apply {
                        useController = false
                        resizeMode = if (currentIsExpandedOrPip && currentZoomFill) {
                            AspectRatioFrameLayout.RESIZE_MODE_ZOOM
                        } else {
                            AspectRatioFrameLayout.RESIZE_MODE_FIT
                        }
                        layoutParams = FrameLayout.LayoutParams(
                            ViewGroup.LayoutParams.MATCH_PARENT,
                            ViewGroup.LayoutParams.MATCH_PARENT,
                        )
                        player = currentController.exoPlayer
                    }
                },
                update = { view ->
                    if (view.player !== currentController.exoPlayer) {
                        view.player = currentController.exoPlayer
                    }
                    val targetResize = if (currentIsExpandedOrPip && currentZoomFill) {
                        AspectRatioFrameLayout.RESIZE_MODE_ZOOM
                    } else {
                        AspectRatioFrameLayout.RESIZE_MODE_FIT
                    }
                    if (view.resizeMode != targetResize) {
                        view.resizeMode = targetResize
                    }
                    view.keepScreenOn = currentKeepScreenOn
                },
                modifier = viewMod,
            )
        }
    }

    LaunchedEffect(isShortsActive) {
        if (isShortsActive) {
            playerController.exoPlayer.pause()
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(colors.background),
    ) {
        Scaffold(
            modifier = Modifier
                .fillMaxSize()
                .nestedScroll(topBarScrollBehavior.nestedScrollConnection),
            containerColor = colors.background,
            topBar = {
                if (currentOverlay == null && selectedTab != BottomTab.Shorts && selectedTab != BottomTab.You) {
                    YouTubeTopBar(
                        onSearchClick = openSearch,
                        scrollBehavior = topBarScrollBehavior,
                    )
                }
            },
            bottomBar = {
                Column {
                    YouTubeBottomBar(
                        selectedTab = selectedTab,
                        onSelectTab = { tab ->
                            returnTabFromShorts = null
                            returnOverlayFromShorts = null
                            overlayStack.clear()
                            topBarScrollBehavior.state.heightOffset = 0f
                            if (playerState.isExpanded) playerController.minimize()
                            if (tab == BottomTab.Shorts) {
                                playerController.exoPlayer.pause()
                                shortsVm.onShortsTabSelected()
                            }
                            selectedTab = tab
                        },
                        unseenNotificationCount = unseenNotifications,
                        userAvatarUrl = userAvatarUrl,
                    )
                }
            },
        ) { innerPadding ->
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(innerPadding),
            ) {
                when (selectedTab) {
                    BottomTab.Home -> HomeScreen(
                        viewModel = homeVm,
                        onVideoClick = handleVideoOrPlaylistTap,
                        onChannelClick = openChannel,
                        onMoreClick = { optionsSheetVideo = it },
                        onExploreClick = {
                            if (playerState.isExpanded) playerController.minimize()
                            if (overlayStack.lastOrNull() !is OverlayRoute.Trending) {
                                overlayStack.add(OverlayRoute.Trending)
                            }
                        },
                        bottomContentPadding = 0.dp,
                    )

                    BottomTab.Shorts -> ShortsScreen(
                        viewModel = shortsVm,
                        onOpenChannel = openChannel,
                        onShareShort = shareText,
                        onOpenSignIn = { openSignIn(false) },
                        onSaveShort = { vid -> saveToPlaylistVideoId = vid },
                        onSearchClick = openSearch,
                        onBackClick = exitShortsToReturnTarget,
                        isTabActive = isShortsActive && !playerState.isExpanded,
                    )

                    BottomTab.Subscriptions -> SubscriptionsScreen(
                        viewModel = subsVm,
                        onVideoClick = handleVideoOrPlaylistTap,
                        onChannelClick = openChannel,
                        onMoreClick = { optionsSheetVideo = it },
                        onOpenSignIn = { openSignIn(false) },
                        bottomContentPadding = 0.dp,
                    )

                    BottomTab.Notifications -> NotificationsScreen(
                        repository = repository,
                        onBack = { selectedTab = BottomTab.Home },
                        onPlayVideo = handleVideoOrPlaylistTap,
                        onOpenChannel = openChannel,
                        onOpenSignIn = { openSignIn(false) },
                        onSeenCleared = { unseenNotifications = 0 },
                        showTopBar = false,
                        bottomContentPadding = 0.dp,
                        viewModel = notifsVm,
                    )

                    BottomTab.You -> YouScreen(
                        repository = repository,
                        playerController = playerController,
                        viewModel = youVm,
                        themeMode = themeMode,
                        authRefreshTrigger = authRefreshTrigger,
                        onThemeModeChange = onThemeModeChange,
                        onOpenSignIn = openSignIn,
                        onSwitchAccount = { id -> changeAccount { repository.switchAccount(id).name } },
                        onAuthChanged = {
                            userAvatarUrl = null
                            unseenNotifications = 0
                            authRefreshTrigger++
                        },
                        onVideoClick = handleVideoOrPlaylistTap,
                        onOpenChannel = openChannel,
                        onOpenHistory = { overlayStack.add(OverlayRoute.History) },
                        onOpenPlaylist = openPlaylist,
                        onOpenPlaylists = { overlayStack.add(OverlayRoute.Playlists) },
                        onOpenSearch = openSearch,
                        onMoreClick = { optionsSheetVideo = it },
                        bottomContentPadding = 0.dp,
                    )
                }

                if (currentOverlay != null) {
                    Surface(
                        color = colors.background,
                        modifier = Modifier.fillMaxSize(),
                    ) {
                        when (currentOverlay) {
                            is OverlayRoute.Search -> {
                                SearchScreen(
                                    viewModel = searchVm,
                                    onBack = {
                                        if (overlayStack.isNotEmpty()) overlayStack.removeAt(overlayStack.lastIndex)
                                    },
                                    onVideoClick = handleVideoOrPlaylistTap,
                                    onChannelClick = openChannel,
                                    onMoreClick = { optionsSheetVideo = it },
                                    bottomContentPadding = 0.dp,
                                )
                            }

                            is OverlayRoute.Trending -> {
                                TrendingScreen(
                                    repository = repository,
                                    onBack = {
                                        if (overlayStack.isNotEmpty()) overlayStack.removeAt(overlayStack.lastIndex)
                                    },
                                    onVideoClick = handleVideoOrPlaylistTap,
                                    onChannelClick = openChannel,
                                    onMoreClick = { optionsSheetVideo = it },
                                    bottomContentPadding = 0.dp,
                                )
                            }

                            is OverlayRoute.Notifications -> {
                                NotificationsScreen(
                                    repository = repository,
                                    onBack = {
                                        if (overlayStack.isNotEmpty()) overlayStack.removeAt(overlayStack.lastIndex)
                                    },
                                    onPlayVideo = handleVideoOrPlaylistTap,
                                    onOpenChannel = openChannel,
                                    onOpenSignIn = { openSignIn(false) },
                                    onSeenCleared = { unseenNotifications = 0 },
                                    showTopBar = true,
                                    bottomContentPadding = 0.dp,
                                    viewModel = notifsVm,
                                )
                            }

                            is OverlayRoute.History -> {
                                HistoryScreen(
                                    repository = repository,
                                    onBack = {
                                        if (overlayStack.isNotEmpty()) overlayStack.removeAt(overlayStack.lastIndex)
                                    },
                                    onVideoClick = handleVideoOrPlaylistTap,
                                    onMoreClick = { optionsSheetVideo = it },
                                    bottomContentPadding = 0.dp,
                                )
                            }

                            is OverlayRoute.Playlists -> {
                                PlaylistsScreen(
                                    repository = repository,
                                    onBack = {
                                        if (overlayStack.isNotEmpty()) overlayStack.removeAt(overlayStack.lastIndex)
                                    },
                                    onOpenPlaylist = openPlaylist,
                                    onPlayPlaylist = { browseId, shuffle ->
                                        playerController.playPlaylistById(browseId, shuffle)
                                    },
                                    onQueuePlaylist = { browseId, playNext ->
                                        playerController.queuePlaylistById(browseId, playNext = playNext)
                                    },
                                    onSharePlaylist = shareText,
                                    onCopyUrl = copyUrl,
                                    bottomContentPadding = 0.dp,
                                )
                            }

                            is OverlayRoute.PlaylistDetail -> {
                                PlaylistDetailScreen(
                                    browseId = currentOverlay.browseId,
                                    repository = repository,
                                    onBack = {
                                        if (overlayStack.isNotEmpty()) overlayStack.removeAt(overlayStack.lastIndex)
                                    },
                                    onPlayAll = { list, idx, cont ->
                                        playerController.playList(
                                            videos = list,
                                            startIndex = idx,
                                            expand = true,
                                            playlistId = currentOverlay.browseId,
                                            continuation = cont,
                                        )
                                    },
                                    onAddPlaylistToQueue = { bid, loaded, cont, playNext ->
                                        playerController.queuePlaylistById(
                                            browseId = bid,
                                            playNext = playNext,
                                            initialItems = loaded,
                                            initialContinuation = cont,
                                        )
                                    },
                                    onOpenChannel = openChannel,
                                    onMoreClick = { optionsSheetVideo = it },
                                    bottomContentPadding = 0.dp,
                                )
                            }

                            is OverlayRoute.Channel -> {
                                val store = remember(currentOverlay.channelId) {
                                    channelStores.getOrPut(currentOverlay.channelId) { ViewModelStore() }
                                }
                                val owner = remember(store) {
                                    object : ViewModelStoreOwner {
                                        override val viewModelStore: ViewModelStore = store
                                    }
                                }
                                CompositionLocalProvider(LocalViewModelStoreOwner provides owner) {
                                    val channelVm: ChannelViewModel = viewModel(
                                        key = "channel_${currentOverlay.channelId}",
                                        factory = ChannelViewModel.factory(repository, currentOverlay.channelId),
                                    )
                                    ChannelScreen(
                                        viewModel = channelVm,
                                        onBack = {
                                            if (overlayStack.isNotEmpty()) overlayStack.removeAt(overlayStack.lastIndex)
                                        },
                                        onVideoClick = handleVideoOrPlaylistTap,
                                        onShortClick = openChannelShorts,
                                        onMoreClick = { optionsSheetVideo = it },
                                        onShareChannel = { url -> shareText("Channel", url) },
                                        bottomContentPadding = 0.dp,
                                    )
                                }
                            }
                        }
                    }
                }
                if (hasMiniPlayer) {
                    val imeBottom = with(LocalDensity.current) { WindowInsets.ime.getBottom(this).toDp() }
                    val extraIme = (imeBottom - innerPadding.calculateBottomPadding()).coerceAtLeast(0.dp)
                    FloatingVideoMiniPlayer(
                        state = playerState,
                        controller = playerController,
                        videoView = sharedVideoView,
                        modifier = Modifier.padding(bottom = extraIme),
                    )
                }
            }
        }

        if (playerState.activeVideo != null && (playerState.isExpanded || isInPipMode)) {
            WatchPlayerOverlay(
                state = playerState,
                controller = playerController,
                onChannelClick = openChannel,
                onVideoClick = handleVideoOrPlaylistTap,
                onMoreClick = { optionsSheetVideo = it },
                onSaveToPlaylistClick = { vid -> saveToPlaylistVideoId = vid },
                onShareVideo = shareText,
                isInPipMode = isInPipMode,
                onEnterPip = onEnterPipRequested,
                onVideoBoundsChanged = onVideoBoundsChanged,
                externalVideoView = sharedVideoView,
            )
        }

        if (showSignInOverlay) {
            GoogleSignInOverlay(
                chooseAccount = signInChooseAccount,
                onSignedInCookie = { cookie, index ->
                    showSignInOverlay = false
                    changeAccount { repository.signInWithCookie(cookie, index).name }
                },
                onDismiss = { showSignInOverlay = false },
            )
        }
    }

    optionsSheetVideo?.let { vid ->
        val mixId = vid.mixPlaylistId
        val plId = vid.playlistBrowseId
        val shareUrl = when {
            !mixId.isNullOrBlank() -> "https://www.youtube.com/watch?v=${vid.id}&list=$mixId"
            !plId.isNullOrBlank() -> "https://www.youtube.com/playlist?list=${plId.removePrefix("VL")}"
            else -> "https://youtu.be/${vid.id}"
        }
        VideoOptionsBottomSheet(
            video = vid,
            onDismiss = { optionsSheetVideo = null },
            onPlayNext = {
                playerController.addPlayNext(vid)
                Toast.makeText(context, "Added to Play Next", Toast.LENGTH_SHORT).show()
            },
            onAddToQueue = {
                playerController.addToQueue(vid)
                Toast.makeText(context, "Added to queue", Toast.LENGTH_SHORT).show()
            },
            onOpenPlaylist = plId?.let { bid -> { openPlaylist(bid) } },
            onPlayPlaylist = plId?.let { bid -> { playerController.playPlaylistById(bid) } },
            onAddPlaylistToQueue = plId?.let { bid ->
                { playNext -> playerController.queuePlaylistById(bid, playNext = playNext) }
            },
            onStartMix = mixId?.let { mId -> { playerController.startMix(mId, vid) } },
            onSaveToWatchLater = {
                scope.launch {
                    try {
                        repository.setWatchLater(vid.id, add = true)
                        Toast.makeText(context, "Saved to Watch later", Toast.LENGTH_SHORT).show()
                    } catch (e: Exception) {
                        Toast.makeText(context, e.message ?: "Sign in required", Toast.LENGTH_SHORT).show()
                    }
                }
            },
            onSaveToPlaylist = { saveToPlaylistVideoId = vid.id },
            onGoToChannel = vid.channelId?.let { cid -> { openChannel(cid) } },
            onNotInterested = vid.notInterestedToken?.let { tok ->
                {
                    scope.launch {
                        runCatching { repository.sendFeedback(tok) }
                        homeVm.hideVideo(vid.id)
                        subsVm.hideVideo(vid.id)
                        Toast.makeText(context, "Got it — we'll tune your feed", Toast.LENGTH_SHORT).show()
                    }
                }
            },
            onDontRecommendChannel = vid.dontRecommendChannelToken?.let { tok ->
                {
                    scope.launch {
                        runCatching { repository.sendFeedback(tok) }
                        vid.channelId?.let { cid ->
                            homeVm.hideChannel(cid)
                            subsVm.hideChannel(cid)
                        }
                        Toast.makeText(context, "Channel hidden from recommendations", Toast.LENGTH_SHORT).show()
                    }
                }
            },
            onShare = { shareText(vid.title, shareUrl) },
            onCopyLink = { copyUrl(shareUrl) },
        )
    }

    saveToPlaylistVideoId?.let { vid ->
        SaveToPlaylistBottomSheet(
            videoId = vid,
            repository = repository,
            onDismiss = { saveToPlaylistVideoId = null },
            onMessage = { msg -> Toast.makeText(context, msg, Toast.LENGTH_SHORT).show() },
        )
    }

    pendingUpdateDialog?.let { info ->
        AlertDialog(
            onDismissRequest = {
                if (!isDownloadingStartupUpdate) {
                    repository.setDismissedUpdateKey(info.releaseKey)
                    pendingUpdateDialog = null
                }
            },
            containerColor = colors.surfaceElevated,
            title = {
                Text(
                    text = AndroidUpdater.dialogTitle(info),
                    color = colors.textPrimary,
                    fontWeight = FontWeight.SemiBold,
                )
            },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        text = buildString {
                            append(AndroidUpdater.displayTitle(info))
                            if (info.publishedAt.isNotBlank()) append(" · ${info.publishedAt}")
                            if (info.assetSize > 0L) append(" · ${AndroidUpdater.formatBytes(info.assetSize)}")
                        },
                        color = colors.textSecondary,
                        fontSize = 12.sp,
                    )
                    val notesPreview = remember(info.body) {
                        AndroidUpdater.formatReleaseNotesForAndroid(info.body, maxLines = 8, maxChars = 380)
                    }
                    if (notesPreview.isNotBlank()) {
                        Text(
                            text = notesPreview,
                            color = colors.textPrimary,
                            fontSize = 12.sp,
                            lineHeight = 17.sp,
                        )
                    }
                    if (isDownloadingStartupUpdate) {
                        val (got, total) = startupDownloadBytes
                        if (total > 0L) {
                            LinearProgressIndicator(
                                progress = { (got.toFloat() / total.toFloat()).coerceIn(0f, 1f) },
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
                    startupUpdateError?.let { err ->
                        Text(text = err, color = colors.ytRed, fontSize = 12.sp)
                    }
                }
            },
            confirmButton = {
                val apkFile = startupDownloadedApk
                if (apkFile != null && !isDownloadingStartupUpdate) {
                    TextButton(
                        onClick = {
                            when (AndroidUpdater.installApk(context, apkFile, info.htmlUrl)) {
                                InstallApkResult.LAUNCHED -> pendingUpdateDialog = null
                                InstallApkResult.PERMISSION_REQUESTED -> Toast.makeText(
                                    context,
                                    "Allow 'Install unknown apps', then tap Install APK again",
                                    Toast.LENGTH_LONG,
                                ).show()
                                InstallApkResult.FAILED -> Toast.makeText(
                                    context,
                                    "Could not open package installer",
                                    Toast.LENGTH_SHORT,
                                ).show()
                            }
                        },
                    ) {
                        Text("Install APK", color = colors.ytRed, fontWeight = FontWeight.SemiBold)
                    }
                } else {
                    TextButton(
                        enabled = !isDownloadingStartupUpdate && info.assetUrl != null,
                        onClick = {
                            val url = info.assetUrl ?: return@TextButton
                            val name = info.assetName ?: "yt-rust-android.apk"
                            scope.launch {
                                isDownloadingStartupUpdate = true
                                startupUpdateError = null
                                startupDownloadBytes = 0L to info.assetSize
                                try {
                                    val file = AndroidUpdater.downloadApk(
                                        context = context,
                                        url = url,
                                        fileName = name,
                                        totalHint = info.assetSize,
                                    ) { got, total ->
                                        startupDownloadBytes = got to total
                                    }
                                    startupDownloadedApk = file
                                    when (AndroidUpdater.installApk(context, file, info.htmlUrl)) {
                                        InstallApkResult.LAUNCHED -> pendingUpdateDialog = null
                                        InstallApkResult.PERMISSION_REQUESTED -> Toast.makeText(
                                            context,
                                            "Allow 'Install unknown apps', then tap Install APK again",
                                            Toast.LENGTH_LONG,
                                        ).show()
                                        InstallApkResult.FAILED -> Toast.makeText(
                                            context,
                                            "Could not open package installer",
                                            Toast.LENGTH_SHORT,
                                        ).show()
                                    }
                                } catch (e: Exception) {
                                    startupUpdateError = e.message ?: "APK download failed"
                                } finally {
                                    isDownloadingStartupUpdate = false
                                }
                            }
                        },
                    ) {
                        Text(
                            text = if (isDownloadingStartupUpdate) "Downloading…" else "Download & Install",
                            color = colors.ytRed,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
            },
            dismissButton = {
                TextButton(
                    enabled = !isDownloadingStartupUpdate,
                    onClick = {
                        repository.setDismissedUpdateKey(info.releaseKey)
                        pendingUpdateDialog = null
                    },
                ) {
                    Text("Later", color = colors.textSecondary)
                }
                TextButton(
                    onClick = { AndroidUpdater.openUrl(context, info.htmlUrl) },
                ) {
                    Text("GitHub", color = colors.textSecondary)
                }
            },
        )
    }
}
