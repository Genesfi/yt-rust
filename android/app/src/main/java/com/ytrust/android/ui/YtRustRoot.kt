package com.ytrust.android.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Whatshot
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.viewmodel.compose.viewModel
import com.ytrust.android.data.YtRepository
import com.ytrust.android.player.YtPlayerController
import com.ytrust.android.ui.components.BottomTab
import com.ytrust.android.ui.components.VideoOptionsBottomSheet
import com.ytrust.android.ui.components.YouTubeBottomBar
import com.ytrust.android.ui.components.YouTubeTopBar
import com.ytrust.android.ui.screens.channel.ChannelScreen
import com.ytrust.android.ui.screens.channel.ChannelViewModel
import com.ytrust.android.ui.screens.home.HomeScreen
import com.ytrust.android.ui.screens.home.HomeViewModel
import com.ytrust.android.ui.screens.search.SearchScreen
import com.ytrust.android.ui.screens.search.SearchViewModel
import com.ytrust.android.ui.screens.subscriptions.SubscriptionsScreen
import com.ytrust.android.ui.screens.subscriptions.SubscriptionsViewModel
import com.ytrust.android.ui.screens.watch.WatchPlayerOverlay
import com.ytrust.android.ui.screens.watch.YouTubeMiniPlayerBar
import com.ytrust.android.ui.screens.you.YouScreen
import com.ytrust.android.ui.theme.YtTheme
import uniffi.yt_core_ffi.AndroidVideoItem

sealed interface OverlayRoute {
    data object Search : OverlayRoute
    data class Channel(val channelId: String) : OverlayRoute
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun YtRustRoot(
    repository: YtRepository,
    playerController: YtPlayerController,
    themeMode: String,
    onThemeModeChange: (String) -> Unit,
    onFullscreenChanged: (Boolean) -> Unit,
) {
    val context = LocalContext.current
    val colors = YtTheme.colors
    val playerState by playerController.state.collectAsState()

    var selectedTab by remember { mutableStateOf(BottomTab.Home) }
    val overlayStack = remember { mutableStateListOf<OverlayRoute>() }
    var optionsSheetVideo by remember { mutableStateOf<AndroidVideoItem?>(null) }

    val homeVm: HomeViewModel = viewModel(factory = HomeViewModel.factory(repository))
    val searchVm: SearchViewModel = viewModel(factory = SearchViewModel.factory(repository))
    val subsVm: SubscriptionsViewModel = viewModel(factory = SubscriptionsViewModel.factory(repository))

    androidx.compose.runtime.LaunchedEffect(playerState.isFullscreen) {
        onFullscreenChanged(playerState.isFullscreen)
    }

    val openChannel: (String) -> Unit = { channelId ->
        if (playerState.isExpanded) playerController.minimize()
        overlayStack.add(OverlayRoute.Channel(channelId))
    }

    val openSearch: () -> Unit = {
        if (playerState.isExpanded) playerController.minimize()
        searchVm.startEditing()
        if (overlayStack.lastOrNull() !is OverlayRoute.Search) {
            overlayStack.add(OverlayRoute.Search)
        }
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

    // Back button behavior matching official YouTube Android
    val canHandleBack = playerState.isFullscreen ||
        playerState.isExpanded ||
        overlayStack.isNotEmpty() ||
        selectedTab != BottomTab.Home

    BackHandler(enabled = canHandleBack) {
        when {
            playerState.isFullscreen -> playerController.setFullscreen(false)
            playerState.isExpanded -> playerController.minimize()
            overlayStack.isNotEmpty() -> overlayStack.removeAt(overlayStack.lastIndex)
            selectedTab != BottomTab.Home -> selectedTab = BottomTab.Home
        }
    }

    val topBarScrollBehavior = TopAppBarDefaults.enterAlwaysScrollBehavior()
    val hasMiniPlayer = playerState.activeVideo != null && !playerState.isExpanded
    val miniPlayerHeight = if (hasMiniPlayer) 60.dp else 0.dp
    val currentOverlay = overlayStack.lastOrNull()

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(colors.background),
    ) {
        // Main Scaffold (TopBar + Tabs + BottomBar + docked Mini-Player)
        Scaffold(
            modifier = Modifier
                .fillMaxSize()
                .nestedScroll(topBarScrollBehavior.nestedScrollConnection),
            containerColor = colors.background,
            topBar = {
                if (currentOverlay == null) {
                    YouTubeTopBar(
                        onSearchClick = openSearch,
                        onNotificationsClick = {
                            Toast.makeText(context, "Notifications coming in Phase 6", Toast.LENGTH_SHORT).show()
                        },
                        scrollBehavior = topBarScrollBehavior,
                    )
                }
            },
            bottomBar = {
                Column {
                    if (hasMiniPlayer) {
                        YouTubeMiniPlayerBar(
                            state = playerState,
                            controller = playerController,
                        )
                    }
                    YouTubeBottomBar(
                        selectedTab = selectedTab,
                        onSelectTab = { tab ->
                            overlayStack.clear()
                            if (playerState.isExpanded) playerController.minimize()
                            selectedTab = tab
                        },
                    )
                }
            },
        ) { innerPadding ->
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(innerPadding),
            ) {
                when (currentOverlay) {
                    is OverlayRoute.Search -> {
                        SearchScreen(
                            viewModel = searchVm,
                            onBack = {
                                if (overlayStack.isNotEmpty()) overlayStack.removeAt(overlayStack.lastIndex)
                            },
                            onVideoClick = { playerController.playVideo(it) },
                            onChannelClick = openChannel,
                            onMoreClick = { optionsSheetVideo = it },
                            bottomContentPadding = miniPlayerHeight,
                        )
                    }

                    is OverlayRoute.Channel -> {
                        val channelVm: ChannelViewModel = viewModel(
                            key = "channel_${currentOverlay.channelId}",
                            factory = ChannelViewModel.factory(repository, currentOverlay.channelId),
                        )
                        ChannelScreen(
                            viewModel = channelVm,
                            onBack = {
                                if (overlayStack.isNotEmpty()) overlayStack.removeAt(overlayStack.lastIndex)
                            },
                            onVideoClick = { playerController.playVideo(it) },
                            onMoreClick = { optionsSheetVideo = it },
                            onShareChannel = { url -> shareText("Channel", url) },
                            bottomContentPadding = miniPlayerHeight,
                        )
                    }

                    null -> {
                        when (selectedTab) {
                            BottomTab.Home -> HomeScreen(
                                viewModel = homeVm,
                                onVideoClick = { playerController.playVideo(it) },
                                onChannelClick = openChannel,
                                onMoreClick = { optionsSheetVideo = it },
                                bottomContentPadding = 0.dp,
                            )

                            BottomTab.Shorts -> ShortsComingSoonScreen()

                            BottomTab.Subscriptions -> SubscriptionsScreen(
                                viewModel = subsVm,
                                onVideoClick = { playerController.playVideo(it) },
                                onChannelClick = openChannel,
                                onMoreClick = { optionsSheetVideo = it },
                                onOpenSignIn = { selectedTab = BottomTab.You },
                                bottomContentPadding = 0.dp,
                            )

                            BottomTab.You -> YouScreen(
                                repository = repository,
                                themeMode = themeMode,
                                onThemeModeChange = onThemeModeChange,
                                onAuthChanged = {
                                    homeVm.refresh()
                                    subsVm.refresh()
                                },
                                bottomContentPadding = 0.dp,
                            )
                        }
                    }
                }
            }
        }

        // Full-Screen / Expanded Watch Player Overlay
        if (playerState.activeVideo != null && playerState.isExpanded) {
            WatchPlayerOverlay(
                state = playerState,
                controller = playerController,
                onChannelClick = openChannel,
                onVideoClick = { playerController.playVideo(it) },
                onMoreClick = { optionsSheetVideo = it },
                onShareVideo = shareText,
            )
        }
    }

    // Reusable 3-dot Video Options Bottom Sheet
    optionsSheetVideo?.let { vid ->
        VideoOptionsBottomSheet(
            video = vid,
            onDismiss = { optionsSheetVideo = null },
            onPlayNext = {
                playerController.addPlayNext(vid)
                Toast.makeText(context, "Added to Play Next", Toast.LENGTH_SHORT).show()
            },
            onGoToChannel = vid.channelId?.let { cid -> { openChannel(cid) } },
            onShare = { shareText(vid.title, "https://youtu.be/${vid.id}") },
            onCopyLink = { copyUrl("https://youtu.be/${vid.id}") },
        )
    }
}

@Composable
private fun ShortsComingSoonScreen() {
    val colors = YtTheme.colors
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(colors.background)
            .padding(32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Icon(
            imageVector = Icons.Filled.Whatshot,
            contentDescription = null,
            tint = colors.ytRed,
            modifier = Modifier.size(64.dp),
        )
        Spacer(modifier = Modifier.height(16.dp))
        Text(
            text = "Shorts Vertical Reel",
            color = colors.textPrimary,
            fontSize = 20.sp,
            fontWeight = FontWeight.Bold,
        )
        Spacer(modifier = Modifier.height(8.dp))
        Text(
            text = "Full-screen vertical swipeable Shorts reel is scheduled for Phase 6. Meanwhile, you can tap Shorts directly from Home & Search shelves!",
            color = colors.textSecondary,
            fontSize = 14.sp,
            textAlign = TextAlign.Center,
            lineHeight = 20.sp,
        )
    }
}
