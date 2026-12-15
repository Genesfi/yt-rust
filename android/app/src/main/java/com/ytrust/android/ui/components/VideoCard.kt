package com.ytrust.android.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.PlaylistAdd
import androidx.compose.material.icons.automirrored.outlined.PlaylistPlay
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.outlined.AccountCircle
import androidx.compose.material.icons.outlined.Block
import androidx.compose.material.icons.outlined.ContentCopy
import androidx.compose.material.icons.outlined.QueuePlayNext
import androidx.compose.material.icons.outlined.RemoveCircleOutline
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.WatchLater
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import com.ytrust.android.ui.theme.YtTheme
import uniffi.yt_core_ffi.AndroidVideoItem
import kotlin.math.abs

@Composable
fun ChannelAvatar(
    url: String?,
    channelName: String,
    size: Dp = 36.dp,
    onClick: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val palette = listOf(
        Color(0xFF3F51B5),
        Color(0xFF00897B),
        Color(0xFFD81B60),
        Color(0xFF8E24AA),
        Color(0xFF1E88E5),
        Color(0xFFEF6C00),
        Color(0xFF43A047),
    )
    val bgColor = palette[abs(channelName.hashCode()) % palette.size]
    val initial = channelName.trim().firstOrNull()?.uppercaseChar()?.toString() ?: "Y"

    Box(
        modifier = modifier
            .size(size)
            .clip(CircleShape)
            .background(bgColor)
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = initial,
            color = Color.White,
            fontSize = (size.value * 0.42f).sp,
            fontWeight = FontWeight.SemiBold,
        )
        if (!url.isNullOrBlank()) {
            AsyncImage(
                model = url,
                contentDescription = channelName,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
}

@Composable
fun VideoThumbnailOverlayBadges(
    video: AndroidVideoItem,
    modifier: Modifier = Modifier,
) {
    val colors = YtTheme.colors
    Box(modifier = modifier.fillMaxSize()) {
        // Playlist / Mix right-side translucent strip (matches official YT Android)
        if (video.playlistBrowseId != null || video.mixPlaylistId != null) {
            Box(
                modifier = Modifier
                    .align(Alignment.CenterEnd)
                    .fillMaxHeight()
                    .fillMaxWidth(0.36f)
                    .background(Color(0xB3000000)),
                contentAlignment = Alignment.Center,
            ) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Outlined.PlaylistPlay,
                        contentDescription = null,
                        tint = Color.White,
                        modifier = Modifier.size(26.dp),
                    )
                    if (video.durationText.isNotBlank()) {
                        Text(
                            text = video.durationText,
                            color = Color.White,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                }
            }
        } else if (video.isLive) {
            Row(
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .padding(8.dp)
                    .clip(RoundedCornerShape(4.dp))
                    .background(colors.liveRed)
                    .padding(horizontal = 6.dp, vertical = 2.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(6.dp)
                        .clip(CircleShape)
                        .background(Color.White),
                )
                Text(
                    text = "LIVE",
                    color = Color.White,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
        } else if (video.isUpcoming) {
            Box(
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .padding(8.dp)
                    .clip(RoundedCornerShape(4.dp))
                    .background(Color(0xCC000000))
                    .padding(horizontal = 6.dp, vertical = 2.dp),
            ) {
                Text(
                    text = "UPCOMING",
                    color = Color.White,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.SemiBold,
                )
            }
        } else if (video.durationText.isNotBlank()) {
            Box(
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .padding(8.dp)
                    .clip(RoundedCornerShape(4.dp))
                    .background(Color(0xCC000000))
                    .padding(horizontal = 5.dp, vertical = 2.dp),
            ) {
                Text(
                    text = video.durationText,
                    color = Color.White,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.SemiBold,
                )
            }
        }

        // Watched red progress bar along bottom edge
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
}

fun buildVideoSubtitle(video: AndroidVideoItem, includeChannel: Boolean = true): String {
    val parts = buildList {
        if (includeChannel && video.channel.isNotBlank()) add(video.channel)
        if (video.isUpcoming && video.upcomingText.isNotBlank()) {
            add(video.upcomingText)
        } else {
            if (video.viewsText.isNotBlank()) add(video.viewsText)
            if (video.publishedText.isNotBlank()) add(video.publishedText)
        }
    }
    return parts.joinToString(" · ")
}

/**
 * Full-bleed YouTube Android feed video card (Home & Subscriptions).
 */
@Composable
fun FullBleedVideoCard(
    video: AndroidVideoItem,
    onClick: () -> Unit,
    onChannelClick: (() -> Unit)? = null,
    onMoreClick: () -> Unit = {},
    modifier: Modifier = Modifier,
) {
    val colors = YtTheme.colors
    Column(
        modifier = modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(bottom = 16.dp),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(16f / 9f)
                .background(colors.surfaceVariant),
        ) {
            AsyncImage(
                model = video.thumbnailUrl,
                contentDescription = video.title,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
            VideoThumbnailOverlayBadges(video = video)
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 12.dp, end = 4.dp, top = 11.dp),
            verticalAlignment = Alignment.Top,
        ) {
            Box(
                modifier = Modifier
                    .padding(top = 2.dp)
                    .width(38.dp)
                    .height(if (video.isLive) 43.dp else 36.dp),
            ) {
                ChannelAvatar(
                    url = video.channelAvatarUrl,
                    channelName = video.channel,
                    size = 36.dp,
                    onClick = if (video.channelId != null) onChannelClick else null,
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .then(
                            if (video.isLive) {
                                Modifier.border(1.5.dp, colors.liveRed, CircleShape)
                            } else {
                                Modifier
                            },
                        ),
                )
                if (video.isLive) {
                    Box(
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .clip(RoundedCornerShape(3.dp))
                            .background(colors.liveRed)
                            .padding(horizontal = 4.dp, vertical = 0.5.dp),
                    ) {
                        Text(
                            text = "LIVE",
                            color = Color.White,
                            fontSize = 7.sp,
                            fontWeight = FontWeight.ExtraBold,
                            lineHeight = 9.sp,
                        )
                    }
                }
            }
            Spacer(modifier = Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = video.title,
                    color = colors.textPrimary,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Medium,
                    lineHeight = 20.sp,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                Spacer(modifier = Modifier.height(3.dp))
                Text(
                    text = buildVideoSubtitle(video, includeChannel = true),
                    color = colors.textSecondary,
                    fontSize = 12.sp,
                    lineHeight = 16.sp,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                if (video.isMembersOnly) {
                    Spacer(modifier = Modifier.height(4.dp))
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(4.dp))
                            .background(colors.membersGreen.copy(alpha = 0.18f))
                            .padding(horizontal = 6.dp, vertical = 2.dp),
                    ) {
                        Text(
                            text = "Members only",
                            color = colors.membersGreen,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
            }
            IconButton(
                onClick = onMoreClick,
                modifier = Modifier.size(36.dp),
            ) {
                Icon(
                    imageVector = Icons.Filled.MoreVert,
                    contentDescription = "More options",
                    tint = colors.textPrimary,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
    }
}

/**
 * Compact horizontal row video card (Channel videos, Related Up Next, compact lists).
 */
@Composable
fun CompactVideoCard(
    video: AndroidVideoItem,
    onClick: () -> Unit,
    onMoreClick: () -> Unit = {},
    showChannel: Boolean = true,
    modifier: Modifier = Modifier,
) {
    val colors = YtTheme.colors
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(start = 12.dp, end = 4.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Box(
            modifier = Modifier
                .width(160.dp)
                .aspectRatio(16f / 9f)
                .clip(RoundedCornerShape(8.dp))
                .background(colors.surfaceVariant),
        ) {
            AsyncImage(
                model = video.thumbnailUrl,
                contentDescription = video.title,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
            VideoThumbnailOverlayBadges(video = video)
        }
        Spacer(modifier = Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = video.title,
                color = colors.textPrimary,
                fontSize = 14.sp,
                fontWeight = FontWeight.Medium,
                lineHeight = 19.sp,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(modifier = Modifier.height(4.dp))
            if (showChannel && video.channel.isNotBlank()) {
                Text(
                    text = video.channel,
                    color = colors.textSecondary,
                    fontSize = 12.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            val meta = buildVideoSubtitle(video, includeChannel = false)
            if (meta.isNotBlank()) {
                Text(
                    text = meta,
                    color = colors.textSecondary,
                    fontSize = 12.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        IconButton(
            onClick = onMoreClick,
            modifier = Modifier.size(32.dp),
        ) {
            Icon(
                imageVector = Icons.Filled.MoreVert,
                contentDescription = "More options",
                tint = colors.textPrimary,
                modifier = Modifier.size(18.dp),
            )
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun VideoOptionsBottomSheet(
    video: AndroidVideoItem,
    onDismiss: () -> Unit,
    onPlayNext: () -> Unit,
    onAddToQueue: () -> Unit = {},
    onOpenPlaylist: (() -> Unit)? = null,
    onPlayPlaylist: (() -> Unit)? = null,
    onAddPlaylistToQueue: ((Boolean) -> Unit)? = null,
    onStartMix: (() -> Unit)? = null,
    onSaveToWatchLater: () -> Unit,
    onSaveToPlaylist: () -> Unit,
    onGoToChannel: (() -> Unit)?,
    onNotInterested: (() -> Unit)? = null,
    onDontRecommendChannel: (() -> Unit)? = null,
    onShare: () -> Unit,
    onCopyLink: () -> Unit,
) {
    val colors = YtTheme.colors
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val isMix = !video.mixPlaylistId.isNullOrBlank()
    val isPlaylist = !isMix && !video.playlistBrowseId.isNullOrBlank()
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = colors.surfaceElevated,
        contentColor = colors.textPrimary,
        shape = RoundedCornerShape(topStart = 16.dp, topEnd = 16.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(bottom = 24.dp),
        ) {
            Text(
                text = video.title,
                color = colors.textSecondary,
                fontSize = 13.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp),
            )
            when {
                isMix && onStartMix != null -> {
                    SheetActionRow(
                        icon = Icons.AutoMirrored.Outlined.PlaylistPlay,
                        label = "Start Radio / Mix",
                        onClick = {
                            onStartMix()
                            onDismiss()
                        },
                    )
                }
                isPlaylist -> {
                    if (onOpenPlaylist != null) {
                        SheetActionRow(
                            icon = Icons.AutoMirrored.Outlined.PlaylistPlay,
                            label = "Open playlist",
                            onClick = {
                                onOpenPlaylist()
                                onDismiss()
                            },
                        )
                    }
                    if (onPlayPlaylist != null) {
                        SheetActionRow(
                            icon = Icons.Outlined.QueuePlayNext,
                            label = "Play all",
                            onClick = {
                                onPlayPlaylist()
                                onDismiss()
                            },
                        )
                    }
                    if (onAddPlaylistToQueue != null) {
                        SheetActionRow(
                            icon = Icons.Outlined.QueuePlayNext,
                            label = "Play next in queue",
                            onClick = {
                                onAddPlaylistToQueue(true)
                                onDismiss()
                            },
                        )
                        SheetActionRow(
                            icon = Icons.AutoMirrored.Outlined.PlaylistAdd,
                            label = "Add playlist to queue",
                            onClick = {
                                onAddPlaylistToQueue(false)
                                onDismiss()
                            },
                        )
                    }
                }
                else -> {
                    SheetActionRow(
                        icon = Icons.Outlined.QueuePlayNext,
                        label = "Play next in queue",
                        onClick = {
                            onPlayNext()
                            onDismiss()
                        },
                    )
                    SheetActionRow(
                        icon = Icons.AutoMirrored.Outlined.PlaylistAdd,
                        label = "Add to queue",
                        onClick = {
                            onAddToQueue()
                            onDismiss()
                        },
                    )
                    SheetActionRow(
                        icon = Icons.Outlined.WatchLater,
                        label = "Save to Watch later",
                        onClick = {
                            onSaveToWatchLater()
                            onDismiss()
                        },
                    )
                    SheetActionRow(
                        icon = Icons.AutoMirrored.Outlined.PlaylistAdd,
                        label = "Save to playlist",
                        onClick = {
                            onDismiss()
                            onSaveToPlaylist()
                        },
                    )
                }
            }
            if (onGoToChannel != null) {
                val chLabel = if (video.channel.isNotBlank()) "Go to channel (${video.channel})" else "Go to channel"
                SheetActionRow(
                    icon = Icons.Outlined.AccountCircle,
                    label = chLabel,
                    onClick = {
                        onGoToChannel()
                        onDismiss()
                    },
                )
            }
            if (onNotInterested != null) {
                SheetActionRow(
                    icon = Icons.Outlined.Block,
                    label = "Not interested",
                    onClick = {
                        onNotInterested()
                        onDismiss()
                    },
                )
            }
            if (onDontRecommendChannel != null) {
                SheetActionRow(
                    icon = Icons.Outlined.RemoveCircleOutline,
                    label = "Don't recommend channel",
                    onClick = {
                        onDontRecommendChannel()
                        onDismiss()
                    },
                )
            }
            SheetActionRow(
                icon = Icons.Outlined.Share,
                label = "Share",
                onClick = {
                    onShare()
                    onDismiss()
                },
            )
            SheetActionRow(
                icon = Icons.Outlined.ContentCopy,
                label = "Copy link",
                onClick = {
                    onCopyLink()
                    onDismiss()
                },
            )
        }
    }
}

@Composable
private fun SheetActionRow(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit,
) {
    val colors = YtTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = colors.textPrimary,
            modifier = Modifier.size(22.dp),
        )
        Spacer(modifier = Modifier.width(18.dp))
        Text(
            text = label,
            color = colors.textPrimary,
            fontSize = 15.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
