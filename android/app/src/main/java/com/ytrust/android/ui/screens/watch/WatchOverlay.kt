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
import androidx.activity.compose.BackHandler
import androidx.annotation.OptIn
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.gestures.verticalDrag
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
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
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Chat
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.automirrored.filled.VolumeUp
import androidx.compose.material.icons.automirrored.outlined.PlaylistAdd
import androidx.compose.material.icons.automirrored.outlined.PlaylistPlay
import androidx.compose.material.icons.filled.AutoAwesome
import androidx.compose.material.icons.filled.Bedtime
import androidx.compose.material.icons.filled.BrightnessHigh
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.ClosedCaption
import androidx.compose.material.icons.filled.ClosedCaptionOff
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.ContentCut
import androidx.compose.material.icons.filled.DeleteOutline
import androidx.compose.material.icons.filled.DragHandle
import androidx.compose.material.icons.filled.FastForward
import androidx.compose.material.icons.filled.FastRewind
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.Fullscreen
import androidx.compose.material.icons.filled.FullscreenExit
import androidx.compose.material.icons.filled.Headphones
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material.icons.filled.NotificationsActive
import androidx.compose.material.icons.filled.NotificationsNone
import androidx.compose.material.icons.filled.NotificationsOff
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PictureInPictureAlt
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.PushPin
import androidx.compose.material.icons.filled.Refresh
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
import androidx.compose.material3.Checkbox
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
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.movableContentOf
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import kotlin.math.roundToInt
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.zIndex
import androidx.media3.common.util.UnstableApi
import androidx.media3.ui.AspectRatioFrameLayout
import androidx.media3.ui.PlayerView
import coil3.compose.AsyncImage
import com.ytrust.android.player.PlayerUiState
import com.ytrust.android.player.YtPlayerController
import com.ytrust.android.ui.components.ChannelAvatar
import com.ytrust.android.ui.components.CommentRichText
import com.ytrust.android.ui.components.FullBleedVideoCard
import com.ytrust.android.ui.components.SimpleChip
import com.ytrust.android.ui.components.YouTubeFilterChipRow
import com.ytrust.android.ui.theme.YtTheme
import kotlinx.coroutines.Job
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import uniffi.yt_core_ffi.AndroidAiCutPreset
import uniffi.yt_core_ffi.AndroidChapter
import com.ytrust.android.data.nestedTarget
import uniffi.yt_core_ffi.AndroidCommentItem
import uniffi.yt_core_ffi.AndroidCutSegment
import uniffi.yt_core_ffi.AndroidHeatmapPoint
import uniffi.yt_core_ffi.AndroidLiveChatEmote
import uniffi.yt_core_ffi.AndroidNotificationLevel
import uniffi.yt_core_ffi.AndroidSponsorCategory
import uniffi.yt_core_ffi.AndroidSponsorSegment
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
            if (controller.hasNextInQueueOrRelated()) {
                IconButton(onClick = { controller.playNextInQueue() }) {
                    Icon(
                        imageVector = Icons.Filled.SkipNext,
                        contentDescription = "Next video",
                        tint = colors.textPrimary,
                        modifier = Modifier.size(24.dp),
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
        val progressState by controller.progressState.collectAsState()
        val progress = if (progressState.durationMs > 0L) {
            (progressState.positionMs.toFloat() / progressState.durationMs.toFloat()).coerceIn(0f, 1f)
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
 * Compact floating video mini player shown above bottom navigation and keyboard.
 * Reuses the hoisted PlayerView via [videoView] so minimizing, restoring, and handing
 * off to system PiP never reload the stream or duplicate audio.
 */
@Composable
fun FloatingVideoMiniPlayer(
    state: PlayerUiState,
    controller: YtPlayerController,
    videoView: @Composable (Modifier) -> Unit,
    modifier: Modifier = Modifier,
) {
    val video = state.activeVideo ?: return
    val colors = YtTheme.colors
    val density = LocalDensity.current
    val progressState by controller.progressState.collectAsState()
    val progress = if (progressState.durationMs > 0L) {
        (progressState.positionMs.toFloat() / progressState.durationMs.toFloat()).coerceIn(0f, 1f)
    } else {
        0f
    }
    val isLive = state.watchData?.isLive == true || video.isLive
    val cardWidth = 212.dp
    val cardHeight = 119.dp
    val margin = 12.dp

    BoxWithConstraints(
        modifier = modifier.fillMaxSize(),
    ) {
        val marginPx = with(density) { margin.toPx() }
        val availW = constraints.maxWidth.toFloat().coerceAtLeast(0f)
        val availH = constraints.maxHeight.toFloat().coerceAtLeast(0f)
        val marginXPx = marginPx.coerceAtMost(availW * 0.5f)
        val marginYPx = marginPx.coerceAtMost(availH * 0.5f)
        val safeW = (availW - marginXPx * 2f).coerceAtLeast(0f)
        val safeH = (availH - marginYPx * 2f).coerceAtLeast(0f)
        val baseCardWPx = with(density) { cardWidth.toPx() }
        val baseCardHPx = with(density) { cardHeight.toPx() }
        val scale = minOf(
            1f,
            if (baseCardWPx > 0f) safeW / baseCardWPx else 1f,
            if (baseCardHPx > 0f) safeH / baseCardHPx else 1f,
        ).coerceAtLeast(0f)
        val actualCardWPx = baseCardWPx * scale
        val actualCardHPx = baseCardHPx * scale
        val actualCardW = with(density) { actualCardWPx.toDp() }
        val actualCardH = with(density) { actualCardHPx.toDp() }
        val maxX = (safeW - actualCardWPx).coerceAtLeast(0f)
        val maxY = (safeH - actualCardHPx).coerceAtLeast(0f)

        // Anchor to bottom-right initially; persist snapped edge and vertical fraction across bounds changes.
        var snappedRight by remember { mutableStateOf(true) }
        var verticalFraction by remember { mutableStateOf(1f) }
        var dragX by remember { mutableStateOf<Float?>(null) }
        var dragY by remember { mutableStateOf<Float?>(null) }
        val curX = (dragX ?: if (snappedRight) maxX else 0f).coerceIn(0f, maxX)
        val curY = (dragY ?: (verticalFraction * maxY)).coerceIn(0f, maxY)

        val shape = RoundedCornerShape(12.dp)
        Box(
            modifier = Modifier
                .absoluteOffset {
                    IntOffset(
                        x = (marginXPx + curX).roundToInt(),
                        y = (marginYPx + curY).roundToInt(),
                    )
                }
                .size(width = actualCardW, height = actualCardH)
                .shadow(elevation = 10.dp, shape = shape, clip = false)
                .clip(shape)
                .background(Color.Black)
                .border(0.75.dp, Color.White.copy(alpha = 0.16f), shape)
                .pointerInput(maxX, maxY) {
                    detectDragGestures(
                        onDragStart = {
                            dragX = if (snappedRight) maxX else 0f
                            dragY = (verticalFraction * maxY).coerceIn(0f, maxY)
                        },
                        onDragEnd = {
                            val finalX = (dragX ?: if (snappedRight) maxX else 0f).coerceIn(0f, maxX)
                            val finalY = (dragY ?: (verticalFraction * maxY)).coerceIn(0f, maxY)
                            if (maxX > 0f) {
                                snappedRight = finalX >= maxX * 0.5f
                            }
                            if (maxY > 0f) {
                                verticalFraction = (finalY / maxY).coerceIn(0f, 1f)
                            }
                            dragX = null
                            dragY = null
                        },
                        onDragCancel = {
                            dragX = null
                            dragY = null
                        },
                        onDrag = { change, dragAmount ->
                            change.consume()
                            val baseX = dragX ?: if (snappedRight) maxX else 0f
                            val baseY = dragY ?: (verticalFraction * maxY)
                            dragX = (baseX + dragAmount.x).coerceIn(0f, maxX)
                            dragY = (baseY + dragAmount.y).coerceIn(0f, maxY)
                        },
                    )
                }
                .clickable { controller.expand() },
        ) {
            videoView(Modifier.fillMaxSize())

            if (state.audioOnlyMode) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(Color.Black),
                    contentAlignment = Alignment.Center,
                ) {
                    AsyncImage(
                        model = video.thumbnailUrl,
                        contentDescription = video.title,
                        contentScale = ContentScale.Crop,
                        alpha = 0.45f,
                        modifier = Modifier.fillMaxSize(),
                    )
                    Icon(
                        imageVector = Icons.Filled.Headphones,
                        contentDescription = "Audio only",
                        tint = Color.White,
                        modifier = Modifier.size(28.dp),
                    )
                }
            }

            // Top row: audio-only toggle + close
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .align(Alignment.TopCenter)
                    .padding(horizontal = 4.dp, vertical = 4.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(28.dp)
                        .clip(CircleShape)
                        .background(
                            if (state.audioOnlyMode) {
                                colors.ytRed.copy(alpha = 0.9f)
                            } else {
                                Color.Black.copy(alpha = 0.5f)
                            },
                        )
                        .clickable { controller.toggleAudioOnlyMode() },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Filled.Headphones,
                        contentDescription = "Audio only",
                        tint = Color.White,
                        modifier = Modifier.size(16.dp),
                    )
                }
                Box(
                    modifier = Modifier
                        .size(28.dp)
                        .clip(CircleShape)
                        .background(Color.Black.copy(alpha = 0.5f))
                        .clickable { controller.closePlayer() },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Filled.Close,
                        contentDescription = "Close mini-player",
                        tint = Color.White,
                        modifier = Modifier.size(16.dp),
                    )
                }
            }

            // Center-bottom controls: LIVE pill + Play/Pause + Next
            Row(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .fillMaxWidth()
                    .padding(start = 6.dp, end = 6.dp, bottom = 7.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (isLive) {
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(4.dp))
                            .background(colors.ytRed)
                            .padding(horizontal = 5.dp, vertical = 1.dp),
                    ) {
                        Text(
                            text = "LIVE",
                            color = Color.White,
                            fontSize = 9.sp,
                            fontWeight = FontWeight.Bold,
                        )
                    }
                } else {
                    Spacer(modifier = Modifier.width(4.dp))
                }
                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        modifier = Modifier
                            .size(30.dp)
                            .clip(CircleShape)
                            .background(Color.Black.copy(alpha = 0.55f))
                            .clickable { controller.togglePlayPause() },
                        contentAlignment = Alignment.Center,
                    ) {
                        if (state.isBuffering && !state.isPlaying) {
                            CircularProgressIndicator(
                                color = Color.White,
                                strokeWidth = 2.dp,
                                modifier = Modifier.size(16.dp),
                            )
                        } else {
                            Icon(
                                imageVector = if (state.isPlaying) Icons.Filled.Pause else Icons.Filled.PlayArrow,
                                contentDescription = if (state.isPlaying) "Pause" else "Play",
                                tint = Color.White,
                                modifier = Modifier.size(20.dp),
                            )
                        }
                    }
                    if (controller.hasNextInQueueOrRelated()) {
                        Box(
                            modifier = Modifier
                                .size(30.dp)
                                .clip(CircleShape)
                                .background(Color.Black.copy(alpha = 0.55f))
                                .clickable { controller.playNextInQueue() },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = Icons.Filled.SkipNext,
                                contentDescription = "Next video",
                                tint = Color.White,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }
                }
            }

            // Thin progress bar along bottom edge
            Box(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .fillMaxWidth()
                    .height(2.5.dp)
                    .background(Color.White.copy(alpha = 0.25f)),
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth(if (isLive) 1f else progress)
                        .fillMaxHeight()
                        .background(colors.ytRed),
                )
            }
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
    onVideoBoundsChanged: (android.graphics.Rect?) -> Unit = {},
    externalVideoView: (@Composable (Modifier) -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val activeVideo = state.activeVideo ?: return
    val colors = YtTheme.colors
    val context = LocalContext.current
    val activity = context as? Activity
    val audioManager = remember(context) {
        context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    }

    val currentController by rememberUpdatedState(controller)
    val currentZoomFill by rememberUpdatedState(state.isZoomFill)
    val currentKeepScreenOn by rememberUpdatedState((state.isPlaying || state.isBuffering) && !state.audioOnlyMode)
    val fallbackVideoView = remember {
        movableContentOf { viewMod: Modifier ->
            AndroidView(
                factory = { ctx ->
                    PlayerView(ctx).apply {
                        useController = false
                        resizeMode = if (currentZoomFill) {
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
                    val targetResize = if (currentZoomFill) {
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
    val sharedVideoView = externalVideoView ?: fallbackVideoView

    DisposableEffect(Unit) {
        onDispose { onVideoBoundsChanged(null) }
    }

    if (isInPipMode) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.Black),
        ) {
            sharedVideoView(Modifier.fillMaxSize())
        }
        return
    }

    var dragOffsetY by remember { mutableFloatStateOf(0f) }
    var showControls by remember { mutableStateOf(true) }
    var isScrubbing by remember { mutableStateOf(false) }
    var seekRippleSide by remember { mutableStateOf<Int?>(null) }
    var seekAccumSecs by remember { mutableIntStateOf(0) }
    var seekSessionVersion by remember { mutableIntStateOf(0) }
    var zoomHudLabel by remember { mutableStateOf<String?>(null) }
    var fsAdjustHud by remember { mutableStateOf<Pair<Boolean, Int>?>(null) } // isBrightness to percent
    var showSettingsSheet by remember { mutableStateOf(false) }
    var showDescriptionSheet by remember { mutableStateOf(false) }
    var showCommentsSheet by remember { mutableStateOf(false) }
    var showChaptersSheet by remember { mutableStateOf(false) }
    var showTranscriptSheet by remember { mutableStateOf(false) }
    var showAiCutSheet by remember { mutableStateOf(false) }
    var showQueueSheet by remember { mutableStateOf(false) }
    var showBellMenu by remember { mutableStateOf(false) }

    LaunchedEffect(showControls, state.isPlaying, isScrubbing) {
        if (showControls && state.isPlaying && !isScrubbing) {
            delay(3500)
            showControls = false
        }
    }

    LaunchedEffect(seekSessionVersion) {
        if (seekRippleSide != null) {
            delay(800)
            seekRippleSide = null
            seekAccumSecs = 0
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
                .zIndex(1f)
                .clipToBounds()
                .background(Color.Black)
                .onGloballyPositioned { coords ->
                    val b = coords.boundsInWindow()
                    if (b.width > 0f && b.height > 0f) {
                        onVideoBoundsChanged(
                            android.graphics.Rect(
                                b.left.roundToInt(),
                                b.top.roundToInt(),
                                b.right.roundToInt(),
                                b.bottom.roundToInt(),
                            ),
                        )
                    }
                }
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
                // Tap, Double-Tap / Multi-Tap Seek (without showing playback controls), and Hold-to-2x Speed
                .pointerInput(state.seekStepSecs) {
                    coroutineScope {
                        var pendingSingleTapJob: Job? = null
                        var lastTapSide: Int? = null
                        awaitEachGesture {
                            val down = awaitFirstDown(requireUnconsumed = false)
                            val touchSlop = viewConfiguration.touchSlop
                            var moved = false
                            var isMultiTouch = false
                            var didHold2x = false
                            var releasedPos = down.position
                            val holdJob = launch {
                                delay(420L)
                                if (!moved && !isMultiTouch) {
                                    didHold2x = true
                                    pendingSingleTapJob?.cancel()
                                    pendingSingleTapJob = null
                                    controller.setHold2x(true)
                                }
                            }
                            try {
                                while (true) {
                                    val event = awaitPointerEvent()
                                    if (event.changes.size > 1) {
                                        isMultiTouch = true
                                        holdJob.cancel()
                                        break
                                    }
                                    val change = event.changes.firstOrNull { it.id == down.id } ?: break
                                    if (change.isConsumed) {
                                        moved = true
                                        holdJob.cancel()
                                        break
                                    }
                                    if ((change.position - down.position).getDistance() > touchSlop) {
                                        moved = true
                                        holdJob.cancel()
                                        break
                                    }
                                    if (!change.pressed) {
                                        releasedPos = change.position
                                        change.consume()
                                        break
                                    }
                                }
                            } finally {
                                holdJob.cancel()
                                if (didHold2x) {
                                    controller.setHold2x(false)
                                }
                            }

                            if (didHold2x || moved || isMultiTouch) {
                                return@awaitEachGesture
                            }

                            val tapSide = if (releasedPos.x < size.width / 2f) -1 else 1
                            val stepSecs = state.seekStepSecs
                            if (seekRippleSide != null) {
                                pendingSingleTapJob?.cancel()
                                pendingSingleTapJob = null
                                showControls = false
                                if (seekRippleSide == tapSide) {
                                    seekAccumSecs += stepSecs
                                } else {
                                    seekRippleSide = tapSide
                                    seekAccumSecs = stepSecs
                                }
                                seekSessionVersion++
                                controller.seekBy(tapSide * stepSecs * 1000L)
                            } else if (pendingSingleTapJob?.isActive == true && lastTapSide == tapSide) {
                                pendingSingleTapJob?.cancel()
                                pendingSingleTapJob = null
                                lastTapSide = null
                                showControls = false
                                seekRippleSide = tapSide
                                seekAccumSecs = stepSecs
                                seekSessionVersion++
                                controller.seekBy(tapSide * stepSecs * 1000L)
                            } else {
                                pendingSingleTapJob?.cancel()
                                lastTapSide = tapSide
                                val doubleTapWindowMs = viewConfiguration.doubleTapTimeoutMillis.coerceIn(200L, 280L)
                                pendingSingleTapJob = launch {
                                    delay(doubleTapWindowMs)
                                    pendingSingleTapJob = null
                                    lastTapSide = null
                                    showControls = !showControls
                                }
                            }
                        }
                    }
                },
        ) {
            sharedVideoView(Modifier.fillMaxSize())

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

            seekRippleSide?.let { side ->
                val align = if (side == -1) Alignment.CenterStart else Alignment.CenterEnd
                BoxlessSeekOverlay(
                    isForward = side == 1,
                    seconds = seekAccumSecs,
                    modifier = Modifier
                        .align(align)
                        .fillMaxWidth(0.42f),
                )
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
                        onClick = { controller.retryWatch(preservePosition = state.watchData?.isLive == false) },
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
                            if (state.watchData?.isLive != true) {
                                PlayerAutoplayPillSwitch(
                                    checked = state.autoplayEnabled,
                                    onDarkSurface = true,
                                    onToggle = {
                                        val next = !state.autoplayEnabled
                                        controller.setAutoplayEnabled(next)
                                        Toast.makeText(
                                            context,
                                            if (next) "Autoplay is on" else "Autoplay is off",
                                            Toast.LENGTH_SHORT,
                                        ).show()
                                    },
                                )
                            }
                            if (!state.isFullscreen && !state.audioOnlyMode) {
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
                                tint = if (state.hasPreviousVideo || controller.hasPreviousInQueue()) Color.White else Color.White.copy(alpha = 0.45f),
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

                    WatchPlayerBottomControls(
                        state = state,
                        controller = controller,
                        isScrubbing = isScrubbing,
                        onScrubbingChange = { isScrubbing = it },
                        onOpenChapters = { showChaptersSheet = true },
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .fillMaxWidth()
                            .padding(
                                bottom = if (state.isFullscreen) 14.dp else 0.dp,
                            ),
                    )
                }
            }

            val cutBadge = state.cutStatusBadge
            if (cutBadge != null) {
                Box(
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .padding(top = 12.dp)
                        .clip(CircleShape)
                        .background(Color(0xD9000000))
                        .padding(horizontal = 12.dp, vertical = 5.dp),
                ) {
                    Text(
                        text = cutBadge,
                        color = if (cutBadge.startsWith("AI Cut")) Color(0xFFE1BEE7) else Color(0xFF80CBC4),
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }

            val activeSkip = state.activeSkipSegment
            val lastSkip = state.lastSponsorSkip
            val skipPillBottomPad = if (showControls) (if (state.isFullscreen) 56.dp else 44.dp) else 10.dp
            if (activeSkip != null) {
                val catColor = sponsorCategoryColor(activeSkip.category)
                val catName = sponsorCategoryLabel(activeSkip.category)
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(end = 10.dp, bottom = skipPillBottomPad)
                        .clip(CircleShape)
                        .background(Color(0xDD141418))
                        .clickable { controller.skipCurrentSponsorSegment() }
                        .padding(horizontal = 10.dp, vertical = 5.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(6.dp)
                                .clip(CircleShape)
                                .background(catColor),
                        )
                        Text(
                            text = "Skip $catName",
                            color = Color.White,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Icon(
                            imageVector = Icons.Filled.SkipNext,
                            contentDescription = null,
                            tint = Color.White,
                            modifier = Modifier.size(15.dp),
                        )
                    }
                }
            } else if (lastSkip != null) {
                val catColor = sponsorCategoryColor(lastSkip.category)
                val catName = sponsorCategoryLabel(lastSkip.category)
                Row(
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(end = 10.dp, bottom = skipPillBottomPad)
                        .clip(CircleShape)
                        .background(Color(0xDD141418))
                        .padding(start = 10.dp, end = 4.dp, top = 2.dp, bottom = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(6.dp)
                            .clip(CircleShape)
                            .background(catColor),
                    )
                    Text(
                        text = "Skipped $catName",
                        color = Color.White,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Medium,
                    )
                    Box(
                        modifier = Modifier
                            .width(1.dp)
                            .height(12.dp)
                            .background(Color.White.copy(alpha = 0.25f)),
                    )
                    Text(
                        text = "Undo",
                        color = colors.linkBlue,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier
                            .clip(CircleShape)
                            .clickable { controller.undoLastSponsorSkip() }
                            .padding(horizontal = 7.dp, vertical = 3.dp),
                    )
                }
            }
        }
    }

    val watch = state.watchData
    val related = state.relatedItems

    LaunchedEffect(activeVideo.id) {
        showCommentsSheet = false
    }

    BackHandler(enabled = !state.isFullscreen && (showCommentsSheet || state.liveChatOpen)) {
        if (showCommentsSheet) {
            showCommentsSheet = false
        } else if (state.liveChatOpen) {
            controller.closeLiveChat()
        }
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .blockUnderlyingTouches()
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
                                onShowComments = {
                                    if (state.liveChatOpen) controller.closeLiveChat()
                                    showCommentsSheet = true
                                },
                                onShowSettings = { showSettingsSheet = true },
                                onShowAiCut = { showAiCutSheet = true },
                                onShowQueue = { showQueueSheet = true },
                                onChannelClick = onChannelClick,
                                onSaveToPlaylistClick = onSaveToPlaylistClick,
                                onShareVideo = onShareVideo,
                            )
                        }
                    }
                    VerticalDivider(thickness = 0.5.dp, color = colors.divider)
                    if (showCommentsSheet) {
                        CommentsPanel(
                            state = state,
                            onSelectSort = { controller.selectCommentSort(it) },
                            onLikeComment = { controller.toggleCommentLike(it) },
                            onLoadReplies = { controller.loadReplies(it) },
                            onPostComment = { text, target -> controller.postComment(text, target) },
                            onLoadMore = { controller.loadMoreComments() },
                            onClose = { showCommentsSheet = false },
                            modifier = Modifier
                                .weight(0.40f)
                                .fillMaxHeight(),
                        )
                    } else if (state.liveChatOpen) {
                        LiveChatPanel(
                            state = state,
                            onSelectViewOption = { controller.selectLiveChatViewOption(it) },
                            onVotePoll = { ep, payload -> controller.voteLiveChatPoll(ep, payload) },
                            onSendMessage = { controller.sendLiveChatMessage(it) },
                            onClose = { controller.closeLiveChat() },
                            modifier = Modifier
                                .weight(0.40f)
                                .fillMaxHeight(),
                        )
                    } else {
                        LazyColumn(
                            modifier = Modifier
                                .weight(0.40f)
                                .fillMaxHeight()
                                .background(colors.background)
                                .navigationBarsPadding(),
                            contentPadding = PaddingValues(bottom = 24.dp),
                        ) {
                            upNextRelatedSection(
                                state = state,
                                related = related,
                                onSelectChip = { controller.selectUpNextChip(it) },
                                onToggleAutoplay = { controller.toggleAutoplay() },
                                onShowQueue = { showQueueSheet = true },
                                onLoadMore = { controller.loadMoreRelated() },
                                onVideoClick = onVideoClick,
                                onChannelClick = { cid ->
                                    controller.minimize()
                                    onChannelClick(cid)
                                },
                                onMoreClick = onMoreClick,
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
                if (showCommentsSheet) {
                    CommentsPanel(
                        state = state,
                        onSelectSort = { controller.selectCommentSort(it) },
                        onLikeComment = { controller.toggleCommentLike(it) },
                        onLoadReplies = { controller.loadReplies(it) },
                        onPostComment = { text, target -> controller.postComment(text, target) },
                        onLoadMore = { controller.loadMoreComments() },
                        onClose = { showCommentsSheet = false },
                        modifier = Modifier
                            .fillMaxWidth()
                            .weight(1f),
                    )
                } else if (state.liveChatOpen) {
                    LiveChatPanel(
                        state = state,
                        onSelectViewOption = { controller.selectLiveChatViewOption(it) },
                        onVotePoll = { ep, payload -> controller.voteLiveChatPoll(ep, payload) },
                        onSendMessage = { controller.sendLiveChatMessage(it) },
                        onClose = { controller.closeLiveChat() },
                        modifier = Modifier
                            .fillMaxWidth()
                            .weight(1f),
                    )
                } else {
                    val feedListState = rememberLazyListState()
                    LazyColumn(
                        state = feedListState,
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
                            onShowComments = {
                                if (state.liveChatOpen) controller.closeLiveChat()
                                showCommentsSheet = true
                            },
                            onShowSettings = { showSettingsSheet = true },
                            onShowAiCut = { showAiCutSheet = true },
                            onShowQueue = { showQueueSheet = true },
                            onChannelClick = onChannelClick,
                            onSaveToPlaylistClick = onSaveToPlaylistClick,
                            onShareVideo = onShareVideo,
                        )
                        upNextRelatedSection(
                            state = state,
                            related = related,
                            onSelectChip = { controller.selectUpNextChip(it) },
                            onToggleAutoplay = { controller.toggleAutoplay() },
                            onShowQueue = { showQueueSheet = true },
                            onLoadMore = { controller.loadMoreRelated() },
                            onVideoClick = onVideoClick,
                            onChannelClick = { cid ->
                                controller.minimize()
                                onChannelClick(cid)
                            },
                            onMoreClick = onMoreClick,
                        )
                    }
                }
            }
        }
    }

    if (showAiCutSheet) {
        AiCutBottomSheet(
            state = state,
            defaultPreset = controller.getDefaultAiCutPreset(),
            onSetAutoRunMode = { controller.setAutoCutRunMode(it) },
            onToggleAutoRunAi = { controller.setAutoRunAiCutEnabled(it) },
            onToggleAutoCut = { controller.toggleAutoCut() },
            onToggleAiCut = { controller.setAiCutEnabled(it) },
            onAnalyzeAi = { preset, refresh -> controller.runAiCutAnalysis(preset, refresh) },
            onToggleSegment = { controller.toggleAiSegmentEnabled(it) },
            onSeekToMs = { controller.seekTo(it) },
            onDismiss = { showAiCutSheet = false },
        )
    }

    if (showQueueSheet) {
        QueueBottomSheet(
            state = state,
            hasAiConfigured = controller.hasAiCutConfigured(),
            onCycleAutoRunMode = {
                val next = when (state.autoCutRunMode) {
                    "off" -> "queue"
                    "queue" -> "all"
                    else -> "off"
                }
                controller.setAutoCutRunMode(next)
            },
            onToggleAutoRunAi = {
                if (controller.hasAiCutConfigured()) {
                    controller.setAutoRunAiCutEnabled(!state.autoRunAiCutEnabled)
                } else {
                    showQueueSheet = false
                    showAiCutSheet = true
                }
            },
            onOpenAiCut = {
                showQueueSheet = false
                showAiCutSheet = true
            },
            onPlayIndex = { idx -> controller.playQueueIndex(idx) },
            onMoveItem = { from, to -> controller.moveQueueItem(from, to) },
            onRemoveItem = { idx -> controller.removeFromQueue(idx) },
            onClearQueue = { controller.clearQueueKeepCurrent() },
            onDismiss = { showQueueSheet = false },
        )
    }

    if (showSettingsSheet) {
        PlayerSettingsBottomSheet(
            state = state,
            controller = controller,
            onOpenAiCut = {
                showSettingsSheet = false
                showAiCutSheet = true
            },
            onSelectQuality = {
                controller.selectQuality(it)
                showSettingsSheet = false
            },
            onSelectSpeed = {
                controller.setPlaybackSpeed(it)
                showSettingsSheet = false
            },
            onSelectSeekStep = { secs ->
                controller.setSeekStepSeconds(secs)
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
            onToggleAutoplay = {
                controller.toggleAutoplay()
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
            controller = controller,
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
            controller = controller,
            onRetry = { controller.loadTranscript() },
            onSeekToMs = { posMs -> controller.seekTo(posMs) },
            onDismiss = { showTranscriptSheet = false },
        )
    }
}

@Composable
private fun WatchPlayerBottomControls(
    state: PlayerUiState,
    controller: YtPlayerController,
    isScrubbing: Boolean,
    onScrubbingChange: (Boolean) -> Unit,
    onOpenChapters: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = YtTheme.colors
    val progressState by controller.progressState.collectAsState()
    var dragFraction by remember { mutableFloatStateOf(0f) }
    DisposableEffect(Unit) {
        onDispose {
            if (isScrubbing) onScrubbingChange(false)
        }
    }
    val displayPosMs = if (isScrubbing && progressState.durationMs > 0L) {
        (dragFraction * progressState.durationMs).toLong()
    } else {
        progressState.positionMs
    }

    Box(modifier = modifier) {
        Row(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .padding(
                    start = if (state.isFullscreen) 16.dp else 10.dp,
                    end = if (state.isFullscreen) 12.dp else 6.dp,
                    bottom = if (state.isFullscreen) 20.dp else 10.dp,
                ),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (state.watchData?.isLive == true) {
                val behindLiveMs = (progressState.durationMs - displayPosMs).coerceAtLeast(0L)
                val liveLabel = if (!progressState.isAtLiveEdge && progressState.durationMs > 0L && behindLiveMs >= 15_000L) {
                    "Live · -${formatMillis(behindLiveMs)}"
                } else {
                    "Live"
                }
                Row(
                    modifier = Modifier
                        .clip(RoundedCornerShape(12.dp))
                        .background(Color(0x66000000))
                        .clickable { controller.seekToLiveEdge() }
                        .padding(horizontal = 8.dp, vertical = 3.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(6.dp)
                            .clip(CircleShape)
                            .background(if (progressState.isAtLiveEdge) colors.ytRed else Color(0xFFAAAAAA)),
                    )
                    Text(
                        text = liveLabel,
                        color = Color.White,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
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
                            .clip(RoundedCornerShape(12.dp))
                            .background(Color(0x66000000))
                            .padding(horizontal = 8.dp, vertical = 3.dp),
                    ) {
                        Text(
                            text = "${formatMillis(displayPosMs)} / ${formatMillis(progressState.durationMs)}",
                            color = Color.White,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                    if (activeChapter != null) {
                        Text(
                            text = "· ${activeChapter.title} ›",
                            color = Color.White.copy(alpha = 0.9f),
                            fontSize = 12.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.clickable { onOpenChapters() },
                        )
                    }
                }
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

        val isLive = state.watchData?.isLive == true
        val canSeek = !isLive || (progressState.isLiveSeekable && progressState.durationMs > 15_000L)
        if (canSeek && progressState.durationMs > 0L) {
            val dur = progressState.durationMs.coerceAtLeast(1L).toFloat()
            val playedFrac = when {
                isScrubbing -> dragFraction
                isLive && progressState.isAtLiveEdge -> 1f
                else -> (progressState.positionMs.toFloat() / dur).coerceIn(0f, 1f)
            }
            val bufferedFrac = if (isLive && progressState.isAtLiveEdge) {
                1f
            } else {
                (progressState.bufferedPositionMs.toFloat() / dur).coerceIn(0f, 1f)
            }

            YouTubeSlimSeekbar(
                progress = playedFrac,
                buffered = bufferedFrac,
                durationSecs = dur / 1000.0,
                heatmap = if (state.watchData?.isLive == true) emptyList() else state.watchData?.heatmap.orEmpty(),
                chapters = state.watchData?.chapters.orEmpty(),
                sponsorSegments = state.sponsorSegments,
                isSponsorCategoryVisible = controller::isSponsorCategoryVisibleOnSeekbar,
                cutSegments = state.activeCutSegments,
                isDragging = isScrubbing,
                activeColor = colors.ytRed,
                onScrubStart = { frac ->
                    onScrubbingChange(true)
                    dragFraction = frac
                },
                onScrubMove = { frac ->
                    dragFraction = frac
                },
                onScrubEnd = {
                    val targetMs = (dragFraction * dur).toLong()
                    onScrubbingChange(false)
                    controller.seekTo(targetMs)
                },
                onTapSeek = { frac ->
                    controller.seekTo((frac * dur).toLong())
                },
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .fillMaxWidth()
                    .padding(horizontal = if (state.isFullscreen) 16.dp else 0.dp)
                    .offset(y = if (state.isFullscreen) 0.dp else if (isScrubbing) 7.5.dp else 5.5.dp),
            )
        } else if (state.watchData?.isLive == true) {
            Box(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .fillMaxWidth()
                    .padding(horizontal = if (state.isFullscreen) 16.dp else 0.dp)
                    .height(2.5.dp)
                    .background(colors.ytRed),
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
    onShowAiCut: () -> Unit,
    onShowQueue: () -> Unit,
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
                text = state.deArrowBranding?.title?.takeIf { it.isNotBlank() }
                    ?: watch?.title
                    ?: activeVideo.title,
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

            if (watch?.liveChatToken != null) {
                item(key = "live_chat") {
                    ActionPill(
                        icon = Icons.AutoMirrored.Filled.Chat,
                        label = "Live chat",
                        onClick = { controller.openLiveChat() },
                    )
                }
            }

            if (watch?.isLive != true) {
                item(key = "ai_cut") {
                    val aiLabel = when {
                        state.isAnalyzingAiCut -> "Analyzing..."
                        state.aiCutEnabled && state.aiCutSegments.isNotEmpty() ->
                            "AI Cut (${state.aiCutSegments.count { it.enabled }})"
                        else -> "AI Cut"
                    }
                    ActionPill(
                        icon = Icons.Filled.AutoAwesome,
                        label = aiLabel,
                        highlighted = state.aiCutEnabled || state.isAnalyzingAiCut,
                        onClick = onShowAiCut,
                    )
                }
                item(key = "auto_cut") {
                    val acLabel = if (state.autoCutEnabled) {
                        "Auto-Cut ON"
                    } else {
                        "Auto-Cut"
                    }
                    ActionPill(
                        icon = Icons.Filled.ContentCut,
                        label = acLabel,
                        highlighted = state.autoCutEnabled,
                        onClick = { controller.toggleAutoCut() },
                    )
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

            item(key = "queue_pill") {
                ActionPill(
                    icon = Icons.AutoMirrored.Outlined.PlaylistPlay,
                    label = "Queue (${state.queue.size})",
                    highlighted = state.queue.size > 1 || state.activeMixId != null || state.activePlaylistId != null,
                    onClick = onShowQueue,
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
    highlighted: Boolean = false,
    onClick: () -> Unit,
) {
    val colors = YtTheme.colors
    Row(
        modifier = Modifier
            .height(36.dp)
            .clip(CircleShape)
            .background(if (highlighted) colors.linkBlue.copy(alpha = 0.22f) else colors.surfaceVariant)
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = if (highlighted) colors.linkBlue else colors.textPrimary,
            modifier = Modifier.size(18.dp),
        )
        Text(
            text = label,
            color = if (highlighted) colors.linkBlue else colors.textPrimary,
            fontSize = 13.sp,
            fontWeight = FontWeight.Medium,
        )
    }
}

@Composable
private fun PlayerAutoplayPillSwitch(
    checked: Boolean,
    onDarkSurface: Boolean = false,
    onToggle: () -> Unit,
) {
    val colors = YtTheme.colors
    val trackColor = when {
        onDarkSurface -> Color.White.copy(alpha = if (checked) 0.50f else 0.28f)
        else -> if (checked) colors.textPrimary.copy(alpha = 0.35f) else colors.textSecondary.copy(alpha = 0.25f)
    }
    val thumbBg = when {
        onDarkSurface -> if (checked) Color.White else Color(0xFFD0D0D0)
        else -> if (checked) colors.textPrimary else colors.surfaceVariant
    }
    val iconTint = when {
        onDarkSurface -> Color(0xFF0F0F0F)
        else -> if (checked) colors.background else colors.textSecondary
    }
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(16.dp))
            .clickable(onClick = onToggle)
            .padding(horizontal = 6.dp, vertical = 6.dp),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier
                .width(34.dp)
                .height(14.dp)
                .clip(RoundedCornerShape(7.dp))
                .background(trackColor),
        )
        Box(
            modifier = Modifier
                .width(36.dp)
                .height(20.dp),
            contentAlignment = if (checked) Alignment.CenterEnd else Alignment.CenterStart,
        ) {
            Box(
                modifier = Modifier
                    .size(18.dp)
                    .clip(CircleShape)
                    .background(thumbBg),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = if (checked) Icons.Filled.PlayArrow else Icons.Filled.Pause,
                    contentDescription = if (checked) "Autoplay is on" else "Autoplay is off",
                    tint = iconTint,
                    modifier = Modifier.size(12.dp),
                )
            }
        }
    }
}

private fun LazyListScope.upNextRelatedSection(
    state: PlayerUiState,
    related: List<AndroidVideoItem>,
    onSelectChip: (Int) -> Unit,
    onToggleAutoplay: () -> Unit,
    onShowQueue: () -> Unit,
    onLoadMore: () -> Unit,
    onVideoClick: (AndroidVideoItem) -> Unit,
    onChannelClick: (String) -> Unit,
    onMoreClick: (AndroidVideoItem) -> Unit,
) {
    item(key = "up_next_hdr") {
        val colors = YtTheme.colors
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp, vertical = 10.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = "Up next",
                    color = colors.textPrimary,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Bold,
                )
                if (state.queue.size > 1 || state.activePlaylistId != null || state.activeMixId != null) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                        modifier = Modifier
                            .clip(RoundedCornerShape(14.dp))
                            .background(colors.surfaceVariant)
                            .clickable(onClick = onShowQueue)
                            .padding(horizontal = 10.dp, vertical = 4.dp),
                    ) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Outlined.PlaylistPlay,
                            contentDescription = "Open queue",
                            tint = colors.textPrimary,
                            modifier = Modifier.size(16.dp),
                        )
                        Text(
                            text = "Queue (${state.queue.size})",
                            color = colors.textPrimary,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                }
            }
            if (state.watchData?.isLive != true) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                    modifier = Modifier
                        .clip(RoundedCornerShape(14.dp))
                        .clickable(onClick = onToggleAutoplay)
                        .padding(start = 6.dp, end = 2.dp),
                ) {
                    Text(
                        text = "Autoplay",
                        color = colors.textSecondary,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Medium,
                    )
                    PlayerAutoplayPillSwitch(
                        checked = state.autoplayEnabled,
                        onDarkSurface = false,
                        onToggle = onToggleAutoplay,
                    )
                }
            }
        }
    }

    if (state.upNextChips.isNotEmpty()) {
        item(key = "up_next_chips") {
            YouTubeFilterChipRow(
                chips = state.upNextChips.mapIndexed { idx, chip ->
                    SimpleChip(chip.title, idx == state.upNextActiveChipIdx)
                },
                onChipClick = onSelectChip,
                modifier = Modifier.padding(bottom = 8.dp),
            )
        }
    }

    when {
        state.isLoadingRelated -> {
            item(key = "up_next_loading") {
                val colors = YtTheme.colors
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 24.dp),
                    horizontalArrangement = Arrangement.Center,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    CircularProgressIndicator(
                        color = colors.textPrimary,
                        strokeWidth = 2.dp,
                        modifier = Modifier.size(20.dp),
                    )
                    Spacer(modifier = Modifier.width(10.dp))
                    Text(
                        text = "Updating recommendations...",
                        color = colors.textSecondary,
                        fontSize = 13.sp,
                    )
                }
            }
        }
        related.isEmpty() && state.relatedContinuation == null -> {
            item(key = "up_next_empty") {
                val colors = YtTheme.colors
                Text(
                    text = "No related videos for this filter",
                    color = colors.textSecondary,
                    fontSize = 13.sp,
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 18.dp),
                )
            }
        }
        else -> {
            val distinctRelated = related.distinctBy { it.id }
            items(distinctRelated, key = { "rel_${it.id}" }) { relVideo ->
                FullBleedVideoCard(
                    video = relVideo,
                    onClick = { onVideoClick(relVideo) },
                    onChannelClick = relVideo.channelId?.let { cid ->
                        { onChannelClick(cid) }
                    },
                    onMoreClick = { onMoreClick(relVideo) },
                )
            }
            if (state.relatedContinuation != null) {
                item(key = "up_next_load_more") {
                    val colors = YtTheme.colors
                    LaunchedEffect(state.upNextActiveChipIdx, related.size, state.relatedContinuation) {
                        onLoadMore()
                    }
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 14.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        if (state.isLoadingMoreRelated) {
                            CircularProgressIndicator(
                                color = colors.textPrimary,
                                strokeWidth = 2.dp,
                                modifier = Modifier.size(22.dp),
                            )
                        } else if (related.isEmpty()) {
                            TextButton(onClick = onLoadMore) {
                                Text("Load more", color = colors.linkBlue)
                            }
                        }
                    }
                }
            }
        }
    }
}

@kotlin.OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun QueueBottomSheet(
    state: PlayerUiState,
    hasAiConfigured: Boolean,
    onCycleAutoRunMode: () -> Unit,
    onToggleAutoRunAi: () -> Unit,
    onOpenAiCut: () -> Unit,
    onPlayIndex: (Int) -> Unit,
    onMoveItem: (Int, Int) -> Unit,
    onRemoveItem: (Int) -> Unit,
    onClearQueue: () -> Unit,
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
                .fillMaxHeight(0.76f)
                .padding(bottom = 16.dp),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    val subtitle = when {
                        !state.mixTitle.isNullOrBlank() -> state.mixTitle
                        state.activePlaylistId != null -> "Playlist queue"
                        else -> "Playing queue"
                    }
                    Text(
                        text = "Queue (${state.queue.size})",
                        color = colors.textPrimary,
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    Text(
                        text = "$subtitle · ${(state.queueIndex + 1).coerceAtLeast(1)}/${state.queue.size.coerceAtLeast(1)}",
                        color = colors.textSecondary,
                        fontSize = 12.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                if (state.queue.size > 1) {
                    TextButton(onClick = onClearQueue) {
                        Text("Clear", color = colors.linkBlue)
                    }
                }
            }
            // Queue Auto-Cut & AI Cut automation bar (mirrors Desktop Queue Auto-Cut toggle + AI Cut)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 16.dp, end = 16.dp, bottom = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                val autoActive = state.autoCutRunMode != "off"
                val autoLabel = when (state.autoCutRunMode) {
                    "queue" -> "Auto-Cut: Queue"
                    "all" -> "Auto-Cut: All VODs"
                    else -> "Auto-Cut: Off"
                }
                Row(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(if (autoActive) colors.linkBlue.copy(alpha = 0.2f) else colors.surfaceVariant)
                        .clickable(onClick = onCycleAutoRunMode)
                        .padding(horizontal = 11.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    Icon(
                        imageVector = Icons.Filled.ContentCut,
                        contentDescription = null,
                        tint = if (autoActive) colors.linkBlue else colors.textSecondary,
                        modifier = Modifier.size(14.dp),
                    )
                    Text(
                        text = autoLabel,
                        color = if (autoActive) colors.linkBlue else colors.textPrimary,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Medium,
                    )
                }
                val aiAutoActive = autoActive && state.autoRunAiCutEnabled && hasAiConfigured
                Row(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(
                            if (aiAutoActive) Color(0xFFBA68C8).copy(alpha = 0.22f) else colors.surfaceVariant,
                        )
                        .clickable(onClick = onToggleAutoRunAi)
                        .padding(horizontal = 11.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    Icon(
                        imageVector = Icons.Filled.AutoAwesome,
                        contentDescription = null,
                        tint = if (aiAutoActive) Color(0xFFCE93D8) else colors.textSecondary,
                        modifier = Modifier.size(14.dp),
                    )
                    Text(
                        text = when {
                            !hasAiConfigured -> "AI Cut: Set key"
                            state.isAnalyzingAiCut -> "AI Cut..."
                            state.autoRunAiCutEnabled -> "AI Auto: ON"
                            else -> "AI Auto: OFF"
                        },
                        color = if (aiAutoActive) Color(0xFFCE93D8) else colors.textPrimary,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Medium,
                    )
                }
                Spacer(modifier = Modifier.weight(1f))
                Text(
                    text = "Options",
                    color = colors.linkBlue,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Medium,
                    modifier = Modifier
                        .clip(CircleShape)
                        .clickable(onClick = onOpenAiCut)
                        .padding(horizontal = 8.dp, vertical = 4.dp),
                )
            }
            HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
            if (state.queue.isEmpty()) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f),
                    contentAlignment = Alignment.Center,
                ) {
                    Text("Queue is empty", color = colors.textSecondary, fontSize = 14.sp)
                }
            } else {
                val listState = rememberLazyListState()
                val haptic = LocalHapticFeedback.current
                val density = LocalDensity.current
                val handleHitWidthPx = with(density) { 52.dp.toPx() }
                val edgeScrollZonePx = with(density) { 64.dp.toPx() }
                val maxEdgeScrollStepPx = with(density) { 14.dp.toPx() }
                val dragElevationPx = with(density) { 8.dp.toPx() }

                val itemKeys = remember(state.queue) {
                    val seen = HashMap<String, Int>()
                    state.queue.map { item ->
                        val count = (seen[item.id] ?: 0) + 1
                        seen[item.id] = count
                        if (count == 1) "q_${item.id}" else "q_${item.id}_$count"
                    }
                }
                val currentItemKeys by rememberUpdatedState(itemKeys)
                val currentOnMoveItem by rememberUpdatedState(onMoveItem)
                var draggingKey by remember { mutableStateOf<String?>(null) }
                var dragStartIdx by remember { mutableStateOf(-1) }
                var dragTargetIdx by remember { mutableStateOf(-1) }
                var dragItemHeightPx by remember { mutableFloatStateOf(0f) }
                var dragGrabOffsetPx by remember { mutableFloatStateOf(0f) }
                var dragCurrentY by remember { mutableFloatStateOf(0f) }
                var hasInitialScroll by remember { mutableStateOf(false) }

                fun updateDragTarget() {
                    val start = dragStartIdx
                    if (start < 0 || draggingKey == null) return
                    val visible = listState.layoutInfo.visibleItemsInfo
                    val maxIdx = currentItemKeys.lastIndex
                    if (visible.isEmpty() || maxIdx < 0) return
                    val draggedCenter = (dragCurrentY - dragGrabOffsetPx) + dragItemHeightPx / 2f
                    val newTarget = when {
                        draggedCenter < visible.first().offset -> visible.first().index
                        draggedCenter > visible.last().offset + visible.last().size -> visible.last().index
                        else -> visible.firstOrNull { info ->
                            draggedCenter >= info.offset && draggedCenter <= info.offset + info.size
                        }?.index ?: dragTargetIdx
                    }.coerceIn(0, maxIdx)
                    if (newTarget != dragTargetIdx) {
                        dragTargetIdx = newTarget
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    }
                }

                // Smooth edge auto-scroll while dragging near top or bottom of the sheet
                LaunchedEffect(draggingKey) {
                    if (draggingKey == null) return@LaunchedEffect
                    while (draggingKey != null) {
                        val info = listState.layoutInfo
                        val top = dragCurrentY - dragGrabOffsetPx
                        val bottom = top + dragItemHeightPx
                        val vpStart = info.viewportStartOffset.toFloat()
                        val vpEnd = info.viewportEndOffset.toFloat()
                        val step = when {
                            top < vpStart + edgeScrollZonePx && listState.canScrollBackward -> {
                                val factor = ((vpStart + edgeScrollZonePx - top) / edgeScrollZonePx)
                                    .coerceIn(0.2f, 1f)
                                -maxEdgeScrollStepPx * factor
                            }
                            bottom > vpEnd - edgeScrollZonePx && listState.canScrollForward -> {
                                val factor = ((bottom - (vpEnd - edgeScrollZonePx)) / edgeScrollZonePx)
                                    .coerceIn(0.2f, 1f)
                                maxEdgeScrollStepPx * factor
                            }
                            else -> 0f
                        }
                        if (step != 0f) {
                            val consumed = listState.scrollBy(step)
                            if (consumed != 0f) {
                                updateDragTarget()
                            }
                        }
                        delay(16L)
                    }
                }

                LaunchedEffect(state.activeVideo?.id) {
                    if (draggingKey != null || state.queueIndex !in state.queue.indices) {
                        return@LaunchedEffect
                    }
                    val targetIdx = (state.queueIndex - 1).coerceAtLeast(0)
                    if (!hasInitialScroll) {
                        listState.scrollToItem(targetIdx)
                        hasInitialScroll = true
                    } else if (state.activeVideo?.id != null) {
                        listState.animateScrollToItem(targetIdx)
                    }
                }

                LazyColumn(
                    state = listState,
                    userScrollEnabled = draggingKey == null,
                    modifier = Modifier
                        .weight(1f)
                        .pointerInput(Unit) {
                            awaitEachGesture {
                                // Initial pass sees touch events BEFORE ModalBottomSheet swipe-to-dismiss or Row.clickable
                                val down = awaitFirstDown(
                                    requireUnconsumed = false,
                                    pass = PointerEventPass.Initial,
                                )
                                if (down.position.x > handleHitWidthPx) return@awaitEachGesture
                                val hitItem = listState.layoutInfo.visibleItemsInfo.firstOrNull { info ->
                                    down.position.y >= info.offset && down.position.y <= info.offset + info.size
                                } ?: return@awaitEachGesture
                                val key = hitItem.key as? String ?: return@awaitEachGesture
                                val startIdx = currentItemKeys.indexOf(key)
                                if (startIdx < 0) return@awaitEachGesture
                                down.consume()
                                draggingKey = key
                                dragStartIdx = startIdx
                                dragTargetIdx = startIdx
                                dragItemHeightPx = hitItem.size.toFloat()
                                dragGrabOffsetPx = down.position.y - hitItem.offset
                                dragCurrentY = down.position.y
                                haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                val pointerId = down.id
                                try {
                                    while (true) {
                                        val event = awaitPointerEvent(pass = PointerEventPass.Initial)
                                        val change = event.changes.firstOrNull { it.id == pointerId }
                                            ?: event.changes.firstOrNull()
                                            ?: break
                                        if (!change.pressed) {
                                            change.consume()
                                            break
                                        }
                                        change.consume()
                                        dragCurrentY = change.position.y
                                        updateDragTarget()
                                    }
                                } finally {
                                    val from = dragStartIdx
                                    val to = dragTargetIdx
                                    draggingKey = null
                                    dragStartIdx = -1
                                    dragTargetIdx = -1
                                    dragItemHeightPx = 0f
                                    if (
                                        from >= 0 &&
                                        to >= 0 &&
                                        from != to &&
                                        from in currentItemKeys.indices &&
                                        to in currentItemKeys.indices
                                    ) {
                                        currentOnMoveItem(from, to)
                                    }
                                }
                            }
                        },
                ) {
                    itemsIndexed(state.queue, key = { idx, _ -> itemKeys[idx] }) { idx, item ->
                        val itemKey = itemKeys[idx]
                        val isCurrent = idx == state.queueIndex
                        val isDragging = draggingKey != null && idx == dragStartIdx
                        val targetShiftY = when {
                            draggingKey == null || isDragging -> 0f
                            dragStartIdx < dragTargetIdx && idx in (dragStartIdx + 1)..dragTargetIdx -> -dragItemHeightPx
                            dragStartIdx > dragTargetIdx && idx in dragTargetIdx until dragStartIdx -> dragItemHeightPx
                            else -> 0f
                        }
                        val shiftY by animateFloatAsState(
                            targetValue = targetShiftY,
                            animationSpec = tween(durationMillis = 120),
                            label = "queueRowShift",
                        )
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .zIndex(if (isDragging) 1f else 0f)
                                .graphicsLayer {
                                    if (isDragging) {
                                        val curOffset = listState.layoutInfo.visibleItemsInfo
                                            .firstOrNull { it.key == itemKey }?.offset?.toFloat()
                                        translationY = if (curOffset != null) {
                                            (dragCurrentY - dragGrabOffsetPx) - curOffset
                                        } else {
                                            0f
                                        }
                                        scaleX = 1.02f
                                        scaleY = 1.02f
                                        shadowElevation = dragElevationPx
                                        alpha = 0.96f
                                    } else if (draggingKey != null) {
                                        translationY = shiftY
                                    }
                                }
                                .background(
                                    when {
                                        isDragging -> colors.surfaceVariant
                                        isCurrent -> colors.linkBlue.copy(alpha = 0.14f)
                                        else -> Color.Transparent
                                    },
                                )
                                .clickable(enabled = draggingKey == null) { onPlayIndex(idx) }
                                .padding(end = 8.dp, top = 7.dp, bottom = 7.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Box(
                                modifier = Modifier
                                    .width(44.dp)
                                    .height(52.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = Icons.Filled.DragHandle,
                                    contentDescription = "Reorder queue item",
                                    tint = if (isDragging) colors.linkBlue else colors.textSecondary,
                                    modifier = Modifier.size(22.dp),
                                )
                            }
                            Box(
                                modifier = Modifier
                                    .width(92.dp)
                                    .aspectRatio(16f / 9f)
                                    .clip(RoundedCornerShape(6.dp))
                                    .background(colors.surfaceVariant),
                            ) {
                                AsyncImage(
                                    model = item.thumbnailUrl,
                                    contentDescription = item.title,
                                    contentScale = ContentScale.Crop,
                                    modifier = Modifier.fillMaxSize(),
                                )
                                if (item.durationText.isNotBlank()) {
                                    Box(
                                        modifier = Modifier
                                            .align(Alignment.BottomEnd)
                                            .padding(3.dp)
                                            .clip(RoundedCornerShape(3.dp))
                                            .background(Color(0xCC000000))
                                            .padding(horizontal = 4.dp, vertical = 1.dp),
                                    ) {
                                        Text(
                                            text = item.durationText,
                                            color = Color.White,
                                            fontSize = 9.sp,
                                        )
                                    }
                                }
                            }
                            Spacer(modifier = Modifier.width(10.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = item.title,
                                    color = if (isCurrent) colors.linkBlue else colors.textPrimary,
                                    fontSize = 13.5.sp,
                                    fontWeight = if (isCurrent) FontWeight.SemiBold else FontWeight.Medium,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                if (item.channel.isNotBlank()) {
                                    Text(
                                        text = item.channel,
                                        color = colors.textSecondary,
                                        fontSize = 12.sp,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            }
                            IconButton(
                                onClick = { onRemoveItem(idx) },
                                modifier = Modifier.size(36.dp),
                            ) {
                                Icon(
                                    Icons.Filled.Close,
                                    contentDescription = "Remove from queue",
                                    tint = colors.textSecondary,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        }
                    }
                    if (state.isRefillingQueue) {
                        item(key = "q_refill") {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(14.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                CircularProgressIndicator(
                                    color = colors.textSecondary,
                                    strokeWidth = 2.dp,
                                    modifier = Modifier.size(20.dp),
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

@kotlin.OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PlayerSettingsBottomSheet(
    state: PlayerUiState,
    controller: YtPlayerController,
    onOpenAiCut: () -> Unit,
    onSelectQuality: (String) -> Unit,
    onSelectSpeed: (Float) -> Unit,
    onSelectSeekStep: (Int) -> Unit,
    onSelectCaption: (Int?, String?) -> Unit,
    onSelectAudioTrack: (Int) -> Unit,
    onToggleAudioOnly: () -> Unit,
    onToggleAutoplay: () -> Unit,
    onToggleBackgroundPlayback: () -> Unit,
    onSetSleepMinutes: (Int) -> Unit,
    onSetSleepEndOfVideo: () -> Unit,
    onCancelSleepTimer: () -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = YtTheme.colors
    val context = LocalContext.current
    val progressState by controller.progressState.collectAsState()
    var subPage by remember { mutableStateOf("root") }
    var showCustomSleepDialog by remember { mutableStateOf(false) }
    var customSleepMinutesText by remember { mutableStateOf("25") }
    val speeds = listOf(0.25f, 0.5f, 0.75f, 1.0f, 1.25f, 1.5f, 1.75f, 2.0f)
    val captions = state.watchData?.captions.orEmpty()
    val tlangs = state.watchData?.translationLanguages.orEmpty()
    val audioTracks = state.watchData?.audioTracks.orEmpty()

    BackHandler(enabled = subPage != "root") {
        subPage = if (subPage == "tlang") "captions" else "root"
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
                        onClick = {
                            if (captions.isNotEmpty()) subPage = "captions"
                            else Toast.makeText(context, "Captions unavailable for this video", Toast.LENGTH_SHORT).show()
                        },
                    )
                    SettingsSheetItem(
                        title = "Playback speed",
                        value = if (state.playbackSpeed == 1.0f) "Normal" else "${state.playbackSpeed}x",
                        onClick = { subPage = "speed" },
                    )
                    SettingsSheetItem(
                        title = "Double-tap to seek",
                        value = "${state.seekStepSecs}s",
                        onClick = { subPage = "seek_step" },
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
                            .clickable(onClick = onToggleAutoplay)
                            .padding(horizontal = 16.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(text = "Autoplay next video", color = colors.textPrimary, fontSize = 15.sp)
                        Switch(
                            checked = state.autoplayEnabled,
                            onCheckedChange = { onToggleAutoplay() },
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
                    val remSleepMs = progressState.sleepTimerRemainingMs
                    val sleepLabel = when {
                        state.sleepTimerEndOfVideo -> "End of video"
                        remSleepMs != null -> formatMillis(remSleepMs)
                        else -> "Off"
                    }
                    SettingsSheetItem(
                        title = "Sleep timer",
                        value = sleepLabel,
                        onClick = { subPage = "sleep" },
                    )
                    if (state.watchData?.isLive != true) {
                        val cutVal = when {
                            state.aiCutEnabled && state.autoCutEnabled -> "AI + Silence"
                            state.aiCutEnabled -> "AI Cut ON"
                            state.autoCutEnabled -> "Auto-Cut ON"
                            else -> "Off"
                        }
                        SettingsSheetItem(
                            title = "AI & Auto-Cut (Storytelling)",
                            value = cutVal,
                            onClick = onOpenAiCut,
                        )
                    }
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
                    SettingsSubPageHeader(title = "Captions", onBack = { subPage = "root" })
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
                    SettingsSubPageHeader(title = "Auto-translate", onBack = { subPage = "captions" })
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
                    SettingsSubPageHeader(title = "Audio track", onBack = { subPage = "root" })
                    audioTracks.forEachIndexed { idx, track ->
                        SettingsRadioRow(
                            label = track.label,
                            selected = idx == state.selectedAudioTrackIndex,
                            onClick = { onSelectAudioTrack(idx) },
                        )
                    }
                }

                "sleep" -> {
                    SettingsSubPageHeader(title = "Sleep timer", onBack = { subPage = "root" })
                    val activeSleepRemMs = progressState.sleepTimerRemainingMs
                    SettingsRadioRow(
                        label = "Off",
                        selected = !state.sleepTimerEndOfVideo && activeSleepRemMs == null,
                        onClick = onCancelSleepTimer,
                    )
                    listOf(10, 15, 20, 30, 45, 60).forEach { mins ->
                        val isPresetSelected = !state.sleepTimerEndOfVideo &&
                            activeSleepRemMs != null &&
                            activeSleepRemMs in ((mins - 1) * 60_000L + 1L)..(mins * 60_000L)
                        SettingsRadioRow(
                            label = "$mins minutes",
                            selected = isPresetSelected,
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
                    SettingsSubPageHeader(title = "Quality", onBack = { subPage = "root" })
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
                    SettingsSubPageHeader(title = "Playback speed", onBack = { subPage = "root" })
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

                "seek_step" -> {
                    SettingsSubPageHeader(title = "Double-tap to seek", onBack = { subPage = "root" })
                    listOf(5, 10, 15, 20, 30).forEach { secs ->
                        SettingsRadioRow(
                            label = "$secs seconds",
                            selected = secs == state.seekStepSecs,
                            onClick = { onSelectSeekStep(secs) },
                        )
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
                        if (mins != null && mins in 1..600) {
                            showCustomSleepDialog = false
                            onSetSleepMinutes(mins)
                        } else {
                            Toast.makeText(context, "Enter 1-600 minutes", Toast.LENGTH_SHORT).show()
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
private fun SettingsSubPageHeader(title: String, onBack: () -> Unit) {
    val colors = YtTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 6.dp, vertical = 4.dp),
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
            text = title,
            color = colors.textPrimary,
            fontSize = 16.sp,
            fontWeight = FontWeight.Bold,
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
    controller: YtPlayerController,
    onSeekToMs: (Long) -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = YtTheme.colors
    val progressState by controller.progressState.collectAsState()
    val currentSecs = progressState.positionMs / 1000.0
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
                .fillMaxHeight(0.70f),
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
    controller: YtPlayerController,
    onRetry: () -> Unit,
    onSeekToMs: (Long) -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = YtTheme.colors
    val context = LocalContext.current
    val progressState by controller.progressState.collectAsState()
    var query by remember { mutableStateOf("") }
    val listState = rememberLazyListState()
    val currentSecs = progressState.positionMs / 1000.0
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
                .fillMaxHeight(0.78f)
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

/**
 * Stops pointer hits inside a full-screen overlay from falling through to siblings
 * underneath (such as Home Shorts shelves). Keeping an active [pointerInput] node
 * covering the overlay blocks sibling hit-testing in the parent [Box] without
 * consuming events on the top-down [PointerEventPass.Final] pass, so child
 * scrollables, chips, and text fields receive untouched gesture streams.
 */
private fun Modifier.blockUnderlyingTouches(): Modifier = pointerInput(Unit) {
    awaitPointerEventScope {
        while (true) {
            awaitPointerEvent(PointerEventPass.Main)
        }
    }
}

@Composable
private fun CommentsPanel(
    state: PlayerUiState,
    onSelectSort: (Int) -> Unit,
    onLikeComment: (AndroidCommentItem) -> Unit,
    onLoadReplies: (AndroidCommentItem) -> Unit,
    onPostComment: (String, AndroidCommentItem?) -> Unit,
    onLoadMore: () -> Unit,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = YtTheme.colors
    var composerText by remember { mutableStateOf("") }
    var replyTarget by remember { mutableStateOf<AndroidCommentItem?>(null) }
    var replyFocusNonce by remember { mutableIntStateOf(0) }
    var searchOpen by remember { mutableStateOf(false) }
    var searchQuery by remember { mutableStateOf("") }
    val searchFocusRequester = remember { FocusRequester() }
    val composerFocusRequester = remember { FocusRequester() }
    val keyboardController = LocalSoftwareKeyboardController.current
    val searchPillInteraction = remember { MutableInteractionSource() }
    val composerPillInteraction = remember { MutableInteractionSource() }
    val density = LocalDensity.current
    val isImeOpen = WindowInsets.ime.getBottom(density) > 0
    LaunchedEffect(searchOpen) {
        if (searchOpen) {
            runCatching { searchFocusRequester.requestFocus() }
            keyboardController?.show()
        }
    }
    LaunchedEffect(replyFocusNonce) {
        if (replyFocusNonce > 0 && replyTarget != null) {
            runCatching { composerFocusRequester.requestFocus() }
            keyboardController?.show()
        }
    }
    val shownComments = remember(state.comments, searchQuery) {
        if (searchQuery.isBlank()) {
            state.comments
        } else {
            val q = searchQuery.trim()
            state.comments.filter {
                it.text.contains(q, ignoreCase = true) || it.author.contains(q, ignoreCase = true)
            }
        }
    }

    Column(
        modifier = modifier
            .background(colors.background)
            .windowInsetsPadding(WindowInsets.navigationBars.union(WindowInsets.ime)),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 6.dp),
            contentAlignment = Alignment.Center,
        ) {
            Box(
                modifier = Modifier
                    .width(36.dp)
                    .height(4.dp)
                    .clip(CircleShape)
                    .background(colors.textSecondary.copy(alpha = 0.4f)),
            )
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 16.dp, end = 6.dp, top = 2.dp, bottom = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = "Comments",
                    color = colors.textPrimary,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                )
                if (state.comments.isNotEmpty()) {
                    Spacer(modifier = Modifier.width(8.dp))
                    Text(
                        text = "${state.comments.size}",
                        color = colors.textSecondary,
                        fontSize = 14.sp,
                    )
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                IconButton(onClick = { searchOpen = !searchOpen; if (!searchOpen) searchQuery = "" }) {
                    Icon(Icons.Filled.Search, contentDescription = "Search comments", tint = colors.textPrimary)
                }
                IconButton(onClick = onClose) {
                    Icon(Icons.Filled.Close, contentDescription = "Close", tint = colors.textPrimary)
                }
            }
        }
        if (searchOpen) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 4.dp)
                    .clip(RoundedCornerShape(18.dp))
                    .background(colors.surfaceVariant)
                    .clickable(
                        interactionSource = searchPillInteraction,
                        indication = null,
                    ) {
                        runCatching { searchFocusRequester.requestFocus() }
                        keyboardController?.show()
                    }
                    .padding(horizontal = 14.dp, vertical = 8.dp),
            ) {
                if (searchQuery.isEmpty()) {
                    Text("Search comments...", color = colors.textSecondary, fontSize = 13.sp)
                }
                BasicTextField(
                    value = searchQuery,
                    onValueChange = { searchQuery = it },
                    singleLine = true,
                    textStyle = TextStyle(color = colors.textPrimary, fontSize = 13.sp),
                    cursorBrush = SolidColor(colors.textPrimary),
                    modifier = Modifier
                        .fillMaxWidth()
                        .focusRequester(searchFocusRequester),
                )
            }
        }
        if (state.commentSortOptions.isNotEmpty() && !isImeOpen) {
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

        val commentsListState = rememberLazyListState()
        LazyColumn(
            state = commentsListState,
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f),
            contentPadding = PaddingValues(bottom = 12.dp),
        ) {
            items(shownComments, key = { "c_${it.id}_${it.author}" }) { c ->
                CommentRow(
                    comment = c,
                    commentEmotes = state.commentEmotes,
                    replies = state.expandedReplies[c.id].orEmpty(),
                    isLoadingReplies = state.loadingReplyIds.contains(c.id),
                    onLike = { onLikeComment(c) },
                    onReplyClick = {
                        if (c.replyParams != null) {
                            replyTarget = c.copy(replyMention = null)
                            replyFocusNonce++
                        }
                    },
                    onNestedReply = { child ->
                        replyTarget = c.nestedTarget(child)
                        composerText = child.authorHandle?.let { "$it " }.orEmpty() + composerText
                        replyFocusNonce++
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
                    .padding(horizontal = 12.dp, vertical = 4.dp),
                horizontalArrangement = Arrangement.SpaceEvenly,
            ) {
                listOf("❤️", "😂", "🎉", "😢", "😮", "😅", "😊").forEach { emoji ->
                    Text(
                        text = emoji,
                        fontSize = 18.sp,
                        modifier = Modifier
                            .clip(CircleShape)
                            .clickable { composerText += emoji }
                            .padding(horizontal = 8.dp, vertical = 2.dp),
                    )
                }
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(20.dp))
                        .background(colors.surfaceVariant)
                        .clickable(
                            interactionSource = composerPillInteraction,
                            indication = null,
                        ) {
                            runCatching { composerFocusRequester.requestFocus() }
                            keyboardController?.show()
                        }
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
                        modifier = Modifier
                            .fillMaxWidth()
                            .focusRequester(composerFocusRequester),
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

@Composable
private fun CommentRow(
    comment: AndroidCommentItem,
    commentEmotes: List<AndroidLiveChatEmote>,
    replies: List<AndroidCommentItem>,
    isLoadingReplies: Boolean,
    onLike: () -> Unit,
    onReplyClick: () -> Unit,
    onNestedReply: (AndroidCommentItem) -> Unit,
    onViewReplies: () -> Unit,
) {
    val colors = YtTheme.colors
    val showThreadLine = comment.repliesToken != null || replies.isNotEmpty()
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(IntrinsicSize.Min)
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            modifier = Modifier.fillMaxHeight(),
        ) {
            ChannelAvatar(url = comment.avatarUrl, channelName = comment.author, size = 30.dp)
            if (showThreadLine) {
                Spacer(modifier = Modifier.height(6.dp))
                Box(
                    modifier = Modifier
                        .width(1.dp)
                        .weight(1f)
                        .background(colors.divider),
                )
            }
        }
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
            CommentRichText(
                text = comment.text,
                hasReplyMention = comment.hasReplyMention,
                emotes = commentEmotes,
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
                                CommentRichText(
                                    text = rep.text,
                                    hasReplyMention = rep.hasReplyMention,
                                    emotes = commentEmotes,
                                    color = colors.textPrimary,
                                    fontSize = 13.sp,
                                    lineHeight = 18.sp,
                                )
                                if (comment.replyParams != null || rep.replyParams != null) {
                                    Text("Reply", color = colors.linkBlue, fontSize = 12.sp,
                                        modifier = Modifier.clickable {
                                            onNestedReply(rep)
                                        }.padding(vertical = 6.dp),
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

@Composable
private fun YouTubeSlimSeekbar(
    progress: Float,
    buffered: Float,
    isDragging: Boolean,
    activeColor: Color,
    durationSecs: Double,
    heatmap: List<AndroidHeatmapPoint>,
    chapters: List<AndroidChapter>,
    sponsorSegments: List<AndroidSponsorSegment>,
    isSponsorCategoryVisible: (AndroidSponsorCategory) -> Boolean,
    cutSegments: List<AndroidCutSegment>,
    onScrubStart: (Float) -> Unit,
    onScrubMove: (Float) -> Unit,
    onScrubEnd: () -> Unit,
    onTapSeek: (Float) -> Unit,
    modifier: Modifier = Modifier,
) {
    val showHeatmap = isDragging && heatmap.isNotEmpty() && durationSecs > 0.0
    val currentOnTapSeek by rememberUpdatedState(onTapSeek)
    val currentOnScrubStart by rememberUpdatedState(onScrubStart)
    val currentOnScrubMove by rememberUpdatedState(onScrubMove)
    val currentOnScrubEnd by rememberUpdatedState(onScrubEnd)
    val heatmapNorm = remember(heatmap, durationSecs) {
        if (heatmap.isEmpty() || durationSecs <= 0.0) emptyList()
        else heatmap.map { pt ->
            val midFrac = (((pt.startSecs + pt.endSecs) * 0.5) / durationSecs).toFloat().coerceIn(0f, 1f)
            val normInt = pt.intensity.toFloat().coerceIn(0f, 1f)
            midFrac to normInt
        }
    }
    val heatmapPath = remember { Path() }
    var cachedHeatmapKey by remember { mutableStateOf<Any?>(null) }

    Box(
        modifier = modifier
            .height(if (showHeatmap) 42.dp else 20.dp)
            .pointerInput(Unit) {
                detectTapGestures { offset ->
                    val frac = if (size.width > 0) (offset.x / size.width.toFloat()).coerceIn(0f, 1f) else 0f
                    currentOnTapSeek(frac)
                }
            }
            .pointerInput(Unit) {
                detectHorizontalDragGestures(
                    onDragStart = { offset ->
                        val frac = if (size.width > 0) (offset.x / size.width.toFloat()).coerceIn(0f, 1f) else 0f
                        currentOnScrubStart(frac)
                    },
                    onHorizontalDrag = { change, _ ->
                        change.consume()
                        val frac = if (size.width > 0) (change.position.x / size.width.toFloat()).coerceIn(0f, 1f) else 0f
                        currentOnScrubMove(frac)
                    },
                    onDragEnd = { currentOnScrubEnd() },
                    onDragCancel = { currentOnScrubEnd() },
                )
            },
        contentAlignment = Alignment.BottomCenter,
    ) {
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(if (showHeatmap) 38.dp else 14.dp),
        ) {
            val trackHeight = (if (isDragging) 4.dp else 2.5.dp).toPx()
            val dotRadius = (if (isDragging) 7.dp else 5.dp).toPx()
            val bottomPad = (if (isDragging) 7.5.dp else 5.5.dp).toPx()
            val trackY = (size.height - bottomPad - trackHeight / 2f).coerceAtLeast(0f)
            val corner = CornerRadius(trackHeight / 2f, trackHeight / 2f)

            // Most Replayed heatmap curve sitting directly above the seekbar track while scrubbing
            if (showHeatmap) {
                val key = Triple(heatmapNorm, size.width, trackY)
                if (cachedHeatmapKey != key) {
                    val maxCurveH = (trackY - 2.dp.toPx()).coerceAtLeast(6.dp.toPx())
                    heatmapPath.reset()
                    heatmapPath.moveTo(0f, trackY)
                    heatmapNorm.forEach { (midFrac, normInt) ->
                        heatmapPath.lineTo(midFrac * size.width, trackY - (normInt * maxCurveH))
                    }
                    heatmapPath.lineTo(size.width, trackY)
                    heatmapPath.close()
                    cachedHeatmapKey = key
                }
                drawPath(
                    path = heatmapPath,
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

            // SponsorBlock colored segment overlays & POI highlight diamonds along the seekbar track
            if (sponsorSegments.isNotEmpty() && durationSecs > 0.0) {
                sponsorSegments.forEach { seg ->
                    if (!isSponsorCategoryVisible(seg.category)) return@forEach
                    val segColor = sponsorCategoryColor(seg.category)
                    if (seg.isPoi) {
                        val px = (seg.start / durationSecs).toFloat().coerceIn(0f, 1f) * size.width
                        val tickW = 2.5.dp.toPx()
                        val tickH = trackHeight + 4.dp.toPx()
                        val tickTop = trackY + (trackHeight - tickH) / 2f
                        drawRoundRect(
                            color = segColor,
                            topLeft = Offset((px - tickW * 0.5f).coerceIn(0f, (size.width - tickW).coerceAtLeast(0f)), tickTop),
                            size = Size(tickW, tickH),
                            cornerRadius = CornerRadius(tickW / 2f, tickW / 2f),
                        )
                    } else {
                        val startFrac = (seg.start / durationSecs).toFloat().coerceIn(0f, 1f)
                        val endFrac = (seg.end / durationSecs).toFloat().coerceIn(startFrac, 1f)
                        val segX = startFrac * size.width
                        val segW = ((endFrac - startFrac) * size.width).coerceAtLeast(3.dp.toPx())
                        drawRect(
                            color = segColor.copy(alpha = 0.88f),
                            topLeft = Offset(segX, trackY),
                            size = Size(segW.coerceAtMost((size.width - segX).coerceAtLeast(0f)), trackHeight),
                        )
                    }
                }
            }

            // Auto-Cut & AI Cut colored segment overlays along seekbar track
            if (cutSegments.isNotEmpty() && durationSecs > 0.0) {
                cutSegments.forEach { seg ->
                    if (!seg.enabled) return@forEach
                    val startFrac = (seg.startSecs / durationSecs).toFloat().coerceIn(0f, 1f)
                    val endFrac = (seg.endSecs / durationSecs).toFloat().coerceIn(startFrac, 1f)
                    val segX = startFrac * size.width
                    val segW = ((endFrac - startFrac) * size.width).coerceAtLeast(2.dp.toPx())
                    val segColor = if (seg.isAi) Color(0xFFBA68C8) else Color(0xFF26A69A)
                    drawRect(
                        color = segColor.copy(alpha = 0.85f),
                        topLeft = Offset(segX, trackY),
                        size = Size(segW.coerceAtMost((size.width - segX).coerceAtLeast(0f)), trackHeight),
                    )
                }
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

@kotlin.OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun AiCutBottomSheet(
    state: PlayerUiState,
    defaultPreset: AndroidAiCutPreset,
    onSetAutoRunMode: (String) -> Unit,
    onToggleAutoRunAi: (Boolean) -> Unit,
    onToggleAutoCut: () -> Unit,
    onToggleAiCut: (Boolean) -> Unit,
    onAnalyzeAi: (AndroidAiCutPreset?, Boolean) -> Unit,
    onToggleSegment: (Int) -> Unit,
    onSeekToMs: (Long) -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = YtTheme.colors
    var selectedPreset by remember(defaultPreset) { mutableStateOf(defaultPreset) }
    val presets = listOf(
        AndroidAiCutPreset.STORYTELLING_ONLY to "Storytelling only",
        AndroidAiCutPreset.SKIP_DONATIONS_AND_BANTER to "Skip banter & donations",
        AndroidAiCutPreset.HIGHLIGHTS_ONLY to "Highlights only",
        AndroidAiCutPreset.CUSTOM to "Custom prompt",
    )

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = colors.surfaceElevated,
        shape = RoundedCornerShape(topStart = 16.dp, topEnd = 16.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .fillMaxHeight(0.78f)
                .navigationBarsPadding()
                .padding(horizontal = 16.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Icon(Icons.Filled.AutoAwesome, null, tint = Color(0xFFBA68C8), modifier = Modifier.size(20.dp))
                    Text(
                        text = "AI Cut & Auto-Cut",
                        color = colors.textPrimary,
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
                IconButton(onClick = onDismiss) {
                    Icon(Icons.Filled.Close, contentDescription = "Close", tint = colors.textPrimary)
                }
            }

            // Silence Auto-Cut row
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(colors.surfaceVariant)
                    .clickable(onClick = onToggleAutoCut)
                    .padding(horizontal = 14.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "Silence Auto-Cut",
                        color = colors.textPrimary,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        text = if (state.silenceCutSegments.isNotEmpty()) {
                            "${state.silenceCutSegments.size} dead-air pauses detected"
                        } else {
                            "Speed up short pauses & skip long silences"
                        },
                        color = colors.textSecondary,
                        fontSize = 12.sp,
                    )
                }
                Switch(
                    checked = state.autoCutEnabled,
                    onCheckedChange = { onToggleAutoCut() },
                )
            }

            Spacer(modifier = Modifier.height(10.dp))

            Text("Auto-Run in Queue / All Videos", color = colors.textSecondary, fontSize = 12.sp)
            Spacer(modifier = Modifier.height(6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf(
                    "off" to "Off",
                    "queue" to "Queue only",
                    "all" to "All videos",
                ).forEach { (mode, label) ->
                    val active = state.autoCutRunMode == mode
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(8.dp))
                            .background(if (active) colors.chipSelectedBg else colors.chipUnselectedBg)
                            .clickable { onSetAutoRunMode(mode) }
                            .padding(horizontal = 12.dp, vertical = 6.dp),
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
            if (state.autoCutRunMode != "off") {
                Spacer(modifier = Modifier.height(8.dp))
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(colors.surfaceVariant)
                        .clickable { onToggleAutoRunAi(!state.autoRunAiCutEnabled) }
                        .padding(horizontal = 14.dp, vertical = 8.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text("Auto-run AI Story Cut automatically", color = colors.textPrimary, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                        Text("Also analyze storytelling cuts when next video starts", color = colors.textSecondary, fontSize = 11.sp)
                    }
                    Switch(
                        checked = state.autoRunAiCutEnabled,
                        onCheckedChange = onToggleAutoRunAi,
                    )
                }
            }

            Spacer(modifier = Modifier.height(12.dp))

            Text(
                text = "AI Story / Live VOD Cut",
                color = colors.textPrimary,
                fontSize = 14.sp,
                fontWeight = FontWeight.SemiBold,
            )
            Spacer(modifier = Modifier.height(6.dp))
            LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                items(presets) { (preset, label) ->
                    val active = preset == selectedPreset
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(8.dp))
                            .background(if (active) colors.chipSelectedBg else colors.chipUnselectedBg)
                            .clickable { selectedPreset = preset }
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

            Spacer(modifier = Modifier.height(10.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Button(
                    onClick = { onAnalyzeAi(selectedPreset, state.aiCutSegments.isNotEmpty()) },
                    enabled = !state.isAnalyzingAiCut,
                    shape = CircleShape,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = colors.linkBlue,
                        contentColor = Color.Black,
                    ),
                    modifier = Modifier.weight(1f),
                ) {
                    if (state.isAnalyzingAiCut) {
                        CircularProgressIndicator(
                            color = Color.Black,
                            strokeWidth = 2.dp,
                            modifier = Modifier.size(16.dp),
                        )
                        Spacer(modifier = Modifier.width(8.dp))
                        Text("Analyzing...", fontWeight = FontWeight.SemiBold)
                    } else {
                        Icon(Icons.Filled.AutoAwesome, null, modifier = Modifier.size(16.dp))
                        Spacer(modifier = Modifier.width(6.dp))
                        Text(
                            text = if (state.aiCutSegments.isNotEmpty()) "Re-analyze" else "Analyze Story Cuts",
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
                if (state.aiCutSegments.isNotEmpty()) {
                    Switch(
                        checked = state.aiCutEnabled,
                        onCheckedChange = onToggleAiCut,
                    )
                }
            }

            state.aiCutError?.let { err ->
                Spacer(modifier = Modifier.height(8.dp))
                Text(err, color = colors.ytRed, fontSize = 12.sp)
            }
            state.aiCutModelUsed?.let { model ->
                Spacer(modifier = Modifier.height(4.dp))
                val totalAiSecs = state.aiCutSegments.filter { it.enabled }
                    .sumOf { (it.endSecs - it.startSecs).coerceAtLeast(0.0) }.toLong()
                Text(
                    text = "Model: $model${if (state.aiCutFromCache) " (cached)" else ""} · ${state.aiCutSegments.size} segments · saves ${formatMillis(totalAiSecs * 1000L)}",
                    color = colors.textSecondary,
                    fontSize = 12.sp,
                )
            }

            Spacer(modifier = Modifier.height(8.dp))
            HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
            LazyColumn(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f),
                contentPadding = PaddingValues(vertical = 8.dp),
            ) {
                itemsIndexed(state.aiCutSegments, key = { idx, s -> "ai_${idx}_${s.startSecs}" }) { idx, seg ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { onSeekToMs((seg.startSecs * 1000.0).toLong()) }
                            .padding(vertical = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Checkbox(
                            checked = seg.enabled,
                            onCheckedChange = { onToggleSegment(idx) },
                        )
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "${formatMillis((seg.startSecs * 1000.0).toLong())} – ${formatMillis((seg.endSecs * 1000.0).toLong())}",
                                color = Color(0xFFCE93D8),
                                fontSize = 12.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                            Text(
                                text = seg.reason.ifBlank { "Excluded segment" },
                                color = colors.textPrimary,
                                fontSize = 13.sp,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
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

@Composable
private fun BoxlessSeekOverlay(
    isForward: Boolean,
    seconds: Int,
    modifier: Modifier = Modifier,
) {
    val transition = rememberInfiniteTransition(label = "seek_chevrons")
    val pulse by transition.animateFloat(
        initialValue = 0f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 520),
            repeatMode = RepeatMode.Restart,
        ),
        label = "chevron_wave",
    )

    Box(
        modifier = modifier,
        contentAlignment = Alignment.Center,
    ) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(3.dp),
        ) {
            // Animated << or >> chevrons with soft drop shadow and NO background box
            Canvas(modifier = Modifier.size(width = 44.dp, height = 20.dp)) {
                val strokeW = 2.6.dp.toPx()
                val chevW = 8.dp.toPx()
                val chevH = 12.dp.toPx()
                val centerY = size.height / 2f
                val gap = 11.dp.toPx()
                val baseX = size.width / 2f
                val offsets = if (isForward) listOf(-gap * 0.55f, gap * 0.55f) else listOf(gap * 0.55f, -gap * 0.55f)
                offsets.forEachIndexed { idx, dx ->
                    val phase = ((pulse - idx * 0.32f) + 1f) % 1f
                    val alpha = (0.45f + 0.55f * kotlin.math.sin(phase * Math.PI).toFloat()).coerceIn(0.4f, 1f)
                    val cx = baseX + dx
                    val dir = if (isForward) 1f else -1f
                    val shadowOffset = 1.4.dp.toPx()
                    val shadowPath = Path().apply {
                        moveTo(cx - dir * (chevW * 0.5f), centerY - chevH / 2f + shadowOffset)
                        lineTo(cx + dir * (chevW * 0.5f), centerY + shadowOffset)
                        lineTo(cx - dir * (chevW * 0.5f), centerY + chevH / 2f + shadowOffset)
                    }
                    drawPath(
                        path = shadowPath,
                        color = Color(0x99000000),
                        style = Stroke(width = strokeW + 0.8f, cap = StrokeCap.Round, join = StrokeJoin.Round),
                    )
                    val path = Path().apply {
                        moveTo(cx - dir * (chevW * 0.5f), centerY - chevH / 2f)
                        lineTo(cx + dir * (chevW * 0.5f), centerY)
                        lineTo(cx - dir * (chevW * 0.5f), centerY + chevH / 2f)
                    }
                    drawPath(
                        path = path,
                        color = Color.White.copy(alpha = alpha),
                        style = Stroke(width = strokeW, cap = StrokeCap.Round, join = StrokeJoin.Round),
                    )
                }
            }
            Text(
                text = "${seconds}s",
                color = Color.White,
                fontSize = 15.sp,
                fontWeight = FontWeight.Bold,
                style = TextStyle(
                    shadow = Shadow(
                        color = Color(0xCC000000),
                        offset = Offset(0f, 2f),
                        blurRadius = 6f,
                    ),
                ),
            )
        }
    }
}

private fun sponsorCategoryColor(cat: AndroidSponsorCategory): Color = when (cat) {
    AndroidSponsorCategory.SPONSOR -> Color(0xFF00D400)
    AndroidSponsorCategory.SELF_PROMO -> Color(0xFFFFFF00)
    AndroidSponsorCategory.INTERACTION -> Color(0xFFCC00FF)
    AndroidSponsorCategory.INTRO,
    AndroidSponsorCategory.OUTRO -> Color(0xFF00E5FF)
    AndroidSponsorCategory.PREVIEW -> Color(0xFF008FD6)
    AndroidSponsorCategory.MUSIC_OFFTOPIC -> Color(0xFFFF9900)
    AndroidSponsorCategory.FILLER -> Color(0xFF7300FF)
    AndroidSponsorCategory.HIGHLIGHT -> Color(0xFF40C4FF)
}

private fun sponsorCategoryLabel(cat: AndroidSponsorCategory): String = when (cat) {
    AndroidSponsorCategory.SPONSOR -> "Sponsor"
    AndroidSponsorCategory.SELF_PROMO -> "Self-Promo"
    AndroidSponsorCategory.INTERACTION -> "Interaction"
    AndroidSponsorCategory.INTRO -> "Intro"
    AndroidSponsorCategory.OUTRO -> "Outro"
    AndroidSponsorCategory.PREVIEW -> "Preview"
    AndroidSponsorCategory.MUSIC_OFFTOPIC -> "Off-topic Music"
    AndroidSponsorCategory.FILLER -> "Filler"
    AndroidSponsorCategory.HIGHLIGHT -> "Highlight"
}
