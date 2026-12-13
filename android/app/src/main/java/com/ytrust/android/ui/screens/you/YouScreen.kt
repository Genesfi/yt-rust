package com.ytrust.android.ui.screens.you

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.PlaylistPlay
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.outlined.AccountCircle
import androidx.compose.material.icons.outlined.DarkMode
import androidx.compose.material.icons.outlined.DeleteOutline
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.Public
import androidx.compose.material.icons.outlined.SwitchAccount
import androidx.compose.material.icons.outlined.ThumbUp
import androidx.compose.material.icons.outlined.WatchLater
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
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
import com.ytrust.android.data.YtRepository
import com.ytrust.android.ui.components.ChannelAvatar
import com.ytrust.android.ui.components.CreatePlaylistDialog
import com.ytrust.android.ui.theme.YtTheme
import kotlinx.coroutines.async
import kotlinx.coroutines.launch
import uniffi.yt_core_ffi.AndroidAccountInfo
import uniffi.yt_core_ffi.AndroidPlaylistSummary
import uniffi.yt_core_ffi.AndroidVideoItem

@Composable
fun YouScreen(
    repository: YtRepository,
    themeMode: String,
    authRefreshTrigger: Int,
    onThemeModeChange: (String) -> Unit,
    onOpenSignIn: (chooseAccount: Boolean) -> Unit,
    onAuthChanged: () -> Unit,
    onVideoClick: (AndroidVideoItem) -> Unit,
    onOpenChannel: (String) -> Unit,
    onOpenHistory: () -> Unit,
    onOpenPlaylist: (String) -> Unit,
    bottomContentPadding: Dp = 0.dp,
    modifier: Modifier = Modifier,
) {
    val colors = YtTheme.colors
    val scope = rememberCoroutineScope()

    var isSignedIn by remember { mutableStateOf(false) }
    var accountInfo by remember { mutableStateOf<AndroidAccountInfo?>(null) }
    var historyItems by remember { mutableStateOf<List<AndroidVideoItem>>(emptyList()) }
    var playlists by remember { mutableStateOf<List<AndroidPlaylistSummary>>(emptyList()) }

    var currentRegion by remember { mutableStateOf(repository.getRegion()) }
    var showRegionDialog by remember { mutableStateOf(false) }
    var showCreatePlaylistDialog by remember { mutableStateOf(false) }
    var historyCleared by remember { mutableStateOf(false) }

    fun loadLibrary() {
        scope.launch {
            val signed = repository.isSignedIn()
            isSignedIn = signed
            if (!signed) {
                accountInfo = null
                historyItems = emptyList()
                playlists = emptyList()
                return@launch
            }
            val accDef = async { runCatching { repository.fetchAccountInfo() }.getOrNull() }
            val histDef = async { runCatching { repository.fetchHistory() }.getOrNull() }
            val plDef = async { runCatching { repository.fetchPlaylists() }.getOrDefault(emptyList()) }
            accountInfo = accDef.await()
            historyItems = histDef.await()?.items.orEmpty()
            playlists = plDef.await()
        }
    }

    LaunchedEffect(authRefreshTrigger) {
        loadLibrary()
    }

    LazyColumn(
        modifier = modifier
            .fillMaxSize()
            .background(colors.background),
        contentPadding = PaddingValues(bottom = bottomContentPadding + 24.dp),
    ) {
        // 1. Account Header (matches YouTube Android "You" tab)
        item(key = "you_header") {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 14.dp),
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
                            size = 64.dp,
                        )
                    } else {
                        Box(
                            modifier = Modifier
                                .size(64.dp)
                                .clip(CircleShape)
                                .background(colors.surfaceVariant),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = Icons.Outlined.AccountCircle,
                                contentDescription = null,
                                tint = colors.textPrimary,
                                modifier = Modifier.size(44.dp),
                            )
                        }
                    }
                    Spacer(modifier = Modifier.width(16.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = if (isSignedIn) (accountInfo?.name ?: "Google Account") else "Guest Mode",
                            color = colors.textPrimary,
                            fontSize = 20.sp,
                            fontWeight = FontWeight.Bold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Spacer(modifier = Modifier.height(2.dp))
                        Text(
                            text = if (isSignedIn) {
                                if (accountInfo?.channelId != null) "View channel >" else "Signed in with Google"
                            } else {
                                "Sign in to access History, Watch later & Playlists"
                            },
                            color = colors.textSecondary,
                            fontSize = 13.sp,
                        )
                    }
                }

                Spacer(modifier = Modifier.height(14.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (isSignedIn) {
                        Button(
                            onClick = { onOpenSignIn(true) },
                            shape = CircleShape,
                            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
                            colors = ButtonDefaults.buttonColors(
                                containerColor = colors.surfaceVariant,
                                contentColor = colors.textPrimary,
                            ),
                            modifier = Modifier.height(34.dp),
                        ) {
                            Icon(Icons.Outlined.SwitchAccount, null, modifier = Modifier.size(16.dp))
                            Spacer(modifier = Modifier.width(6.dp))
                            Text("Switch account", fontSize = 13.sp)
                        }
                        OutlinedButton(
                            onClick = {
                                scope.launch {
                                    repository.signOut()
                                    isSignedIn = false
                                    accountInfo = null
                                    historyItems = emptyList()
                                    playlists = emptyList()
                                    onAuthChanged()
                                }
                            },
                            shape = CircleShape,
                            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
                            modifier = Modifier.height(34.dp),
                        ) {
                            Text("Sign out", color = colors.ytRed, fontSize = 13.sp)
                        }
                    } else {
                        Button(
                            onClick = { onOpenSignIn(false) },
                            shape = CircleShape,
                            colors = ButtonDefaults.buttonColors(
                                containerColor = colors.linkBlue,
                                contentColor = Color.Black,
                            ),
                            modifier = Modifier.height(36.dp),
                        ) {
                            Text("Sign in with Google", fontWeight = FontWeight.SemiBold)
                        }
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
                    onActionClick = onOpenHistory,
                )
                if (historyItems.isNotEmpty()) {
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 6.dp),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        items(historyItems.take(15), key = { "yh_${it.id}" }) { vid ->
                            HorizontalMiniVideoCard(
                                video = vid,
                                onClick = { onVideoClick(vid) },
                            )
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

            // 3. Playlists Horizontal Strip (Watch Later, Liked Videos, User Playlists)
            item(key = "you_playlists_section") {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 16.dp, end = 12.dp, top = 8.dp, bottom = 4.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Playlists",
                        color = colors.textPrimary,
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    IconButton(onClick = { showCreatePlaylistDialog = true }) {
                        Icon(Icons.Filled.Add, "New playlist", tint = colors.textPrimary)
                    }
                }

                LazyRow(
                    contentPadding = PaddingValues(horizontal = 16.dp, vertical = 6.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    item(key = "pl_wl") {
                        SpecialPlaylistCard(
                            title = "Watch later",
                            subtitle = "Private",
                            icon = Icons.Outlined.WatchLater,
                            onClick = { onOpenPlaylist("VLWL") },
                        )
                    }
                    item(key = "pl_ll") {
                        SpecialPlaylistCard(
                            title = "Liked videos",
                            subtitle = "Private",
                            icon = Icons.Outlined.ThumbUp,
                            onClick = { onOpenPlaylist("VLLL") },
                        )
                    }
                    items(playlists, key = { "ypl_${it.browseId}" }) { pl ->
                        PlaylistThumbCard(
                            playlist = pl,
                            onClick = { onOpenPlaylist(pl.browseId) },
                        )
                    }
                }
                Spacer(modifier = Modifier.height(12.dp))
            }
        }

        item(key = "divider_settings") {
            HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
        }

        // 4. Settings & App Preferences
        item(key = "settings_list") {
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
                icon = Icons.Outlined.Public,
                title = "Content location",
                subtitle = currentRegion,
                onClick = { showRegionDialog = true },
            )

            SettingsRow(
                icon = Icons.Outlined.DeleteOutline,
                title = "Clear local search history",
                subtitle = if (historyCleared) "Search history cleared" else "Remove saved search queries on this device",
                onClick = {
                    repository.clearSearchHistory()
                    historyCleared = true
                },
            )

            HorizontalDivider(thickness = 0.5.dp, color = colors.divider)

            SettingsRow(
                icon = Icons.Outlined.Info,
                title = "About YT-Rust Android",
                subtitle = "v0.3.5 · Rust yt-core (UniFFI) + Jetpack Compose + Media3 ExoPlayer",
                onClick = {},
            )
        }
    }

    if (showCreatePlaylistDialog) {
        CreatePlaylistDialog(
            onDismiss = { showCreatePlaylistDialog = false },
            onCreate = { title, privacy ->
                showCreatePlaylistDialog = false
                scope.launch {
                    runCatching { repository.createPlaylist(title, null, privacy, emptyList()) }
                    loadLibrary()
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
}

@Composable
private fun SectionHeaderRow(
    title: String,
    actionLabel: String,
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
        Text(
            text = title,
            color = colors.textPrimary,
            fontSize = 18.sp,
            fontWeight = FontWeight.Bold,
        )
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
) {
    val colors = YtTheme.colors
    Column(
        modifier = Modifier
            .width(152.dp)
            .clickable(onClick = onClick),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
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
            if (video.durationText.isNotBlank()) {
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(5.dp)
                        .clip(RoundedCornerShape(4.dp))
                        .background(Color(0xCC000000))
                        .padding(horizontal = 4.dp, vertical = 1.dp),
                ) {
                    Text(video.durationText, color = Color.White, fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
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
        Text(
            text = video.title,
            color = colors.textPrimary,
            fontSize = 13.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            lineHeight = 17.sp,
        )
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
private fun SpecialPlaylistCard(
    title: String,
    subtitle: String,
    icon: ImageVector,
    onClick: () -> Unit,
) {
    val colors = YtTheme.colors
    Column(
        modifier = Modifier
            .width(152.dp)
            .clickable(onClick = onClick),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(16f / 9f)
                .clip(RoundedCornerShape(8.dp))
                .background(colors.surfaceVariant),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = icon,
                contentDescription = title,
                tint = colors.textPrimary,
                modifier = Modifier.size(30.dp),
            )
        }
        Spacer(modifier = Modifier.height(6.dp))
        Text(
            text = title,
            color = colors.textPrimary,
            fontSize = 13.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Text(text = subtitle, color = colors.textSecondary, fontSize = 11.sp)
    }
}

@Composable
private fun PlaylistThumbCard(
    playlist: AndroidPlaylistSummary,
    onClick: () -> Unit,
) {
    val colors = YtTheme.colors
    Column(
        modifier = Modifier
            .width(152.dp)
            .clickable(onClick = onClick),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(16f / 9f)
                .clip(RoundedCornerShape(8.dp))
                .background(colors.surfaceVariant),
        ) {
            if (!playlist.thumbnailUrl.isNullOrBlank()) {
                AsyncImage(
                    model = playlist.thumbnailUrl,
                    contentDescription = playlist.title,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize(),
                )
            } else {
                Icon(
                    imageVector = Icons.AutoMirrored.Outlined.PlaylistPlay,
                    contentDescription = null,
                    tint = colors.textSecondary,
                    modifier = Modifier
                        .align(Alignment.Center)
                        .size(32.dp),
                )
            }
            if (playlist.videoCountText.isNotBlank()) {
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(5.dp)
                        .clip(RoundedCornerShape(4.dp))
                        .background(Color(0xCC000000))
                        .padding(horizontal = 5.dp, vertical = 2.dp),
                ) {
                    Text(
                        text = playlist.videoCountText,
                        color = Color.White,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }
        }
        Spacer(modifier = Modifier.height(6.dp))
        Text(
            text = playlist.title,
            color = colors.textPrimary,
            fontSize = 13.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (playlist.subtitle.isNotBlank()) {
            Text(
                text = playlist.subtitle,
                color = colors.textSecondary,
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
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
