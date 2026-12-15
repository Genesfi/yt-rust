package com.ytrust.android.ui.screens.library

import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.outlined.PlaylistAdd
import androidx.compose.material.icons.automirrored.outlined.PlaylistPlay
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.DeleteOutline
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Shuffle
import androidx.compose.material.icons.outlined.ContentCopy
import androidx.compose.material.icons.outlined.QueuePlayNext
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.ThumbUp
import androidx.compose.material.icons.outlined.WatchLater
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import com.ytrust.android.data.YtRepository
import com.ytrust.android.ui.components.CreatePlaylistDialog
import com.ytrust.android.ui.components.SimpleChip
import com.ytrust.android.ui.components.YouTubeFilterChipRow
import com.ytrust.android.ui.theme.YtTheme
import kotlinx.coroutines.launch
import uniffi.yt_core_ffi.AndroidPlaylistSummary

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PlaylistsScreen(
    repository: YtRepository,
    onBack: () -> Unit,
    onOpenPlaylist: (String) -> Unit,
    onPlayPlaylist: (browseId: String, shuffle: Boolean) -> Unit = { bid, _ -> onOpenPlaylist(bid) },
    onQueuePlaylist: (browseId: String, playNext: Boolean) -> Unit = { _, _ -> },
    onSharePlaylist: (String, String) -> Unit = { _, _ -> },
    onCopyUrl: (String) -> Unit = {},
    bottomContentPadding: Dp = 0.dp,
) {
    val context = LocalContext.current
    val colors = YtTheme.colors
    val scope = rememberCoroutineScope()
    var playlists by remember { mutableStateOf<List<AndroidPlaylistSummary>>(emptyList()) }
    var isLoading by remember { mutableStateOf(true) }
    var selectedChip by remember { mutableIntStateOf(0) } // 0=All, 1=My playlists, 2=System
    var searchOpen by remember { mutableStateOf(false) }
    var searchQuery by remember { mutableStateOf("") }
    var showCreateDialog by remember { mutableStateOf(false) }
    var sheetPlaylist by remember { mutableStateOf<Pair<String, String>?>(null) } // browseId to title
    var deleteConfirmId by remember { mutableStateOf<Pair<String, String>?>(null) }

    fun reload() {
        scope.launch {
            isLoading = true
            playlists = runCatching { repository.fetchPlaylists() }.getOrDefault(emptyList())
            isLoading = false
        }
    }

    LaunchedEffect(Unit) { reload() }

    BackHandler(enabled = searchOpen) {
        searchOpen = false
        searchQuery = ""
    }

    val filtered = remember(playlists, searchQuery) {
        val q = searchQuery.trim()
        if (q.isEmpty()) playlists
        else playlists.filter {
            it.title.contains(q, ignoreCase = true) || it.subtitle.contains(q, ignoreCase = true)
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(colors.background)
            .statusBarsPadding(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(52.dp)
                .padding(horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = {
                if (searchOpen) {
                    searchOpen = false
                    searchQuery = ""
                } else {
                    onBack()
                }
            }) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back", tint = colors.textPrimary)
            }
            if (searchOpen) {
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .height(36.dp)
                        .clip(RoundedCornerShape(18.dp))
                        .background(colors.surfaceVariant)
                        .padding(horizontal = 14.dp),
                    contentAlignment = Alignment.CenterStart,
                ) {
                    BasicTextField(
                        value = searchQuery,
                        onValueChange = { searchQuery = it },
                        singleLine = true,
                        textStyle = TextStyle(color = colors.textPrimary, fontSize = 14.sp),
                        cursorBrush = SolidColor(colors.textPrimary),
                        modifier = Modifier.fillMaxWidth(),
                        decorationBox = { inner ->
                            if (searchQuery.isEmpty()) {
                                Text("Filter playlists...", color = colors.textSecondary, fontSize = 14.sp)
                            }
                            inner()
                        },
                    )
                }
                IconButton(onClick = {
                    if (searchQuery.isNotEmpty()) searchQuery = "" else searchOpen = false
                }) {
                    Icon(Icons.Filled.Close, "Clear search", tint = colors.textPrimary)
                }
            } else {
                Text(
                    text = "Playlists",
                    color = colors.textPrimary,
                    fontSize = 19.sp,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.weight(1f),
                )
                IconButton(onClick = { searchOpen = true }) {
                    Icon(Icons.Filled.Search, "Search playlists", tint = colors.textPrimary)
                }
                IconButton(onClick = { showCreateDialog = true }) {
                    Icon(Icons.Filled.Add, "New playlist", tint = colors.textPrimary)
                }
            }
        }

        YouTubeFilterChipRow(
            chips = listOf("All", "My playlists", "Watch later & Liked").mapIndexed { idx, label ->
                SimpleChip(label, idx == selectedChip)
            },
            onChipClick = { selectedChip = it },
            modifier = Modifier.padding(bottom = 4.dp),
        )

        if (isLoading && playlists.isEmpty()) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator(color = colors.textPrimary, strokeWidth = 2.5.dp)
            }
        } else {
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(top = 4.dp, bottom = bottomContentPadding + 20.dp),
            ) {
                if (selectedChip == 0 || selectedChip == 2) {
                    if (searchQuery.isBlank() || "Watch later".contains(searchQuery, ignoreCase = true)) {
                        item(key = "sys_wl") {
                            StackedPlaylistRow(
                                title = "Watch later",
                                subtitle = "Private",
                                thumbnailUrl = null,
                                videoCountText = "",
                                fallbackIcon = Icons.Outlined.WatchLater,
                                onClick = { onOpenPlaylist("VLWL") },
                                onMoreClick = { sheetPlaylist = "VLWL" to "Watch later" },
                            )
                        }
                    }
                    if (searchQuery.isBlank() || "Liked videos".contains(searchQuery, ignoreCase = true)) {
                        item(key = "sys_ll") {
                            StackedPlaylistRow(
                                title = "Liked videos",
                                subtitle = "Private",
                                thumbnailUrl = null,
                                videoCountText = "",
                                fallbackIcon = Icons.Outlined.ThumbUp,
                                onClick = { onOpenPlaylist("VLLL") },
                                onMoreClick = { sheetPlaylist = "VLLL" to "Liked videos" },
                            )
                        }
                    }
                }
                if (selectedChip == 0 || selectedChip == 1) {
                    if (filtered.isEmpty() && selectedChip == 1) {
                        item(key = "empty_pl") {
                            Text(
                                text = if (searchQuery.isNotBlank()) "No playlists matching \"$searchQuery\"" else "No playlists found",
                                color = colors.textSecondary,
                                fontSize = 14.sp,
                                modifier = Modifier.padding(horizontal = 16.dp, vertical = 24.dp),
                            )
                        }
                    } else {
                        items(filtered, key = { "pl_${it.browseId}" }) { pl ->
                            StackedPlaylistRow(
                                title = pl.title,
                                subtitle = pl.subtitle.ifBlank { pl.updatedText }.ifBlank { "Playlist" },
                                thumbnailUrl = pl.thumbnailUrl,
                                videoCountText = pl.videoCountText,
                                fallbackIcon = Icons.AutoMirrored.Outlined.PlaylistPlay,
                                onClick = { onOpenPlaylist(pl.browseId) },
                                onMoreClick = { sheetPlaylist = pl.browseId to pl.title },
                            )
                        }
                    }
                }
            }
        }
    }

    if (showCreateDialog) {
        CreatePlaylistDialog(
            onDismiss = { showCreateDialog = false },
            onCreate = { title, privacy ->
                showCreateDialog = false
                scope.launch {
                    try {
                        repository.createPlaylist(title, null, privacy, emptyList())
                        Toast.makeText(context, "Created \"$title\"", Toast.LENGTH_SHORT).show()
                        reload()
                    } catch (e: Exception) {
                        Toast.makeText(
                            context,
                            e.message ?: "Failed to create playlist",
                            Toast.LENGTH_SHORT,
                        ).show()
                    }
                }
            },
        )
    }

    sheetPlaylist?.let { (plBrowseId, plTitle) ->
        val plUrl = "https://www.youtube.com/playlist?list=${plBrowseId.removePrefix("VL")}"
        val canDelete = plBrowseId != "VLWL" && plBrowseId != "VLLL"
        ModalBottomSheet(
            onDismissRequest = { sheetPlaylist = null },
            sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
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
                    text = plTitle,
                    color = colors.textSecondary,
                    fontSize = 13.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp),
                )
                PlaylistSheetRow(Icons.Filled.PlayArrow, "Play all") {
                    sheetPlaylist = null
                    onPlayPlaylist(plBrowseId, false)
                }
                PlaylistSheetRow(Icons.Filled.Shuffle, "Shuffle") {
                    sheetPlaylist = null
                    onPlayPlaylist(plBrowseId, true)
                }
                PlaylistSheetRow(Icons.Outlined.QueuePlayNext, "Play next in queue") {
                    sheetPlaylist = null
                    onQueuePlaylist(plBrowseId, true)
                }
                PlaylistSheetRow(Icons.AutoMirrored.Outlined.PlaylistAdd, "Add to queue") {
                    sheetPlaylist = null
                    onQueuePlaylist(plBrowseId, false)
                }
                PlaylistSheetRow(Icons.AutoMirrored.Outlined.PlaylistPlay, "Open playlist") {
                    sheetPlaylist = null
                    onOpenPlaylist(plBrowseId)
                }
                PlaylistSheetRow(Icons.Outlined.Share, "Share") {
                    sheetPlaylist = null
                    onSharePlaylist(plTitle, plUrl)
                }
                PlaylistSheetRow(Icons.Outlined.ContentCopy, "Copy link") {
                    sheetPlaylist = null
                    onCopyUrl(plUrl)
                }
                if (canDelete) {
                    PlaylistSheetRow(Icons.Filled.DeleteOutline, "Delete playlist") {
                        sheetPlaylist = null
                        deleteConfirmId = plBrowseId to plTitle
                    }
                }
            }
        }
    }

    deleteConfirmId?.let { (plBrowseId, plTitle) ->
        AlertDialog(
            onDismissRequest = { deleteConfirmId = null },
            containerColor = colors.surfaceElevated,
            title = { Text("Delete playlist?", color = colors.textPrimary) },
            text = { Text("Delete \"$plTitle\" permanently?", color = colors.textSecondary) },
            confirmButton = {
                TextButton(
                    onClick = {
                        deleteConfirmId = null
                        scope.launch {
                            try {
                                repository.deletePlaylist(plBrowseId)
                                Toast.makeText(context, "Deleted \"$plTitle\"", Toast.LENGTH_SHORT).show()
                                reload()
                            } catch (e: Exception) {
                                Toast.makeText(
                                    context,
                                    e.message ?: "Failed to delete playlist",
                                    Toast.LENGTH_SHORT,
                                ).show()
                            }
                        }
                    },
                ) { Text("Delete", color = colors.ytRed) }
            },
            dismissButton = {
                TextButton(onClick = { deleteConfirmId = null }) {
                    Text("Cancel", color = colors.textSecondary)
                }
            },
        )
    }
}

@Composable
private fun PlaylistSheetRow(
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
        Icon(icon, contentDescription = null, tint = colors.textPrimary, modifier = Modifier.size(22.dp))
        Spacer(modifier = Modifier.width(16.dp))
        Text(label, color = colors.textPrimary, fontSize = 15.sp)
    }
}

@Composable
fun StackedPlaylistRow(
    title: String,
    subtitle: String,
    thumbnailUrl: String?,
    videoCountText: String,
    fallbackIcon: ImageVector,
    onClick: () -> Unit,
    onMoreClick: (() -> Unit)? = null,
) {
    val colors = YtTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .width(128.dp)
                .height(78.dp),
        ) {
            Box(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .fillMaxWidth(0.86f)
                    .height(10.dp)
                    .clip(RoundedCornerShape(topStart = 6.dp, topEnd = 6.dp))
                    .background(colors.textSecondary.copy(alpha = 0.28f)),
            )
            Box(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .fillMaxWidth()
                    .height(72.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(colors.surfaceVariant),
                contentAlignment = Alignment.Center,
            ) {
                if (!thumbnailUrl.isNullOrBlank()) {
                    AsyncImage(
                        model = thumbnailUrl,
                        contentDescription = title,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier.fillMaxSize(),
                    )
                } else {
                    Icon(
                        imageVector = fallbackIcon,
                        contentDescription = title,
                        tint = colors.textPrimary,
                        modifier = Modifier.size(28.dp),
                    )
                }
                if (videoCountText.isNotBlank()) {
                    Box(
                        modifier = Modifier
                            .align(Alignment.BottomEnd)
                            .padding(5.dp)
                            .clip(RoundedCornerShape(4.dp))
                            .background(Color(0xCC000000))
                            .padding(horizontal = 5.dp, vertical = 2.dp),
                    ) {
                        Text(
                            text = videoCountText,
                            color = Color.White,
                            fontSize = 10.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
            }
        }
        Spacer(modifier = Modifier.width(14.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                color = colors.textPrimary,
                fontSize = 15.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(modifier = Modifier.height(3.dp))
            Text(
                text = subtitle,
                color = colors.textSecondary,
                fontSize = 12.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        if (onMoreClick != null) {
            IconButton(onClick = onMoreClick) {
                Icon(
                    imageVector = Icons.Filled.MoreVert,
                    contentDescription = "Playlist options",
                    tint = colors.textSecondary,
                    modifier = Modifier.size(20.dp),
                )
            }
        } else {
            Icon(
                imageVector = Icons.Filled.MoreVert,
                contentDescription = null,
                tint = colors.textSecondary,
                modifier = Modifier.size(18.dp),
            )
        }
    }
}
