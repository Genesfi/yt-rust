package com.ytrust.android.ui.screens.watch

import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.annotation.OptIn
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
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
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.FastForward
import androidx.compose.material.icons.filled.FastRewind
import androidx.compose.material.icons.filled.Fullscreen
import androidx.compose.material.icons.filled.FullscreenExit
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.NotificationsNone
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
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
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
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
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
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
import uniffi.yt_core_ffi.AndroidVideoItem
import kotlin.math.roundToInt

/**
 * YouTube Android-style Mini-Player bar docked directly above the bottom navigation bar.
 */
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
        // Thin red progress bar at bottom edge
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

/**
 * Full-screen / portrait Watch screen overlay with swipe-down to Mini-Player,
 * custom YouTube Android player controls, double-tap seek, description/comments/settings bottom sheets.
 */
@OptIn(UnstableApi::class)
@Composable
fun WatchPlayerOverlay(
    state: PlayerUiState,
    controller: YtPlayerController,
    onChannelClick: (String) -> Unit,
    onVideoClick: (AndroidVideoItem) -> Unit,
    onMoreClick: (AndroidVideoItem) -> Unit,
    onShareVideo: (String, String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val activeVideo = state.activeVideo ?: return
    val colors = YtTheme.colors

    var dragOffsetY by remember { mutableFloatStateOf(0f) }
    var showControls by remember { mutableStateOf(true) }
    var seekRippleSide by remember { mutableStateOf<Int?>(null) } // -1 left, +1 right
    var showSettingsSheet by remember { mutableStateOf(false) }
    var showDescriptionSheet by remember { mutableStateOf(false) }
    var showCommentsSheet by remember { mutableStateOf(false) }

    // Auto-hide player controls after 3.5s while playing
    LaunchedEffect(showControls, state.isPlaying) {
        if (showControls && state.isPlaying) {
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
        // Video Player Surface + YouTube Controls + Swipe-down-to-MiniPlayer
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

            // Double-tap seek feedback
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

            // Buffering / resolving indicator
            if (state.isLoadingWatch || state.isBuffering) {
                CircularProgressIndicator(
                    color = Color.White,
                    strokeWidth = 3.dp,
                    modifier = Modifier
                        .align(Alignment.Center)
                        .size(40.dp),
                )
            }

            // Error overlay with retry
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

            // Custom YouTube Android Player Controls Overlay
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
                    // Top bar (minimize chevron + settings gear)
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
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            IconButton(onClick = { showSettingsSheet = true }) {
                                Icon(
                                    imageVector = Icons.Filled.Settings,
                                    contentDescription = "Player settings",
                                    tint = Color.White,
                                    modifier = Modifier.size(22.dp),
                                )
                            }
                        }
                    }

                    // Center Transport Controls (Prev / Play-Pause / Next)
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

                    // Bottom bar: timestamp / Live badge + fullscreen + red seekbar
                    Column(
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .fillMaxWidth()
                            .padding(horizontal = 10.dp, vertical = 4.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            if (state.watchData?.isLive == true) {
                                Row(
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
                                Text(
                                    text = "${formatMillis(state.positionMs)} / ${formatMillis(state.durationMs)}",
                                    color = Color.White,
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.Medium,
                                )
                            }
                            IconButton(
                                onClick = { controller.setFullscreen(!state.isFullscreen) },
                                modifier = Modifier.size(32.dp),
                            ) {
                                Icon(
                                    imageVector = if (state.isFullscreen) Icons.Filled.FullscreenExit else Icons.Filled.Fullscreen,
                                    contentDescription = "Fullscreen",
                                    tint = Color.White,
                                    modifier = Modifier.size(22.dp),
                                )
                            }
                        }

                        if (state.watchData?.isLive != true) {
                            val maxDur = state.durationMs.coerceAtLeast(1L).toFloat()
                            var dragging by remember { mutableStateOf(false) }
                            var dragPos by remember { mutableFloatStateOf(0f) }
                            val sliderVal = if (dragging) dragPos else state.positionMs.toFloat().coerceIn(0f, maxDur)

                            Slider(
                                value = sliderVal,
                                onValueChange = {
                                    dragging = true
                                    dragPos = it
                                },
                                onValueChangeFinished = {
                                    dragging = false
                                    controller.seekTo(dragPos.toLong())
                                },
                                valueRange = 0f..maxDur,
                                colors = SliderDefaults.colors(
                                    thumbColor = colors.ytRed,
                                    activeTrackColor = colors.ytRed,
                                    inactiveTrackColor = Color(0x55FFFFFF),
                                ),
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(24.dp),
                            )
                        }
                    }
                }
            }
        }

        // Scrollable Watch Metadata, Actions, Comments preview & Related videos (hidden in fullscreen)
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

                // Channel row + Subscribe pill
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
                        Button(
                            onClick = { controller.toggleSubscribeLocal() },
                            shape = CircleShape,
                            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 0.dp),
                            colors = ButtonDefaults.buttonColors(
                                containerColor = if (state.isSubscribedLocal) colors.surfaceVariant else colors.chipSelectedBg,
                                contentColor = if (state.isSubscribedLocal) colors.textPrimary else colors.chipSelectedText,
                            ),
                            modifier = Modifier.height(34.dp),
                        ) {
                            if (state.isSubscribedLocal) {
                                Icon(
                                    imageVector = Icons.Filled.NotificationsNone,
                                    contentDescription = null,
                                    modifier = Modifier.size(16.dp),
                                )
                                Spacer(modifier = Modifier.width(4.dp))
                                Text("Subscribed", fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                            } else {
                                Text("Subscribe", fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                            }
                        }
                    }
                }

                // Horizontal YouTube Action Pills (Like|Dislike, Share, Quality, Speed)
                item(key = "watch_actions") {
                    LazyRow(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 10.dp),
                        contentPadding = PaddingValues(horizontal = 12.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        // Joined Like | Dislike pill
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
                                        .clickable { controller.toggleLikeLocal() }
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
                                        .clickable { controller.toggleDislikeLocal() }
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

                        // Share pill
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

                        // Quality pill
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

                        // Speed pill
                        item(key = "speed") {
                            ActionPill(
                                icon = Icons.Filled.Speed,
                                label = "${state.playbackSpeed}x",
                                onClick = { showSettingsSheet = true },
                            )
                        }
                    }
                }

                // YouTube Android rounded Comments Teaser Card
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

                // Related Videos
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
            comments = state.comments,
            hasMore = state.commentsNextToken != null,
            isLoading = state.isLoadingComments,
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
    var subPage by remember { mutableStateOf("root") } // root | quality | speed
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
    comments: List<AndroidCommentItem>,
    hasMore: Boolean,
    isLoading: Boolean,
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
                .height(520.dp),
        ) {
            Text(
                text = "Comments",
                color = colors.textPrimary,
                fontSize = 18.sp,
                fontWeight = FontWeight.Bold,
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
            )
            HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(bottom = 24.dp),
            ) {
                items(comments, key = { "c_${it.id}_${it.author}" }) { c ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 14.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.Top,
                    ) {
                        ChannelAvatar(url = c.avatarUrl, channelName = c.author, size = 30.dp)
                        Spacer(modifier = Modifier.width(12.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "${c.author} · ${c.publishedText}",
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
                            if (c.likesText.isNotBlank() || c.replyCountText.isNotBlank()) {
                                Spacer(modifier = Modifier.height(6.dp))
                                Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                                    if (c.likesText.isNotBlank()) {
                                        Text(
                                            text = "👍 ${c.likesText}",
                                            color = colors.textSecondary,
                                            fontSize = 12.sp,
                                        )
                                    }
                                    if (c.replyCountText.isNotBlank()) {
                                        Text(
                                            text = c.replyCountText,
                                            color = colors.linkBlue,
                                            fontSize = 12.sp,
                                            fontWeight = FontWeight.SemiBold,
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
                if (hasMore) {
                    item(key = "load_more_comments") {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(12.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            if (isLoading) {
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
