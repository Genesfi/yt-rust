package com.ytrust.android.ui.screens.watch

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.media.AudioManager
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.Toast
import androidx.annotation.OptIn
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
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
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.automirrored.filled.VolumeUp
import androidx.compose.material.icons.automirrored.outlined.PlaylistAdd
import androidx.compose.material.icons.filled.Bedtime
import androidx.compose.material.icons.filled.BrightnessHigh
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.ClosedCaption
import androidx.compose.material.icons.filled.ClosedCaptionOff
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.FastForward
import androidx.compose.material.icons.filled.FastRewind
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.Fullscreen
import androidx.compose.material.icons.filled.FullscreenExit
import androidx.compose.material.icons.filled.Headphones
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.NotificationsActive
import androidx.compose.material.icons.filled.NotificationsNone
import androidx.compose.material.icons.filled.NotificationsOff
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PictureInPictureAlt
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.PushPin
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.SkipNext
import androidx.compose.material.icons.filled.SkipPrevious
import androidx.compose.material.icons.filled.Speed
import androidx.compose.material.icons.filled.ThumbDown
import androidx.compose.material.icons.filled.ThumbUp
import androidx.compose.material.icons.filled.Tune
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.ThumbDown
import androidx.compose.material.icons.outlined.ThumbUp
import androidx.compose.material3.AlertDialog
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
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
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
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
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
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import uniffi.yt_core_ffi.AndroidChapter
import uniffi.yt_core_ffi.AndroidCommentItem
import uniffi.yt_core_ffi.AndroidHeatmapPoint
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
    isInPipMode: Boolean = false,
    onEnterPip: () -> Unit = {},
    modifier: Modifier = Modifier,
) {
    val activeVideo = state.activeVideo ?: return
    val colors = YtTheme.colors
    val context = LocalContext.current
    val activity = context as? Activity
    val audioManager = remember(context) {
        context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    }

    if (isInPipMode) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.Black),
        ) {
            WatchVideoSurface(
                controller = controller,
                isZoomFill = state.isZoomFill,
                audioOnlyMode = state.audioOnlyMode,
                thumbnailUrl = activeVideo.thumbnailUrl,
            )
        }
        return
    }

    var dragOffsetY by remember { mutableFloatStateOf(0f) }
    var showControls by remember { mutableStateOf(true) }
    var isScrubbing by remember { mutableStateOf(false) }
    var seekRippleSide by remember { mutableStateOf<Int?>(null) }
    var zoomHudLabel by remember { mutableStateOf<String?>(null) }
    var fsAdjustHud by remember { mutableStateOf<Pair<Boolean, Int>?>(null) } // isBrightness to percent
    var showSettingsSheet by remember { mutableStateOf(false) }
    var showDescriptionSheet by remember { mutableStateOf(false) }
    var showCommentsSheet by remember { mutableStateOf(false) }
    var showChaptersSheet by remember { mutableStateOf(false) }
    var showTranscriptSheet by remember { mutableStateOf(false) }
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

    LaunchedEffect(zoomHudLabel) {
        if (zoomHudLabel != null) {
            delay(1100)
            zoomHudLabel = null
        }
    }

    LaunchedEffect(fsAdjustHud) {
        if (fsAdjustHud != null) {
            delay(900)
            fsAdjustHud = null
        }
    }

    val config = LocalConfiguration.current
    val isTabletTwoPane = !state.isFullscreen && config.screenWidthDp >= 840

    val playerSurface: @Composable (Modifier) -> Unit = { playerMod ->
        Box(
            modifier = playerMod
                .background(Color.Black)
                // Two-finger pinch-to-zoom toggle (Original vs Zoomed to fill)
                .pointerInput(Unit) {
                    awaitEachGesture {
                        awaitFirstDown(requireUnconsumed = false)
                        var zoomAccum = 1f
                        do {
                            val event = awaitPointerEvent()
                            if (event.changes.count { it.pressed } >= 2) {
                                zoomAccum *= event.calculateZoom()
                                if (zoomAccum > 1.12f) {
                                    controller.setZoomFill(true)
                                    zoomHudLabel = "Zoomed to fill"
                                    zoomAccum = 1f
                                    event.changes.forEach { it.consume() }
                                } else if (zoomAccum < 0.88f) {
                                    controller.setZoomFill(false)
                                    zoomHudLabel = "Original"
                                    zoomAccum = 1f
                                    event.changes.forEach { it.consume() }
                                }
                            }
                        } while (event.changes.any { it.pressed })
                    }
                }
                // Portrait swipe-down to miniplayer OR Fullscreen brightness/volume vertical swipe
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
                    } else {
                        var activeLeft = true
                        var brightnessLevel = activity?.window?.attributes?.screenBrightness
                            ?.takeIf { it in 0.01f..1f } ?: 0.5f
                        var volumeAccum = 0f
                        detectVerticalDragGestures(
                            onDragStart = { startOffset ->
                                activeLeft = startOffset.x < size.width / 2f
                                brightnessLevel = activity?.window?.attributes?.screenBrightness
                                    ?.takeIf { it in 0.01f..1f } ?: 0.5f
                                volumeAccum = 0f
                            },
                            onVerticalDrag = { _, dragAmount ->
                                if (activeLeft) {
                                    brightnessLevel = (brightnessLevel - dragAmount / 550f).coerceIn(0.05f, 1f)
                                    activity?.window?.let { win ->
                                        val lp = win.attributes
                                        lp.screenBrightness = brightnessLevel
                                        win.attributes = lp
                                    }
                                    fsAdjustHud = true to (brightnessLevel * 100f).roundToInt()
                                } else {
                                    volumeAccum -= dragAmount
                                    val maxVol = audioManager.getStreamMaxVolume(AudioManager.STREAM_MUSIC).coerceAtLeast(1)
                                    val stepPx = 38f
                                    if (kotlin.math.abs(volumeAccum) >= stepPx) {
                                        val steps = (volumeAccum / stepPx).toInt()
                                        volumeAccum -= steps * stepPx
                                        val cur = audioManager.getStreamVolume(AudioManager.STREAM_MUSIC)
                                        val nextVol = (cur + steps).coerceIn(0, maxVol)
                                        audioManager.setStreamVolume(AudioManager.STREAM_MUSIC, nextVol, 0)
                                        fsAdjustHud = false to ((nextVol.toFloat() / maxVol) * 100f).roundToInt()
                                    }
                                }
                            },
                        )
                    }
                }
                // Tap, Double-Tap (-10s / +10s), and Hold-to-2x Speed
                .pointerInput(Unit) {
                    coroutineScope {
                        detectTapGestures(
                            onPress = {
                                val holdJob = launch {
                                    delay(420)
                                    controller.setHold2x(true)
                                }
                                tryAwaitRelease()
                                holdJob.cancel()
                                controller.setHold2x(false)
                            },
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
                    }
                },
        ) {
            AndroidView(
                factory = { ctx ->
                    PlayerView(ctx).apply {
                        useController = false
                        resizeMode = if (state.isZoomFill) {
                            AspectRatioFrameLayout.RESIZE_MODE_ZOOM
                        } else {
                            AspectRatioFrameLayout.RESIZE_MODE_FIT
                        }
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
                    val targetResize = if (state.isZoomFill) {
                        AspectRatioFrameLayout.RESIZE_MODE_ZOOM
                    } else {
                        AspectRatioFrameLayout.RESIZE_MODE_FIT
                    }
                    if (view.resizeMode != targetResize) {
                        view.resizeMode = targetResize
                    }
                },
                modifier = Modifier.fillMaxSize(),
            )

            // Audio-only mode cover art backdrop
            if (state.audioOnlyMode) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(Color.Black),
                    contentAlignment = Alignment.Center,
                ) {
                    AsyncImage(
                        model = activeVideo.thumbnailUrl,
                        contentDescription = null,
                        contentScale = ContentScale.Crop,
                        alpha = 0.35f,
                        modifier = Modifier.fillMaxSize(),
                    )
                    Row(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(Color(0xAA000000))
                            .padding(horizontal = 14.dp, vertical = 7.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(Icons.Filled.Headphones, null, tint = Color.White, modifier = Modifier.size(18.dp))
                        Text("Audio only", color = Color.White, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                    }
                }
            }

            // Hold-to-2x speed pill at top center
            if (state.isHolding2x) {
                Row(
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .padding(top = 14.dp)
                        .clip(CircleShape)
                        .background(Color(0xAA000000))
                        .padding(horizontal = 14.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    Text("2x", color = Color.White, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                    Icon(Icons.Filled.FastForward, null, tint = Color.White, modifier = Modifier.size(16.dp))
                }
            }

            // Pinch-to-zoom HUD pill
            zoomHudLabel?.let { label ->
                Box(
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .padding(top = 14.dp)
                        .clip(CircleShape)
                        .background(Color(0xAA000000))
                        .padding(horizontal = 14.dp, vertical = 6.dp),
                ) {
                    Text(label, color = Color.White, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                }
            }

            // Fullscreen Brightness / Volume HUD
            fsAdjustHud?.let { (isBrightness, pct) ->
                Row(
                    modifier = Modifier
                        .align(Alignment.Center)
                        .clip(CircleShape)
                        .background(Color(0xAA000000))
                        .padding(horizontal = 16.dp, vertical = 9.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(
                        imageVector = if (isBrightness) Icons.Filled.BrightnessHigh else Icons.AutoMirrored.Filled.VolumeUp,
                        contentDescription = null,
                        tint = Color.White,
                        modifier = Modifier.size(20.dp),
                    )
                    Text("$pct%", color = Color.White, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                }
            }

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
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            if (!state.isFullscreen) {
                                IconButton(onClick = onEnterPip) {
                                    Icon(
                                        imageVector = Icons.Filled.PictureInPictureAlt,
                                        contentDescription = "Picture in picture",
                                        tint = Color.White,
                                        modifier = Modifier.size(21.dp),
                                    )
                                }
                            }
                            if (state.watchData?.captions?.isNotEmpty() == true) {
                                IconButton(onClick = { controller.toggleCaptionsQuick() }) {
                                    Icon(
                                        imageVector = if (state.captionsEnabled) {
                                            Icons.Filled.ClosedCaption
                                        } else {
                                            Icons.Filled.ClosedCaptionOff
                                        },
                                        contentDescription = "Captions",
                                        tint = Color.White,
                                        modifier = Modifier.size(24.dp),
                                    )
                                }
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
                                val chapters = state.watchData?.chapters.orEmpty()
                                val posSecs = displayPosMs / 1000.0
                                val activeChapter = chapters.lastOrNull { it.startSecs <= posSecs }
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                    modifier = Modifier.weight(1f, fill = false),
                                ) {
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
                                    if (activeChapter != null) {
                                        Box(
                                            modifier = Modifier
                                                .clip(CircleShape)
                                                .background(Color(0x66000000))
                                                .clickable { showChaptersSheet = true }
                                                .padding(horizontal = 9.dp, vertical = 3.dp),
                                        ) {
                                            Text(
                                                text = "${activeChapter.title} ›",
                                                color = Color.White,
                                                fontSize = 12.sp,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                        }
                                    }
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
                                durationSecs = dur / 1000.0,
                                heatmap = state.watchData?.heatmap.orEmpty(),
                                chapters = state.watchData?.chapters.orEmpty(),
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
    }

    val watch = state.watchData
    val related = watch?.related.orEmpty()

    Column(
        modifier = modifier
            .fillMaxSize()
            .offset { IntOffset(0, dragOffsetY.roundToInt().coerceAtLeast(0)) }
            .background(if (state.isFullscreen) Color.Black else colors.background)
            .then(if (!state.isFullscreen) Modifier.statusBarsPadding() else Modifier),
    ) {
        when {
            state.isFullscreen -> {
                playerSurface(Modifier.fillMaxSize())
            }
            isTabletTwoPane -> {
                Row(modifier = Modifier.fillMaxSize()) {
                    Column(
                        modifier = Modifier
                            .weight(0.60f)
                            .fillMaxHeight(),
                    ) {
                        playerSurface(
                            Modifier
                                .fillMaxWidth()
                                .aspectRatio(16f / 9f),
                        )
                        LazyColumn(
                            modifier = Modifier
                                .fillMaxWidth()
                                .weight(1f)
                                .background(colors.background)
                                .navigationBarsPadding(),
                            contentPadding = PaddingValues(bottom = 24.dp),
                        ) {
                            watchMetadataSection(
                                activeVideo = activeVideo,
                                watch = watch,
                                state = state,
                                controller = controller,
                                showBellMenu = showBellMenu,
                                onShowBellMenuChange = { showBellMenu = it },
                                onShowDescription = { if (watch != null) showDescriptionSheet = true },
                                onShowComments = { showCommentsSheet = true },
                                onShowSettings = { showSettingsSheet = true },
                                onChannelClick = onChannelClick,
                                onSaveToPlaylistClick = onSaveToPlaylistClick,
                                onShareVideo = onShareVideo,
                            )
                        }
                    }
                    VerticalDivider(thickness = 0.5.dp, color = colors.divider)
                    LazyColumn(
                        modifier = Modifier
                            .weight(0.40f)
                            .fillMaxHeight()
                            .background(colors.background)
                            .navigationBarsPadding(),
                        contentPadding = PaddingValues(bottom = 24.dp),
                    ) {
                        item(key = "up_next_hdr") {
                            Text(
                                text = "Up next",
                                color = colors.textPrimary,
                                fontSize = 16.sp,
                                fontWeight = FontWeight.Bold,
                                modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
                            )
                        }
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
            else -> {
                playerSurface(
                    Modifier
                        .fillMaxWidth()
                        .aspectRatio(16f / 9f),
                )
                LazyColumn(
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f)
                        .background(colors.background)
                        .navigationBarsPadding(),
                    contentPadding = PaddingValues(bottom = 24.dp),
                ) {
                    watchMetadataSection(
                        activeVideo = activeVideo,
                        watch = watch,
                        state = state,
                        controller = controller,
                        showBellMenu = showBellMenu,
                        onShowBellMenuChange = { showBellMenu = it },
                        onShowDescription = { if (watch != null) showDescriptionSheet = true },
                        onShowComments = { showCommentsSheet = true },
                        onShowSettings = { showSettingsSheet = true },
                        onChannelClick = onChannelClick,
                        onSaveToPlaylistClick = onSaveToPlaylistClick,
                        onShareVideo = onShareVideo,
                    )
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
            onSelectCaption = { idx, tlang ->
                controller.selectCaption(idx, tlang)
                showSettingsSheet = false
            },
            onSelectAudioTrack = { idx ->
                controller.selectAudioTrack(idx)
                showSettingsSheet = false
            },
            onToggleAudioOnly = {
                controller.toggleAudioOnlyMode()
                showSettingsSheet = false
            },
            onToggleBackgroundPlayback = {
                controller.toggleBackgroundPlayback()
            },
            onSetSleepMinutes = { mins ->
                controller.setSleepTimerMinutes(mins)
                showSettingsSheet = false
            },
            onSetSleepEndOfVideo = {
                controller.setSleepTimerEndOfVideo()
                showSettingsSheet = false
            },
            onCancelSleepTimer = {
                controller.cancelSleepTimer()
                showSettingsSheet = false
            },
            onDismiss = { showSettingsSheet = false },
        )
    }

    if (showDescriptionSheet && state.watchData != null) {
        val hasTranscript = state.watchData.transcriptParams != null || state.watchData.captions.isNotEmpty()
        DescriptionBottomSheet(
            title = state.watchData.title,
            views = state.watchData.viewsText,
            published = state.watchData.publishedText,
            likes = state.watchData.likesText,
            description = state.watchData.description,
            hasTranscript = hasTranscript,
            onShowTranscript = {
                showDescriptionSheet = false
                controller.loadTranscript()
                showTranscriptSheet = true
            },
            onDismiss = { showDescriptionSheet = false },
        )
    }

    if (showChaptersSheet && state.watchData != null) {
        ChaptersBottomSheet(
            chapters = state.watchData.chapters,
            currentPositionMs = state.positionMs,
            onSeekToMs = { posMs ->
                controller.seekTo(posMs)
                showChaptersSheet = false
            },
            onDismiss = { showChaptersSheet = false },
        )
    }

    if (showTranscriptSheet) {
        TranscriptBottomSheet(
            title = state.watchData?.title.orEmpty(),
            state = state,
            onRetry = { controller.loadTranscript() },
            onSeekToMs = { posMs -> controller.seekTo(posMs) },
            onDismiss = { showTranscriptSheet = false },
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

@OptIn(UnstableApi::class)
@Composable
private fun WatchVideoSurface(
    controller: YtPlayerController,
    isZoomFill: Boolean,
    audioOnlyMode: Boolean,
    thumbnailUrl: String,
) {
    AndroidView(
        factory = { ctx ->
            PlayerView(ctx).apply {
                useController = false
                resizeMode = if (isZoomFill) {
                    AspectRatioFrameLayout.RESIZE_MODE_ZOOM
                } else {
                    AspectRatioFrameLayout.RESIZE_MODE_FIT
                }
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
            val targetResize = if (isZoomFill) {
                AspectRatioFrameLayout.RESIZE_MODE_ZOOM
            } else {
                AspectRatioFrameLayout.RESIZE_MODE_FIT
            }
            if (view.resizeMode != targetResize) {
                view.resizeMode = targetResize
            }
        },
        modifier = Modifier.fillMaxSize(),
    )

    if (audioOnlyMode) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.Black),
            contentAlignment = Alignment.Center,
        ) {
            AsyncImage(
                model = thumbnailUrl,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                alpha = 0.35f,
                modifier = Modifier.fillMaxSize(),
            )
            Icon(
                imageVector = Icons.Filled.Headphones,
                contentDescription = null,
                tint = Color.White,
                modifier = Modifier.size(32.dp),
            )
        }
    }
}

private fun LazyListScope.watchMetadataSection(
    activeVideo: AndroidVideoItem,
    watch: uniffi.yt_core_ffi.AndroidWatchData?,
    state: PlayerUiState,
    controller: YtPlayerController,
    showBellMenu: Boolean,
    onShowBellMenuChange: (Boolean) -> Unit,
    onShowDescription: () -> Unit,
    onShowComments: () -> Unit,
    onShowSettings: () -> Unit,
    onChannelClick: (String) -> Unit,
    onSaveToPlaylistClick: (String) -> Unit,
    onShareVideo: (String, String) -> Unit,
) {
    item(key = "watch_meta") {
        val colors = YtTheme.colors
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                ) { onShowDescription() }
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

    item(key = "watch_channel") {
        val colors = YtTheme.colors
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
                            onShowBellMenuChange(true)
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
                    onDismissRequest = { onShowBellMenuChange(false) },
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
                                onShowBellMenuChange(false)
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
                                onShowBellMenuChange(false)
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
                                onShowBellMenuChange(false)
                                controller.setNotificationLevel(AndroidNotificationLevel.NONE)
                            },
                        )
                    }
                    DropdownMenuItem(
                        text = { Text("Unsubscribe", color = colors.ytRed) },
                        onClick = {
                            onShowBellMenuChange(false)
                            controller.toggleSubscribe()
                        },
                    )
                }
            }
        }
    }

    item(key = "watch_actions") {
        val colors = YtTheme.colors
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
                    onClick = onShowSettings,
                )
            }

            item(key = "speed") {
                ActionPill(
                    icon = Icons.Filled.Speed,
                    label = "${state.playbackSpeed}x",
                    onClick = onShowSettings,
                )
            }
        }
    }

    if (state.comments.isNotEmpty() || watch?.commentsToken != null) {
        item(key = "comments_card") {
            val colors = YtTheme.colors
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 4.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(colors.surfaceVariant)
                    .clickable { onShowComments() }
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
    onSelectCaption: (Int?, String?) -> Unit,
    onSelectAudioTrack: (Int) -> Unit,
    onToggleAudioOnly: () -> Unit,
    onToggleBackgroundPlayback: () -> Unit,
    onSetSleepMinutes: (Int) -> Unit,
    onSetSleepEndOfVideo: () -> Unit,
    onCancelSleepTimer: () -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = YtTheme.colors
    var subPage by remember { mutableStateOf("root") }
    var showCustomSleepDialog by remember { mutableStateOf(false) }
    var customSleepMinutesText by remember { mutableStateOf("25") }
    val speeds = listOf(0.25f, 0.5f, 0.75f, 1.0f, 1.25f, 1.5f, 1.75f, 2.0f)
    val captions = state.watchData?.captions.orEmpty()
    val tlangs = state.watchData?.translationLanguages.orEmpty()
    val audioTracks = state.watchData?.audioTracks.orEmpty()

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
                    val activeCap = if (!state.captionsEnabled) {
                        if (captions.isEmpty()) "Unavailable" else "Off"
                    } else {
                        val baseName = captions.getOrNull(state.selectedCaptionIndex)?.name ?: "On"
                        val tlangName = state.selectedCaptionTlang?.let { code ->
                            tlangs.firstOrNull { it.code == code }?.name ?: code
                        }
                        if (tlangName != null) "$baseName -> $tlangName" else baseName
                    }
                    SettingsSheetItem(
                        title = "Captions",
                        value = activeCap,
                        onClick = { if (captions.isNotEmpty()) subPage = "captions" },
                    )
                    SettingsSheetItem(
                        title = "Playback speed",
                        value = if (state.playbackSpeed == 1.0f) "Normal" else "${state.playbackSpeed}x",
                        onClick = { subPage = "speed" },
                    )
                    if (audioTracks.size > 1) {
                        val activeAudio = audioTracks.getOrNull(state.selectedAudioTrackIndex)?.label ?: "Default"
                        SettingsSheetItem(
                            title = "Audio track",
                            value = activeAudio,
                            onClick = { subPage = "audio" },
                        )
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable(onClick = onToggleAudioOnly)
                            .padding(horizontal = 16.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(text = "Audio-only mode", color = colors.textPrimary, fontSize = 15.sp)
                        Switch(
                            checked = state.audioOnlyMode,
                            onCheckedChange = { onToggleAudioOnly() },
                        )
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable(onClick = onToggleBackgroundPlayback)
                            .padding(horizontal = 16.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(text = "Background playback", color = colors.textPrimary, fontSize = 15.sp)
                        Switch(
                            checked = state.backgroundPlaybackEnabled,
                            onCheckedChange = { onToggleBackgroundPlayback() },
                        )
                    }
                    val sleepLabel = when {
                        state.sleepTimerEndOfVideo -> "End of video"
                        state.sleepTimerRemainingMs != null -> formatMillis(state.sleepTimerRemainingMs)
                        else -> "Off"
                    }
                    SettingsSheetItem(
                        title = "Sleep timer",
                        value = sleepLabel,
                        onClick = { subPage = "sleep" },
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

                "captions" -> {
                    Text(
                        text = "Captions",
                        color = colors.textPrimary,
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                    )
                    SettingsRadioRow(
                        label = "Off",
                        selected = !state.captionsEnabled,
                        onClick = { onSelectCaption(null, null) },
                    )
                    captions.forEachIndexed { idx, cap ->
                        val selected = state.captionsEnabled &&
                            state.selectedCaptionIndex == idx &&
                            state.selectedCaptionTlang == null
                        val suffix = if (cap.isAuto) " (auto-generated)" else ""
                        SettingsRadioRow(
                            label = "${cap.name}$suffix",
                            selected = selected,
                            onClick = { onSelectCaption(idx, null) },
                        )
                    }
                    if (tlangs.isNotEmpty() && captions.isNotEmpty()) {
                        HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
                        SettingsSheetItem(
                            title = "Auto-translate",
                            value = state.selectedCaptionTlang?.let { code ->
                                tlangs.firstOrNull { it.code == code }?.name ?: code
                            } ?: "Choose language",
                            onClick = { subPage = "tlang" },
                        )
                    }
                }

                "tlang" -> {
                    Text(
                        text = "Auto-translate",
                        color = colors.textPrimary,
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                    )
                    val baseIdx = state.selectedCaptionIndex ?: 0
                    tlangs.forEach { lang ->
                        val selected = state.captionsEnabled && state.selectedCaptionTlang == lang.code
                        SettingsRadioRow(
                            label = lang.name,
                            selected = selected,
                            onClick = { onSelectCaption(baseIdx, lang.code) },
                        )
                    }
                }

                "audio" -> {
                    Text(
                        text = "Audio track",
                        color = colors.textPrimary,
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                    )
                    audioTracks.forEachIndexed { idx, track ->
                        SettingsRadioRow(
                            label = track.label,
                            selected = idx == state.selectedAudioTrackIndex,
                            onClick = { onSelectAudioTrack(idx) },
                        )
                    }
                }

                "sleep" -> {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Filled.Bedtime,
                            contentDescription = null,
                            tint = colors.textPrimary,
                            modifier = Modifier.size(20.dp),
                        )
                        Text(
                            text = "Sleep timer",
                            color = colors.textPrimary,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.Bold,
                        )
                    }
                    SettingsRadioRow(
                        label = "Off",
                        selected = !state.sleepTimerEndOfVideo && state.sleepTimerRemainingMs == null,
                        onClick = onCancelSleepTimer,
                    )
                    listOf(10, 15, 20, 30, 45, 60).forEach { mins ->
                        SettingsRadioRow(
                            label = "$mins minutes",
                            selected = false,
                            onClick = { onSetSleepMinutes(mins) },
                        )
                    }
                    SettingsRadioRow(
                        label = "End of video",
                        selected = state.sleepTimerEndOfVideo,
                        onClick = onSetSleepEndOfVideo,
                    )
                    SettingsRadioRow(
                        label = "Custom...",
                        selected = false,
                        onClick = { showCustomSleepDialog = true },
                    )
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

    if (showCustomSleepDialog) {
        AlertDialog(
            onDismissRequest = { showCustomSleepDialog = false },
            containerColor = colors.surfaceElevated,
            title = { Text("Custom sleep timer", color = colors.textPrimary) },
            text = {
                OutlinedTextField(
                    value = customSleepMinutesText,
                    onValueChange = { raw -> customSleepMinutesText = raw.filter { it.isDigit() }.take(3) },
                    label = { Text("Minutes (1-600)") },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val mins = customSleepMinutesText.toIntOrNull()
                        if (mins != null && mins > 0) {
                            showCustomSleepDialog = false
                            onSetSleepMinutes(mins)
                        }
                    },
                ) { Text("Set timer") }
            },
            dismissButton = {
                TextButton(onClick = { showCustomSleepDialog = false }) { Text("Cancel") }
            },
        )
    }
}

@Composable
private fun SettingsRadioRow(label: String, selected: Boolean, onClick: () -> Unit) {
    val colors = YtTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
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
            text = label,
            color = colors.textPrimary,
            fontSize = 15.sp,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
        )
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
    hasTranscript: Boolean,
    onShowTranscript: () -> Unit,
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
            if (hasTranscript) {
                Spacer(modifier = Modifier.height(18.dp))
                HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
                Spacer(modifier = Modifier.height(14.dp))
                Text(
                    text = "Transcript",
                    color = colors.textPrimary,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Bold,
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = "Follow along using the transcript.",
                    color = colors.textSecondary,
                    fontSize = 13.sp,
                )
                Spacer(modifier = Modifier.height(10.dp))
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(18.dp))
                        .background(colors.surfaceVariant)
                        .clickable(onClick = onShowTranscript)
                        .padding(horizontal = 16.dp, vertical = 9.dp),
                ) {
                    Text(
                        text = "Show transcript",
                        color = colors.textPrimary,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }
        }
    }
}

@kotlin.OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ChaptersBottomSheet(
    chapters: List<AndroidChapter>,
    currentPositionMs: Long,
    onSeekToMs: (Long) -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = YtTheme.colors
    val currentSecs = currentPositionMs / 1000.0
    val activeIdx = chapters.indexOfLast { it.startSecs <= currentSecs }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = colors.surfaceElevated,
        shape = RoundedCornerShape(topStart = 16.dp, topEnd = 16.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .height(440.dp),
        ) {
            Text(
                text = "Chapters",
                color = colors.textPrimary,
                fontSize = 18.sp,
                fontWeight = FontWeight.Bold,
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
            )
            HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
            LazyColumn(modifier = Modifier.fillMaxSize()) {
                itemsIndexed(chapters, key = { idx, ch -> "ch_${idx}_${ch.startSecs}" }) { idx, ch ->
                    val isActive = idx == activeIdx
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(if (isActive) colors.surfaceVariant else Color.Transparent)
                            .clickable { onSeekToMs((ch.startSecs * 1000.0).toLong()) }
                            .padding(horizontal = 16.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(6.dp))
                                .background(if (isActive) Color(0xFF3EA6FF) else colors.surfaceVariant)
                                .padding(horizontal = 8.dp, vertical = 4.dp),
                        ) {
                            Text(
                                text = formatMillis((ch.startSecs * 1000.0).toLong()),
                                color = if (isActive) Color.Black else Color(0xFF3EA6FF),
                                fontSize = 12.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                        Spacer(modifier = Modifier.width(12.dp))
                        Text(
                            text = ch.title,
                            color = colors.textPrimary,
                            fontSize = 14.sp,
                            fontWeight = if (isActive) FontWeight.Bold else FontWeight.Normal,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            }
        }
    }
}

@kotlin.OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TranscriptBottomSheet(
    title: String,
    state: PlayerUiState,
    onRetry: () -> Unit,
    onSeekToMs: (Long) -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = YtTheme.colors
    val context = LocalContext.current
    var query by remember { mutableStateOf("") }
    val listState = rememberLazyListState()
    val currentSecs = state.positionMs / 1000.0
    val filtered = remember(state.transcriptCues, query) {
        if (query.isBlank()) {
            state.transcriptCues
        } else {
            val q = query.trim()
            state.transcriptCues.filter { it.text.contains(q, ignoreCase = true) }
        }
    }
    val activeIdx = remember(filtered, currentSecs) {
        filtered.indexOfLast { it.startSecs <= currentSecs }
    }

    LaunchedEffect(activeIdx, query) {
        if (query.isBlank() && activeIdx > 2) {
            listState.animateScrollToItem((activeIdx - 2).coerceAtLeast(0))
        }
    }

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
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = "Transcript",
                    color = colors.textPrimary,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                )
                if (state.transcriptCues.isNotEmpty()) {
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        val fullTxt = remember(state.transcriptCues) {
                            state.transcriptCues.joinToString("\n") { cue ->
                                "[${formatMillis((cue.startSecs * 1000.0).toLong())}] ${cue.text}"
                            }
                        }
                        IconButton(onClick = {
                            val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                            cm.setPrimaryClip(ClipData.newPlainText("Transcript", fullTxt))
                            Toast.makeText(context, "Transcript copied", Toast.LENGTH_SHORT).show()
                        }) {
                            Icon(
                                imageVector = Icons.Filled.ContentCopy,
                                contentDescription = "Copy transcript",
                                tint = colors.textPrimary,
                            )
                        }
                        IconButton(onClick = {
                            val sendIntent = Intent(Intent.ACTION_SEND).apply {
                                type = "text/plain"
                                putExtra(Intent.EXTRA_SUBJECT, "$title - Transcript")
                                putExtra(Intent.EXTRA_TEXT, fullTxt)
                            }
                            context.startActivity(Intent.createChooser(sendIntent, "Share transcript"))
                        }) {
                            Icon(
                                imageVector = Icons.Filled.Share,
                                contentDescription = "Share transcript",
                                tint = colors.textPrimary,
                            )
                        }
                    }
                }
            }

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 4.dp)
                    .clip(RoundedCornerShape(18.dp))
                    .background(colors.surfaceVariant)
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(
                    imageVector = Icons.Filled.Search,
                    contentDescription = null,
                    tint = colors.textSecondary,
                    modifier = Modifier.size(18.dp),
                )
                Spacer(modifier = Modifier.width(8.dp))
                Box(modifier = Modifier.weight(1f)) {
                    if (query.isEmpty()) {
                        Text("Search transcript", color = colors.textSecondary, fontSize = 13.sp)
                    }
                    BasicTextField(
                        value = query,
                        onValueChange = { query = it },
                        singleLine = true,
                        textStyle = TextStyle(color = colors.textPrimary, fontSize = 13.sp),
                        cursorBrush = SolidColor(colors.textPrimary),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }

            HorizontalDivider(thickness = 0.5.dp, color = colors.divider, modifier = Modifier.padding(top = 6.dp))

            when {
                state.isLoadingTranscript -> {
                    Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        CircularProgressIndicator(color = colors.textPrimary)
                    }
                }
                state.transcriptError != null -> {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(24.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center,
                    ) {
                        Text(state.transcriptError, color = colors.textSecondary, fontSize = 13.sp)
                        Spacer(modifier = Modifier.height(10.dp))
                        TextButton(onClick = onRetry) { Text("Retry") }
                    }
                }
                filtered.isEmpty() -> {
                    Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Text("No transcript cues found", color = colors.textSecondary, fontSize = 13.sp)
                    }
                }
                else -> {
                    LazyColumn(
                        state = listState,
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(vertical = 8.dp),
                    ) {
                        itemsIndexed(filtered, key = { idx, cue -> "tr_${idx}_${cue.startSecs}" }) { idx, cue ->
                            val isActive = idx == activeIdx
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .background(if (isActive) colors.surfaceVariant else Color.Transparent)
                                    .clickable { onSeekToMs((cue.startSecs * 1000.0).toLong()) }
                                    .padding(horizontal = 16.dp, vertical = 10.dp),
                                verticalAlignment = Alignment.Top,
                            ) {
                                Text(
                                    text = formatMillis((cue.startSecs * 1000.0).toLong()),
                                    color = if (isActive) Color(0xFF3EA6FF) else Color(0xFF3EA6FF).copy(alpha = 0.85f),
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    modifier = Modifier.width(54.dp),
                                )
                                Text(
                                    text = cue.text,
                                    color = colors.textPrimary,
                                    fontSize = 14.sp,
                                    fontWeight = if (isActive) FontWeight.SemiBold else FontWeight.Normal,
                                    lineHeight = 19.sp,
                                    modifier = Modifier.weight(1f),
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
    durationSecs: Double,
    heatmap: List<AndroidHeatmapPoint>,
    chapters: List<AndroidChapter>,
    onScrubStart: (Float) -> Unit,
    onScrubMove: (Float) -> Unit,
    onScrubEnd: () -> Unit,
    onTapSeek: (Float) -> Unit,
    modifier: Modifier = Modifier,
) {
    val hasHeatmap = heatmap.isNotEmpty() && durationSecs > 0.0
    Box(
        modifier = modifier
            .height(if (hasHeatmap) 34.dp else 22.dp)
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
                .height(if (hasHeatmap) 28.dp else 16.dp),
        ) {
            val trackHeight = (if (isDragging) 4.dp else 2.5.dp).toPx()
            val dotRadius = (if (isDragging) 7.5.dp else 5.5.dp).toPx()
            val trackY = size.height - dotRadius - trackHeight / 2f
            val corner = CornerRadius(trackHeight / 2f, trackHeight / 2f)

            // Most Replayed heatmap curve sitting directly above the seekbar track
            if (hasHeatmap) {
                val maxCurveH = (trackY - 2.dp.toPx()).coerceAtLeast(6.dp.toPx())
                val path = Path()
                path.moveTo(0f, trackY)
                heatmap.forEach { pt ->
                    val midFrac = (((pt.startSecs + pt.endSecs) * 0.5) / durationSecs).toFloat().coerceIn(0f, 1f)
                    val x = midFrac * size.width
                    val y = trackY - (pt.intensity.toFloat().coerceIn(0f, 1f) * maxCurveH)
                    path.lineTo(x, y)
                }
                path.lineTo(size.width, trackY)
                path.close()
                drawPath(
                    path = path,
                    color = Color.White.copy(alpha = if (isDragging) 0.45f else 0.24f),
                )
            }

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

            // Chapter boundary gap ticks across track
            if (chapters.size > 1 && durationSecs > 0.0) {
                val gapW = 2.dp.toPx()
                chapters.drop(1).forEach { ch ->
                    val frac = (ch.startSecs / durationSecs).toFloat().coerceIn(0f, 1f)
                    val cx = frac * size.width
                    drawRect(
                        color = Color(0xCC0F0F0F),
                        topLeft = Offset((cx - gapW * 0.5f).coerceIn(0f, size.width - gapW), trackY - 0.5f),
                        size = Size(gapW, trackHeight + 1f),
                    )
                }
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
