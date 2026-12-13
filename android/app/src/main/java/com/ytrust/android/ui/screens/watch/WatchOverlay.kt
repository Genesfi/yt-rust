package com.ytrust.android.ui.screens.watch

import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.annotation.OptIn
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.foundation.interaction.MutableInteractionSource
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
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.automirrored.outlined.PlaylistAdd
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.FastForward
import androidx.compose.material.icons.filled.FastRewind
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.Fullscreen
import androidx.compose.material.icons.filled.FullscreenExit
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.NotificationsActive
import androidx.compose.material.icons.filled.NotificationsNone
import androidx.compose.material.icons.filled.NotificationsOff
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.PushPin
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.SkipNext
import androidx.compose.material.icons.filled.SkipPrevious
import androidx.compose.material.icons.filled.Speed
import androidx.compose.material.icons.filled.ThumbDown
import androidx.compose.material.icons.filled.ThumbUp
import androidx.compose.material.icons.filled.Tune
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.ThumbDown
import androidx.compose.material.icons.outlined.ThumbUp
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.VerticalDivider
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.media3.common.util.UnstableApi
import androidx.media3.ui.AspectRatioFrameLayout
import androidx.media3.ui.PlayerView
import coil3.compose.AsyncImage
import com.ytrust.android.player.PlayerUiState
import com.ytrust.android.player.YtPlayerController
import com.ytrust.android.ui.components.ChannelAvatar
import com.ytrust.android.ui.components.FullBleedVideoCard
import com.ytrust.android.ui.theme.YtTheme
import kotlinx.coroutines.delay
import uniffi.yt_core_ffi.AndroidCommentItem
import uniffi.yt_core_ffi.AndroidNotificationLevel
import uniffi.yt_core_ffi.AndroidVideoItem
import kotlin.math.roundToInt

@Composable
fun YouTubeMiniPlayerBar(
    state: PlayerUiState,
    controller: YtPlayerController,
    modifier: Modifier = Modifier,
) {
    val video = state.activeVideo ?: return
    val colors = YtTheme.colors
    var dragAccumulator by remember { mutableFloatStateOf(0f) }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(colors.surfaceElevated)
            .pointerInput(Unit) {
                detectVerticalDragGestures(
                    onDragEnd = {
                        if (dragAccumulator < -48f) {
                            controller.expand()
                        }
                        dragAccumulator = 0f
                    },
                    onVerticalDrag = { _, dragAmount ->
                        dragAccumulator += dragAmount
                    },
                )
            }
            .clickable { controller.expand() },
    ) {
        HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(58.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .width(104.dp)
                    .fillMaxHeight()
                    .background(Color.Black),
            ) {
                AsyncImage(
                    model = video.thumbnailUrl,
                    contentDescription = video.title,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize(),
                )
            }
            Spacer(modifier = Modifier.width(10.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = state.watchData?.title ?: video.title,
                    color = colors.textPrimary,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = state.watchData?.channel ?: video.channel,
                    color = colors.textSecondary,
                    fontSize = 12.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            IconButton(onClick = { controller.togglePlayPause() }) {
                if (state.isBuffering && !state.isPlaying) {
                    CircularProgressIndicator(
                        color = colors.textPrimary,
                        strokeWidth = 2.dp,
                        modifier = Modifier.size(20.dp),
                    )
                } else {
                    Icon(
                        imageVector = if (state.isPlaying) Icons.Filled.Pause else Icons.Filled.PlayArrow,
                        contentDescription = if (state.isPlaying) "Pause" else "Play",
                        tint = colors.textPrimary,
                        modifier = Modifier.size(26.dp),
                    )
                }
            }
            IconButton(onClick = { controller.closePlayer() }) {
                Icon(
                    imageVector = Icons.Filled.Close,
                    contentDescription = "Close mini-player",
                    tint = colors.textPrimary,
                    modifier = Modifier.size(22.dp),
                )
            }
        }
        val progress = if (state.durationMs > 0L) {
            (state.positionMs.toFloat() / state.durationMs.toFloat()).coerceIn(0f, 1f)
        } else {
            0f
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(2.dp)
                .background(colors.divider),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth(progress)
                    .fillMaxHeight()
                    .background(colors.ytRed),
            )
        }
    }
}

@OptIn(UnstableApi::class)
@Composable
fun WatchPlayerOverlay(
    state: PlayerUiState,
    controller: YtPlayerController,
    onChannelClick: (String) -> Unit,
    onVideoClick: (AndroidVideoItem) -> Unit,
    onMoreClick: (AndroidVideoItem) -> Unit,
    onSaveToPlaylistClick: (String) -> Unit,
    onShareVideo: (String, String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val activeVideo = state.activeVideo ?: return
    val colors = YtTheme.colors

    var dragOffsetY by remember { mutableFloatStateOf(0f) }
    var showControls by remember { mutableStateOf(true) }
    var isScrubbing by remember { mutableStateOf(false) }
    var seekRippleSide by remember { mutableStateOf<Int?>(null) }
    var showSettingsSheet by remember { mutableStateOf(false) }
    var showDescriptionSheet by remember { mutableStateOf(false) }
    var showCommentsSheet by remember { mutableStateOf(false) }
    var showBellMenu by remember { mutableStateOf(false) }

    LaunchedEffect(showControls, state.isPlaying, isScrubbing) {
        if (showControls && state.isPlaying && !isScrubbing) {
            delay(3500)
            showControls = false
        }
    }

    LaunchedEffect(seekRippleSide) {
        if (seekRippleSide != null) {
            delay(650)
            seekRippleSide = null
        }
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .offset { IntOffset(0, dragOffsetY.roundToInt().coerceAtLeast(0)) }
            .background(if (state.isFullscreen) Color.Black else colors.background)
            .then(if (!state.isFullscreen) Modifier.statusBarsPadding() else Modifier),
    ) {
        val playerModifier = if (state.isFullscreen) {
            Modifier.fillMaxSize()
        } else {
            Modifier
                .fillMaxWidth()
                .aspectRatio(16f / 9f)
        }

        Box(
            modifier = playerModifier
                .background(Color.Black)
                .pointerInput(state.isFullscreen) {
                    if (!state.isFullscreen) {
                        detectVerticalDragGestures(
                            onDragEnd = {
                                if (dragOffsetY > 180f) {
                                    controller.minimize()
                                }
                                dragOffsetY = 0f
                            },
                            onDragCancel = { dragOffsetY = 0f },
                            onVerticalDrag = { _, dragAmount ->
                                dragOffsetY = (dragOffsetY + dragAmount).coerceAtLeast(0f)
                            },
                        )
                    }
                }
                .pointerInput(Unit) {
                    detectTapGestures(
                        onTap = { showControls = !showControls },
                        onDoubleTap = { offset ->
                            val isLeft = offset.x < size.width / 2f
                            if (isLeft) {
                                controller.seekBy(-10_000L)
                                seekRippleSide = -1
                            } else {
                                controller.seekBy(10_000L)
                                seekRippleSide = 1
                            }
                        },
                    )
                },
        ) {
            AndroidView(
                factory = { ctx ->
                    PlayerView(ctx).apply {
                        useController = false
                        resizeMode = AspectRatioFrameLayout.RESIZE_MODE_FIT
                        layoutParams = FrameLayout.LayoutParams(
                            ViewGroup.LayoutParams.MATCH_PARENT,
                            ViewGroup.LayoutParams.MATCH_PARENT,
                        )
                        player = controller.exoPlayer
                    }
                },
                update = { view ->
                    if (view.player !== controller.exoPlayer) {
                        view.player = controller.exoPlayer
                    }
                },
                modifier = Modifier.fillMaxSize(),
            )

            if (seekRippleSide != null) {
                val align = if (seekRippleSide == -1) Alignment.CenterStart else Alignment.CenterEnd
                Box(
                    modifier = Modifier
                        .align(align)
                        .padding(horizontal = 36.dp)
                        .clip(CircleShape)
                        .background(Color(0x88000000))
                        .padding(horizontal = 16.dp, vertical = 10.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Icon(
                            imageVector = if (seekRippleSide == -1) Icons.Filled.FastRewind else Icons.Filled.FastForward,
                            contentDescription = null,
                            tint = Color.White,
                            modifier = Modifier.size(20.dp),
                        )
                        Text(
                            text = if (seekRippleSide == -1) "-10s" else "+10s",
                            color = Color.White,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
            }

            if (state.isLoadingWatch || state.isBuffering) {
                CircularProgressIndicator(
                    color = Color.White,
                    strokeWidth = 3.dp,
                    modifier = Modifier
                        .align(Alignment.Center)
                        .size(40.dp),
                )
            }

            if (state.watchError != null) {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(Color(0xCC000000))
                        .padding(20.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.Center,
                ) {
                    Text(
                        text = state.watchError,
                        color = Color.White,
                        fontSize = 13.sp,
                        maxLines = 3,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Spacer(modifier = Modifier.height(10.dp))
                    Button(
                        onClick = { controller.retryWatch() },
                        shape = CircleShape,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = Color.White,
                            contentColor = Color.Black,
                        ),
                    ) {
                        Text("Retry", fontWeight = FontWeight.SemiBold)
                    }
                }
            }

            androidx.compose.animation.AnimatedVisibility(
                visible = showControls && state.watchError == null,
                enter = fadeIn(),
                exit = fadeOut(),
                modifier = Modifier.fillMaxSize(),
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(Color(0x66000000)),
                ) {
                    Row(
                        modifier = Modifier
                            .align(Alignment.TopCenter)
                            .fillMaxWidth()
                            .padding(horizontal = 4.dp, vertical = 4.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        IconButton(
                            onClick = {
                                if (state.isFullscreen) controller.setFullscreen(false)
                                else controller.minimize()
                            },
                        ) {
                            Icon(
                                imageVector = Icons.Filled.KeyboardArrowDown,
                                contentDescription = "Minimize",
                                tint = Color.White,
                                modifier = Modifier.size(28.dp),
                            )
                        }
                        IconButton(onClick = { showSettingsSheet = true }) {
                            Icon(
                                imageVector = Icons.Filled.Settings,
                                contentDescription = "Player settings",
                                tint = Color.White,
                                modifier = Modifier.size(22.dp),
                            )
                        }
                    }

                    Row(
                        modifier = Modifier.align(Alignment.Center),
                        horizontalArrangement = Arrangement.spacedBy(28.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        IconButton(
                            onClick = { controller.playPreviousInQueue() },
                            modifier = Modifier
                                .size(42.dp)
                                .clip(CircleShape)
                                .background(Color(0x55000000)),
                        ) {
                            Icon(
                                imageVector = Icons.Filled.SkipPrevious,
                                contentDescription = "Previous",
                                tint = Color.White,
                                modifier = Modifier.size(26.dp),
                            )
                        }
                        IconButton(
                            onClick = { controller.togglePlayPause() },
                            modifier = Modifier
                                .size(56.dp)
                                .clip(CircleShape)
                                .background(Color(0x77000000)),
                        ) {
                            Icon(
                                imageVector = if (state.isPlaying) Icons.Filled.Pause else Icons.Filled.PlayArrow,
                                contentDescription = if (state.isPlaying) "Pause" else "Play",
                                tint = Color.White,
                                modifier = Modifier.size(34.dp),
                            )
                        }
                        IconButton(
                            onClick = { controller.playNextInQueue() },
                            modifier = Modifier
                                .size(42.dp)
                                .clip(CircleShape)
                                .background(Color(0x55000000)),
                        ) {
                            Icon(
                                imageVector = Icons.Filled.SkipNext,
                                contentDescription = "Next",
                                tint = Color.White,
                                modifier = Modifier.size(26.dp),
                            )
                        }
                    }

                    var dragFraction by remember { mutableFloatStateOf(0f) }
                    val displayPosMs = if (isScrubbing && state.durationMs > 0L) {
                        (dragFraction * state.durationMs).toLong()
                    } else {
                        state.positionMs
                    }

                    Column(
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .fillMaxWidth()
                            .padding(
                                bottom = if (state.isFullscreen) 10.dp else 0.dp,
                            ),
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 12.dp, vertical = 2.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            if (state.watchData?.isLive == true) {
                                Row(
                                    modifier = Modifier
                                        .clip(CircleShape)
                                        .background(Color(0x66000000))
                                        .padding(horizontal = 9.dp, vertical = 3.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(7.dp)
                                            .clip(CircleShape)
                                            .background(colors.ytRed),
                                    )
                                    Text(
                                        text = "LIVE",
                                        color = Color.White,
                                        fontSize = 12.sp,
                                        fontWeight = FontWeight.Bold,
                                    )
                                }
                            } else {
                                Box(
                                    modifier = Modifier
                                        .clip(CircleShape)
                                        .background(Color(0x66000000))
                                        .padding(horizontal = 9.dp, vertical = 3.dp),
                                ) {
                                    Text(
                                        text = "${formatMillis(displayPosMs)} / ${formatMillis(state.durationMs)}",
                                        color = Color.White,
                                        fontSize = 12.sp,
                                        fontWeight = FontWeight.Medium,
                                    )
                                }
                            }
                            IconButton(
                                onClick = { controller.setFullscreen(!state.isFullscreen) },
                                modifier = Modifier
                                    .size(34.dp)
                                    .clip(CircleShape)
                                    .background(Color(0x55000000)),
                            ) {
                                Icon(
                                    imageVector = if (state.isFullscreen) Icons.Filled.FullscreenExit else Icons.Filled.Fullscreen,
                                    contentDescription = "Fullscreen",
                                    tint = Color.White,
                                    modifier = Modifier.size(20.dp),
                                )
                            }
                        }

                        if (state.watchData?.isLive != true) {
                            val dur = state.durationMs.coerceAtLeast(1L).toFloat()
                            val playedFrac = if (isScrubbing) {
                                dragFraction
                            } else {
                                (state.positionMs.toFloat() / dur).coerceIn(0f, 1f)
                            }
                            val bufferedFrac = (state.bufferedPositionMs.toFloat() / dur).coerceIn(0f, 1f)

                            YouTubeSlimSeekbar(
                                progress = playedFrac,
                                buffered = bufferedFrac,
                                isDragging = isScrubbing,
                                activeColor = colors.ytRed,
                                onScrubStart = { frac ->
                                    isScrubbing = true
                                    dragFraction = frac
                                },
                                onScrubMove = { frac ->
                                    dragFraction = frac
                                },
                                onScrubEnd = {
                                    val targetMs = (dragFraction * dur).toLong()
                                    isScrubbing = false
                                    controller.seekTo(targetMs)
                                },
                                onTapSeek = { frac ->
                                    controller.seekTo((frac * dur).toLong())
                                },
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = if (state.isFullscreen) 14.dp else 0.dp),
                            )
                        }
                    }
                }
            }
        }

        if (!state.isFullscreen) {
            val watch = state.watchData
            LazyColumn(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .background(colors.background)
                    .navigationBarsPadding(),
                contentPadding = PaddingValues(bottom = 24.dp),
            ) {
                item(key = "watch_meta") {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable(
                                interactionSource = remember { MutableInteractionSource() },
                                indication = null,
                            ) { if (watch != null) showDescriptionSheet = true }
                            .padding(horizontal = 12.dp, vertical = 12.dp),
                    ) {
                        Text(
                            text = watch?.title ?: activeVideo.title,
                            color = colors.textPrimary,
                            fontSize = 18.sp,
                            fontWeight = FontWeight.Bold,
                            lineHeight = 23.sp,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Spacer(modifier = Modifier.height(6.dp))
                        val metaLine = listOfNotNull(
                            (watch?.viewsText ?: activeVideo.viewsText).takeIf { it.isNotBlank() },
                            (watch?.publishedText ?: activeVideo.publishedText).takeIf { it.isNotBlank() },
                        ).joinToString("  ")
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(
                                text = metaLine,
                                color = colors.textSecondary,
                                fontSize = 12.sp,
                            )
                            if (watch != null) {
                                Text(
                                    text = "  ...more",
                                    color = colors.textPrimary,
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.SemiBold,
                                )
                            }
                        }
                    }
                }

                // Channel row + Subscribe + Bell level dropdown
                item(key = "watch_channel") {
                    val chId = watch?.channelId ?: activeVideo.channelId
                    val chName = watch?.channel ?: activeVideo.channel
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 12.dp, vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Row(
                            modifier = Modifier
                                .weight(1f)
                                .clickable(enabled = chId != null) {
                                    if (chId != null) {
                                        controller.minimize()
                                        onChannelClick(chId)
                                    }
                                },
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            ChannelAvatar(
                                url = watch?.channelAvatarUrl ?: activeVideo.channelAvatarUrl,
                                channelName = chName,
                                size = 36.dp,
                            )
                            Spacer(modifier = Modifier.width(10.dp))
                            Column {
                                Text(
                                    text = chName,
                                    color = colors.textPrimary,
                                    fontSize = 15.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                val subs = watch?.subscribersText.orEmpty()
                                if (subs.isNotBlank()) {
                                    Text(
                                        text = subs,
                                        color = colors.textSecondary,
                                        fontSize = 12.sp,
                                    )
                                }
                            }
                        }

                        Box {
                            Button(
                                onClick = {
                                    if (state.isSubscribedLocal) {
                                        showBellMenu = true
                                    } else {
                                        controller.toggleSubscribe()
                                    }
                                },
                                shape = CircleShape,
                                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = if (state.isSubscribedLocal) colors.surfaceVariant else colors.chipSelectedBg,
                                    contentColor = if (state.isSubscribedLocal) colors.textPrimary else colors.chipSelectedText,
                                ),
                                modifier = Modifier.height(34.dp),
                            ) {
                                if (state.isSubscribedLocal) {
                                    val bellIcon = when (state.notificationLevel) {
                                        AndroidNotificationLevel.ALL -> Icons.Filled.NotificationsActive
                                        AndroidNotificationLevel.NONE -> Icons.Filled.NotificationsOff
                                        AndroidNotificationLevel.PERSONALIZED -> Icons.Filled.NotificationsNone
                                    }
                                    Icon(
                                        imageVector = bellIcon,
                                        contentDescription = null,
                                        modifier = Modifier.size(16.dp),
                                    )
                                    Spacer(modifier = Modifier.width(4.dp))
                                    Text("Subscribed", fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                                } else {
                                    Text("Subscribe", fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                                }
                            }

                            DropdownMenu(
                                expanded = showBellMenu,
                                onDismissRequest = { showBellMenu = false },
                                containerColor = colors.surfaceElevated,
                            ) {
                                val notifs = watch?.notifications
                                if (notifs?.allParams != null) {
                                    DropdownMenuItem(
                                        text = { Text("All notifications", color = colors.textPrimary) },
                                        leadingIcon = {
                                            Icon(Icons.Filled.NotificationsActive, null, tint = colors.textPrimary)
                                        },
                                        onClick = {
                                            showBellMenu = false
                                            controller.setNotificationLevel(AndroidNotificationLevel.ALL)
                                        },
                                    )
                                }
                                if (notifs?.personalizedParams != null) {
                                    DropdownMenuItem(
                                        text = { Text("Personalized", color = colors.textPrimary) },
                                        leadingIcon = {
                                            Icon(Icons.Filled.NotificationsNone, null, tint = colors.textPrimary)
                                        },
                                        onClick = {
                                            showBellMenu = false
                                            controller.setNotificationLevel(AndroidNotificationLevel.PERSONALIZED)
                                        },
                                    )
                                }
                                if (notifs?.noneParams != null) {
                                    DropdownMenuItem(
                                        text = { Text("None", color = colors.textPrimary) },
                                        leadingIcon = {
                                            Icon(Icons.Filled.NotificationsOff, null, tint = colors.textPrimary)
                                        },
                                        onClick = {
                                            showBellMenu = false
                                            controller.setNotificationLevel(AndroidNotificationLevel.NONE)
                                        },
                                    )
                                }
                                DropdownMenuItem(
                                    text = { Text("Unsubscribe", color = colors.ytRed) },
                                    onClick = {
                                        showBellMenu = false
                                        controller.toggleSubscribe()
                                    },
                                )
                            }
                        }
                    }
                }

                // Horizontal YouTube Action Pills (Like|Dislike, Share, Save, Quality, Speed)
                item(key = "watch_actions") {
                    LazyRow(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 10.dp),
                        contentPadding = PaddingValues(horizontal = 12.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        item(key = "like_dislike") {
                            Row(
                                modifier = Modifier
                                    .height(36.dp)
                                    .clip(CircleShape)
                                    .background(colors.surfaceVariant),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Row(
                                    modifier = Modifier
                                        .clickable { controller.toggleLike() }
                                        .padding(horizontal = 14.dp, vertical = 8.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    Icon(
                                        imageVector = if (state.isLikedLocal) Icons.Filled.ThumbUp else Icons.Outlined.ThumbUp,
                                        contentDescription = "Like",
                                        tint = colors.textPrimary,
                                        modifier = Modifier.size(18.dp),
                                    )
                                    val likes = watch?.likesText.orEmpty().ifBlank { "Like" }
                                    Text(
                                        text = likes,
                                        color = colors.textPrimary,
                                        fontSize = 13.sp,
                                        fontWeight = FontWeight.Medium,
                                    )
                                }
                                VerticalDivider(
                                    modifier = Modifier.height(20.dp),
                                    thickness = 0.8.dp,
                                    color = colors.divider,
                                )
                                Row(
                                    modifier = Modifier
                                        .clickable { controller.toggleDislike() }
                                        .padding(horizontal = 14.dp, vertical = 8.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                                ) {
                                    Icon(
                                        imageVector = if (state.isDislikedLocal) Icons.Filled.ThumbDown else Icons.Outlined.ThumbDown,
                                        contentDescription = "Dislike",
                                        tint = colors.textPrimary,
                                        modifier = Modifier.size(18.dp),
                                    )
                                    val dislikes = watch?.dislikesText
                                    if (!dislikes.isNullOrBlank()) {
                                        Text(
                                            text = dislikes,
                                            color = colors.textPrimary,
                                            fontSize = 13.sp,
                                            fontWeight = FontWeight.Medium,
                                        )
                                    }
                                }
                            }
                        }

                        item(key = "share") {
                            ActionPill(
                                icon = Icons.Outlined.Share,
                                label = "Share",
                                onClick = {
                                    onShareVideo(
                                        watch?.title ?: activeVideo.title,
                                        "https://youtu.be/${activeVideo.id}",
                                    )
                                },
                            )
                        }

                        item(key = "save") {
                            ActionPill(
                                icon = Icons.AutoMirrored.Outlined.PlaylistAdd,
                                label = "Save",
                                onClick = { onSaveToPlaylistClick(activeVideo.id) },
                            )
                        }

                        item(key = "quality") {
                            val qLabel = state.qualities
                                .firstOrNull { it.id == state.selectedQualityId }
                                ?.label ?: "Auto"
                            ActionPill(
                                icon = Icons.Filled.Tune,
                                label = qLabel,
                                onClick = { showSettingsSheet = true },
                            )
                        }

                        item(key = "speed") {
                            ActionPill(
                                icon = Icons.Filled.Speed,
                                label = "${state.playbackSpeed}x",
                                onClick = { showSettingsSheet = true },
                            )
                        }
                    }
                }

                if (state.comments.isNotEmpty() || watch?.commentsToken != null) {
                    item(key = "comments_card") {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 12.dp, vertical = 4.dp)
                                .clip(RoundedCornerShape(12.dp))
                                .background(colors.surfaceVariant)
                                .clickable { showCommentsSheet = true }
                                .padding(12.dp),
                        ) {
                            Text(
                                text = "Comments",
                                color = colors.textPrimary,
                                fontSize = 14.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                            Spacer(modifier = Modifier.height(8.dp))
                            val first = state.comments.firstOrNull()
                            if (first != null) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    ChannelAvatar(
                                        url = first.avatarUrl,
                                        channelName = first.author,
                                        size = 24.dp,
                                    )
                                    Spacer(modifier = Modifier.width(8.dp))
                                    Text(
                                        text = first.text,
                                        color = colors.textPrimary,
                                        fontSize = 13.sp,
                                        maxLines = 2,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            } else {
                                Text(
                                    text = if (state.isLoadingComments) "Loading comments..." else "Tap to view comments",
                                    color = colors.textSecondary,
                                    fontSize = 13.sp,
                                )
                            }
                        }
                        Spacer(modifier = Modifier.height(10.dp))
                    }
                }

                val related = watch?.related.orEmpty()
                items(related, key = { "rel_${it.id}" }) { relVideo ->
                    FullBleedVideoCard(
                        video = relVideo,
                        onClick = { onVideoClick(relVideo) },
                        onChannelClick = relVideo.channelId?.let { cid ->
                            {
                                controller.minimize()
                                onChannelClick(cid)
                            }
                        },
                        onMoreClick = { onMoreClick(relVideo) },
                    )
                }
            }
        }
    }

    if (showSettingsSheet) {
        PlayerSettingsBottomSheet(
            state = state,
            onSelectQuality = {
                controller.selectQuality(it)
                showSettingsSheet = false
            },
            onSelectSpeed = {
                controller.setPlaybackSpeed(it)
                showSettingsSheet = false
            },
            onDismiss = { showSettingsSheet = false },
        )
    }

    if (showDescriptionSheet && state.watchData != null) {
        DescriptionBottomSheet(
            title = state.watchData.title,
            views = state.watchData.viewsText,
            published = state.watchData.publishedText,
            likes = state.watchData.likesText,
            description = state.watchData.description,
            onDismiss = { showDescriptionSheet = false },
        )
    }

    if (showCommentsSheet) {
        CommentsBottomSheet(
            state = state,
            onSelectSort = { controller.selectCommentSort(it) },
            onLikeComment = { controller.toggleCommentLike(it) },
            onLoadReplies = { controller.loadReplies(it) },
            onPostComment = { text, target -> controller.postComment(text, target) },
            onLoadMore = { controller.loadMoreComments() },
            onDismiss = { showCommentsSheet = false },
        )
    }
}

@Composable
private fun ActionPill(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    label: String,
    onClick: () -> Unit,
) {
    val colors = YtTheme.colors
    Row(
        modifier = Modifier
            .height(36.dp)
            .clip(CircleShape)
            .background(colors.surfaceVariant)
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = colors.textPrimary,
            modifier = Modifier.size(18.dp),
        )
        Text(
            text = label,
            color = colors.textPrimary,
            fontSize = 13.sp,
            fontWeight = FontWeight.Medium,
        )
    }
}

@kotlin.OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PlayerSettingsBottomSheet(
    state: PlayerUiState,
    onSelectQuality: (String) -> Unit,
    onSelectSpeed: (Float) -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = YtTheme.colors
    var subPage by remember { mutableStateOf("root") }
    val speeds = listOf(0.25f, 0.5f, 0.75f, 1.0f, 1.25f, 1.5f, 1.75f, 2.0f)

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = colors.surfaceElevated,
        shape = RoundedCornerShape(topStart = 16.dp, topEnd = 16.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(bottom = 24.dp),
        ) {
            when (subPage) {
                "root" -> {
                    val activeQ = state.qualities.firstOrNull { it.id == state.selectedQualityId }?.label ?: "Auto"
                    SettingsSheetItem(
                        title = "Quality",
                        value = activeQ,
                        onClick = { subPage = "quality" },
                    )
                    SettingsSheetItem(
                        title = "Playback speed",
                        value = if (state.playbackSpeed == 1.0f) "Normal" else "${state.playbackSpeed}x",
                        onClick = { subPage = "speed" },
                    )
                    state.watchData?.playerClientLabel?.let { src ->
                        HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
                        Text(
                            text = "Stream source: $src",
                            color = colors.textSecondary,
                            fontSize = 12.sp,
                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
                        )
                    }
                }

                "quality" -> {
                    Text(
                        text = "Quality",
                        color = colors.textPrimary,
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                    )
                    state.qualities.forEach { q ->
                        val selected = q.id == state.selectedQualityId
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onSelectQuality(q.id) }
                                .padding(horizontal = 16.dp, vertical = 13.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Box(modifier = Modifier.width(28.dp)) {
                                if (selected) {
                                    Icon(
                                        imageVector = Icons.Filled.Check,
                                        contentDescription = null,
                                        tint = colors.textPrimary,
                                        modifier = Modifier.size(18.dp),
                                    )
                                }
                            }
                            Text(
                                text = q.label,
                                color = colors.textPrimary,
                                fontSize = 15.sp,
                                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                            )
                            if (q.badge != null) {
                                Spacer(modifier = Modifier.width(6.dp))
                                Text(
                                    text = q.badge,
                                    color = colors.ytRed,
                                    fontSize = 10.sp,
                                    fontWeight = FontWeight.ExtraBold,
                                )
                            }
                        }
                    }
                }

                "speed" -> {
                    Text(
                        text = "Playback speed",
                        color = colors.textPrimary,
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                    )
                    speeds.forEach { sp ->
                        val selected = sp == state.playbackSpeed
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onSelectSpeed(sp) }
                                .padding(horizontal = 16.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Box(modifier = Modifier.width(28.dp)) {
                                if (selected) {
                                    Icon(
                                        imageVector = Icons.Filled.Check,
                                        contentDescription = null,
                                        tint = colors.textPrimary,
                                        modifier = Modifier.size(18.dp),
                                    )
                                }
                            }
                            Text(
                                text = if (sp == 1.0f) "Normal" else "${sp}x",
                                color = colors.textPrimary,
                                fontSize = 15.sp,
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SettingsSheetItem(title: String, value: String, onClick: () -> Unit) {
    val colors = YtTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 15.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text = title, color = colors.textPrimary, fontSize = 15.sp)
        Text(text = value, color = colors.textSecondary, fontSize = 14.sp)
    }
}

@kotlin.OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DescriptionBottomSheet(
    title: String,
    views: String,
    published: String,
    likes: String,
    description: String,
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
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp)
                .padding(bottom = 28.dp),
        ) {
            Text(
                text = "Description",
                color = colors.textPrimary,
                fontSize = 18.sp,
                fontWeight = FontWeight.Bold,
            )
            Spacer(modifier = Modifier.height(12.dp))
            HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
            Spacer(modifier = Modifier.height(12.dp))
            Text(
                text = title,
                color = colors.textPrimary,
                fontSize = 16.sp,
                fontWeight = FontWeight.SemiBold,
            )
            Spacer(modifier = Modifier.height(12.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceEvenly,
            ) {
                if (likes.isNotBlank()) StatColumn(likes, "Likes")
                if (views.isNotBlank()) StatColumn(views.replace(" views", ""), "Views")
                if (published.isNotBlank()) StatColumn(published, "Published")
            }
            Spacer(modifier = Modifier.height(14.dp))
            HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
            Spacer(modifier = Modifier.height(12.dp))
            Text(
                text = description.ifBlank { "No description." },
                color = colors.textPrimary,
                fontSize = 14.sp,
                lineHeight = 20.sp,
            )
        }
    }
}

@Composable
private fun StatColumn(value: String, label: String) {
    val colors = YtTheme.colors
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Text(value, color = colors.textPrimary, fontSize = 16.sp, fontWeight = FontWeight.Bold)
        Text(label, color = colors.textSecondary, fontSize = 12.sp)
    }
}

@kotlin.OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun CommentsBottomSheet(
    state: PlayerUiState,
    onSelectSort: (Int) -> Unit,
    onLikeComment: (AndroidCommentItem) -> Unit,
    onLoadReplies: (AndroidCommentItem) -> Unit,
    onPostComment: (String, AndroidCommentItem?) -> Unit,
    onLoadMore: () -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = YtTheme.colors
    var composerText by remember { mutableStateOf("") }
    var replyTarget by remember { mutableStateOf<AndroidCommentItem?>(null) }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = colors.surfaceElevated,
        shape = RoundedCornerShape(topStart = 16.dp, topEnd = 16.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .height(540.dp)
                .imePadding(),
        ) {
            Text(
                text = "Comments",
                color = colors.textPrimary,
                fontSize = 18.sp,
                fontWeight = FontWeight.Bold,
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
            )
            if (state.commentSortOptions.isNotEmpty()) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 6.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    state.commentSortOptions.forEachIndexed { idx, opt ->
                        val active = idx == state.selectedCommentSortIdx
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(8.dp))
                                .background(if (active) colors.chipSelectedBg else colors.chipUnselectedBg)
                                .clickable { onSelectSort(idx) }
                                .padding(horizontal = 12.dp, vertical = 6.dp),
                        ) {
                            Text(
                                text = opt.label,
                                color = if (active) colors.chipSelectedText else colors.chipUnselectedText,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Medium,
                            )
                        }
                    }
                }
            }
            HorizontalDivider(thickness = 0.5.dp, color = colors.divider)

            LazyColumn(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f),
                contentPadding = PaddingValues(bottom = 12.dp),
            ) {
                items(state.comments, key = { "c_${it.id}_${it.author}" }) { c ->
                    CommentRow(
                        comment = c,
                        replies = state.expandedReplies[c.id].orEmpty(),
                        isLoadingReplies = state.loadingReplyIds.contains(c.id),
                        onLike = { onLikeComment(c) },
                        onReplyClick = {
                            if (c.replyParams != null) replyTarget = c
                        },
                        onViewReplies = { onLoadReplies(c) },
                    )
                }
                if (state.commentsNextToken != null) {
                    item(key = "load_more_comments") {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(12.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            if (state.isLoadingComments) {
                                CircularProgressIndicator(
                                    color = colors.textSecondary,
                                    strokeWidth = 2.dp,
                                    modifier = Modifier.size(22.dp),
                                )
                            } else {
                                TextButton(onClick = onLoadMore) {
                                    Text("Load more comments", color = colors.linkBlue)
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
                        .padding(horizontal = 12.dp, vertical = 10.dp),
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
                                text = if (replyTarget != null) "Add a reply..." else "Add a comment...",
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
                            contentDescription = "Send",
                            tint = if (composerText.trim().isNotEmpty()) colors.linkBlue else colors.textSecondary,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun CommentRow(
    comment: AndroidCommentItem,
    replies: List<AndroidCommentItem>,
    isLoadingReplies: Boolean,
    onLike: () -> Unit,
    onReplyClick: () -> Unit,
    onViewReplies: () -> Unit,
) {
    val colors = YtTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.Top,
    ) {
        ChannelAvatar(url = comment.avatarUrl, channelName = comment.author, size = 30.dp)
        Spacer(modifier = Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            if (comment.isPinned) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                    modifier = Modifier.padding(bottom = 2.dp),
                ) {
                    Icon(
                        imageVector = Icons.Filled.PushPin,
                        contentDescription = null,
                        tint = colors.textSecondary,
                        modifier = Modifier.size(12.dp),
                    )
                    Text("Pinned", color = colors.textSecondary, fontSize = 11.sp)
                }
            }
            Text(
                text = "${comment.author} · ${comment.publishedText}",
                color = colors.textSecondary,
                fontSize = 12.sp,
            )
            Spacer(modifier = Modifier.height(3.dp))
            Text(
                text = comment.text,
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
                    modifier = Modifier.clickable(enabled = comment.likeActionParams != null || comment.unlikeActionParams != null) {
                        onLike()
                    },
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Icon(
                        imageVector = if (comment.isLiked) Icons.Filled.ThumbUp else Icons.Outlined.ThumbUp,
                        contentDescription = "Like comment",
                        tint = if (comment.isLiked) colors.linkBlue else colors.textSecondary,
                        modifier = Modifier.size(15.dp),
                    )
                    if (comment.likesText.isNotBlank()) {
                        Text(comment.likesText, color = colors.textSecondary, fontSize = 12.sp)
                    }
                }
                if (comment.isHearted) {
                    Icon(
                        imageVector = Icons.Filled.Favorite,
                        contentDescription = "Creator hearted",
                        tint = colors.ytRed,
                        modifier = Modifier.size(14.dp),
                    )
                }
                if (comment.replyParams != null) {
                    Text(
                        text = "Reply",
                        color = colors.textSecondary,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Medium,
                        modifier = Modifier.clickable { onReplyClick() },
                    )
                }
            }

            if (comment.repliesToken != null && replies.isEmpty()) {
                Spacer(modifier = Modifier.height(6.dp))
                if (isLoadingReplies) {
                    CircularProgressIndicator(
                        color = colors.linkBlue,
                        strokeWidth = 2.dp,
                        modifier = Modifier.size(16.dp),
                    )
                } else {
                    Text(
                        text = comment.replyCountText.ifBlank { "View replies" },
                        color = colors.linkBlue,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier.clickable { onViewReplies() },
                    )
                }
            }

            if (replies.isNotEmpty()) {
                Spacer(modifier = Modifier.height(8.dp))
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    replies.forEach { rep ->
                        Row(verticalAlignment = Alignment.Top) {
                            ChannelAvatar(url = rep.avatarUrl, channelName = rep.author, size = 22.dp)
                            Spacer(modifier = Modifier.width(8.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = "${rep.author} · ${rep.publishedText}",
                                    color = colors.textSecondary,
                                    fontSize = 11.sp,
                                )
                                Text(
                                    text = rep.text,
                                    color = colors.textPrimary,
                                    fontSize = 13.sp,
                                    lineHeight = 18.sp,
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
private fun YouTubeSlimSeekbar(
    progress: Float,
    buffered: Float,
    isDragging: Boolean,
    activeColor: Color,
    onScrubStart: (Float) -> Unit,
    onScrubMove: (Float) -> Unit,
    onScrubEnd: () -> Unit,
    onTapSeek: (Float) -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .height(22.dp)
            .pointerInput(Unit) {
                detectTapGestures { offset ->
                    val frac = if (size.width > 0) (offset.x / size.width.toFloat()).coerceIn(0f, 1f) else 0f
                    onTapSeek(frac)
                }
            }
            .pointerInput(Unit) {
                detectHorizontalDragGestures(
                    onDragStart = { offset ->
                        val frac = if (size.width > 0) (offset.x / size.width.toFloat()).coerceIn(0f, 1f) else 0f
                        onScrubStart(frac)
                    },
                    onHorizontalDrag = { change, _ ->
                        change.consume()
                        val frac = if (size.width > 0) (change.position.x / size.width.toFloat()).coerceIn(0f, 1f) else 0f
                        onScrubMove(frac)
                    },
                    onDragEnd = { onScrubEnd() },
                    onDragCancel = { onScrubEnd() },
                )
            },
        contentAlignment = Alignment.BottomCenter,
    ) {
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(16.dp),
        ) {
            val trackHeight = (if (isDragging) 4.dp else 2.5.dp).toPx()
            val dotRadius = (if (isDragging) 7.5.dp else 5.5.dp).toPx()
            val trackY = size.height - dotRadius - trackHeight / 2f
            val corner = CornerRadius(trackHeight / 2f, trackHeight / 2f)

            // Inactive background track
            drawRoundRect(
                color = Color(0x4DFFFFFF),
                topLeft = Offset(0f, trackY),
                size = Size(size.width, trackHeight),
                cornerRadius = corner,
            )

            // Buffered progress track
            val bufW = size.width * buffered.coerceIn(0f, 1f)
            if (bufW > 0f) {
                drawRoundRect(
                    color = Color(0x88FFFFFF),
                    topLeft = Offset(0f, trackY),
                    size = Size(bufW, trackHeight),
                    cornerRadius = corner,
                )
            }

            // Active played track
            val playedX = (size.width * progress.coerceIn(0f, 1f)).coerceIn(0f, size.width)
            if (playedX > 0f) {
                drawRoundRect(
                    color = activeColor,
                    topLeft = Offset(0f, trackY),
                    size = Size(playedX, trackHeight),
                    cornerRadius = corner,
                )
            }

            // Crisp YouTube red scrubber dot
            val dotX = playedX.coerceIn(dotRadius, (size.width - dotRadius).coerceAtLeast(dotRadius))
            drawCircle(
                color = activeColor,
                radius = dotRadius,
                center = Offset(dotX, trackY + trackHeight / 2f),
            )
        }
    }
}

private fun formatMillis(ms: Long): String {
    val totalSecs = (ms / 1000L).coerceAtLeast(0L)
    val h = totalSecs / 3600L
    val m = (totalSecs % 3600L) / 60L
    val s = totalSecs % 60L
    return if (h > 0L) "%d:%02d:%02d".format(h, m, s) else "%d:%02d".format(m, s)
}
