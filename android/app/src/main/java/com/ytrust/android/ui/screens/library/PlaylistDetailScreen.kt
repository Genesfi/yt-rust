package com.ytrust.android.ui.screens.library

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import android.widget.Toast
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.outlined.PlaylistAdd
import androidx.compose.material.icons.filled.ArrowDownward
import androidx.compose.material.icons.filled.ArrowUpward
import androidx.compose.material.icons.filled.DeleteOutline
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Shuffle
import androidx.compose.material.icons.outlined.QueuePlayNext
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import com.ytrust.android.data.YtRepository
import com.ytrust.android.ui.components.CompactShimmerList
import com.ytrust.android.ui.components.CompactVideoCard
import com.ytrust.android.ui.theme.YtTheme
import kotlinx.coroutines.launch
import uniffi.yt_core_ffi.AndroidPlaylistPage
import uniffi.yt_core_ffi.AndroidVideoItem

private enum class PlaylistSortMode(val label: String) {
    MANUAL("Manual"),
    DATE_ADDED("Date added"),
    NAME("Title"),
    POPULAR("Popular"),
}

private fun parseCompactViews(views: String): Long {
    val s = views.trim().uppercase()
    val numToken = s.split(Regex("\\s+")).firstOrNull { w -> w.any { it.isDigit() } } ?: return 0L
    val mult = when {
        numToken.endsWith("B") || numToken.endsWith("M") && s.contains("MIL") -> 1_000_000_000.0
        numToken.endsWith("M") || numToken.endsWith("JT") -> 1_000_000.0
        numToken.endsWith("K") || numToken.endsWith("RB") -> 1_000.0
        else -> 1.0
    }
    val cleaned = numToken.replace(",", ".").filter { it.isDigit() || it == '.' }
    val base = cleaned.toDoubleOrNull() ?: return 0L
    return (base * mult).toLong().coerceAtLeast(0L)
}

private fun sortPlaylistItems(
    items: List<AndroidVideoItem>,
    mode: PlaylistSortMode,
    desc: Boolean,
): List<AndroidVideoItem> {
    if (items.size <= 1) return items
    return when (mode) {
        PlaylistSortMode.MANUAL -> if (desc) items.asReversed() else items
        PlaylistSortMode.DATE_ADDED -> if (!desc) items.asReversed() else items
        PlaylistSortMode.NAME -> {
            val sorted = items.sortedBy { it.title.lowercase() }
            if (desc) sorted.asReversed() else sorted
        }
        PlaylistSortMode.POPULAR -> {
            val sorted = if (desc) {
                items.sortedBy { parseCompactViews(it.viewsText) }
            } else {
                items.sortedByDescending { parseCompactViews(it.viewsText) }
            }
            sorted
        }
    }
}

@Composable
fun PlaylistDetailScreen(
    browseId: String,
    repository: YtRepository,
    onBack: () -> Unit,
    onPlayAll: (List<AndroidVideoItem>, Int, String?) -> Unit,
    onAddPlaylistToQueue: (String, List<AndroidVideoItem>, String?, Boolean) -> Unit = { _, _, _, _ -> },
    onOpenChannel: (String) -> Unit = {},
    onMoreClick: (AndroidVideoItem) -> Unit,
    bottomContentPadding: Dp = 0.dp,
) {
    val context = LocalContext.current
    val colors = YtTheme.colors
    val scope = rememberCoroutineScope()
    val listState = rememberLazyListState()

    var page by remember { mutableStateOf<AndroidPlaylistPage?>(null) }
    var items by remember { mutableStateOf<List<AndroidVideoItem>>(emptyList()) }
    var continuation by remember { mutableStateOf<String?>(null) }
    var isLoading by remember { mutableStateOf(true) }
    var isLoadingMore by remember { mutableStateOf(false) }
    var isLoadingAllForSort by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var showDeleteConfirm by remember { mutableStateOf(false) }
    var sortMode by remember { mutableStateOf(PlaylistSortMode.MANUAL) }
    var sortDesc by remember { mutableStateOf(false) }

    val displayedItems = remember(items, sortMode, sortDesc) {
        sortPlaylistItems(items, sortMode, sortDesc)
    }
    val effectiveContinuation = if (sortMode == PlaylistSortMode.MANUAL && !sortDesc) continuation else null

    fun load() {
        scope.launch {
            isLoading = true
            error = null
            try {
                val res = repository.fetchPlaylist(browseId)
                page = res
                items = res.items
                continuation = res.continuation
            } catch (e: Exception) {
                error = e.message ?: "Failed to load playlist"
            } finally {
                isLoading = false
            }
        }
    }

    fun loadMore() {
        val tok = continuation ?: return
        if (isLoadingMore || isLoading) return
        scope.launch {
            isLoadingMore = true
            try {
                val res = repository.fetchPlaylist(browseId, continuation = tok)
                val seen = items.mapTo(HashSet()) { it.id }
                items = items + res.items.filter { seen.add(it.id) }
                continuation = res.continuation
            } catch (_: Exception) {
            } finally {
                isLoadingMore = false
            }
        }
    }

    fun loadAllPages() {
        val startTok = continuation ?: return
        if (isLoadingAllForSort || isLoading) return
        scope.launch {
            isLoadingAllForSort = true
            var nextTok: String? = startTok
            val seen = items.mapTo(HashSet()) { it.id }
            var current = items.toMutableList()
            var steps = 0
            try {
                while (nextTok != null && steps < 15) {
                    steps++
                    val res = repository.fetchPlaylist(browseId, continuation = nextTok)
                    val fresh = res.items.filter { seen.add(it.id) }
                    current.addAll(fresh)
                    items = current.toList()
                    continuation = res.continuation
                    nextTok = if (fresh.isEmpty()) null else res.continuation
                }
            } catch (_: Exception) {
            } finally {
                isLoadingAllForSort = false
            }
        }
    }

    LaunchedEffect(browseId) { load() }

    val shouldLoadMore by remember {
        derivedStateOf {
            val layout = listState.layoutInfo
            val last = layout.visibleItemsInfo.lastOrNull()?.index ?: 0
            layout.totalItemsCount > 0 && last >= layout.totalItemsCount - 4
        }
    }
    LaunchedEffect(shouldLoadMore, continuation) {
        if (shouldLoadMore && continuation != null && !isLoadingMore) {
            loadMore()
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
                .height(54.dp)
                .padding(horizontal = 4.dp),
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
                text = page?.title ?: "Playlist",
                color = colors.textPrimary,
                fontSize = 18.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            if (page?.isEditable == true && browseId != "VLWL" && browseId != "VLLL") {
                IconButton(onClick = { showDeleteConfirm = true }) {
                    Icon(
                        imageVector = Icons.Filled.DeleteOutline,
                        contentDescription = "Delete playlist",
                        tint = colors.textPrimary,
                    )
                }
            }
        }

        if (isLoading && page == null) {
            CompactShimmerList(count = 6)
            return@Column
        }

        LazyColumn(
            state = listState,
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(bottom = bottomContentPadding + 16.dp),
        ) {
            val meta = page
            if (meta != null) {
                item(key = "pl_header") {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(
                                Brush.verticalGradient(
                                    listOf(colors.surfaceElevated, colors.background),
                                ),
                            )
                            .padding(horizontal = 16.dp, vertical = 12.dp),
                    ) {
                        val coverUrl = meta.coverThumbnailUrl ?: items.firstOrNull()?.thumbnailUrl
                        if (!coverUrl.isNullOrBlank()) {
                            AsyncImage(
                                model = coverUrl,
                                contentDescription = meta.title,
                                contentScale = ContentScale.Crop,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .aspectRatio(16f / 9f)
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(colors.surfaceVariant),
                            )
                            Spacer(modifier = Modifier.height(14.dp))
                        }

                        Text(
                            text = meta.title,
                            color = colors.textPrimary,
                            fontSize = 22.sp,
                            fontWeight = FontWeight.ExtraBold,
                        )
                        Spacer(modifier = Modifier.height(4.dp))
                        val ownerCid = meta.ownerChannelId
                        if (meta.ownerName.isNotBlank()) {
                            Text(
                                text = meta.ownerName,
                                color = if (ownerCid != null) colors.linkBlue else colors.textSecondary,
                                fontSize = 13.sp,
                                fontWeight = if (ownerCid != null) FontWeight.Medium else FontWeight.Normal,
                                modifier = if (ownerCid != null) {
                                    Modifier.clickable { onOpenChannel(ownerCid) }
                                } else {
                                    Modifier
                                },
                            )
                        }
                        val infoLine = listOf(
                            "${items.size}${if (continuation != null) "+" else ""} videos",
                            meta.privacy.name.lowercase().replaceFirstChar { it.uppercase() },
                        ).filter { it.isNotBlank() }.joinToString(" · ")
                        Text(
                            text = infoLine,
                            color = colors.textSecondary,
                            fontSize = 13.sp,
                        )
                        if (meta.description.isNotBlank()) {
                            Spacer(modifier = Modifier.height(6.dp))
                            Text(
                                text = meta.description,
                                color = colors.textSecondary,
                                fontSize = 13.sp,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }

                        Spacer(modifier = Modifier.height(14.dp))
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Button(
                                enabled = displayedItems.isNotEmpty(),
                                onClick = { onPlayAll(displayedItems, 0, effectiveContinuation) },
                                shape = CircleShape,
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = colors.chipSelectedBg,
                                    contentColor = colors.chipSelectedText,
                                ),
                                modifier = Modifier
                                    .weight(1f)
                                    .height(40.dp),
                            ) {
                                Icon(Icons.Filled.PlayArrow, null, modifier = Modifier.size(18.dp))
                                Spacer(modifier = Modifier.width(6.dp))
                                Text("Play all", fontWeight = FontWeight.SemiBold)
                            }
                            Button(
                                enabled = displayedItems.isNotEmpty(),
                                onClick = { onPlayAll(displayedItems.shuffled(), 0, effectiveContinuation) },
                                shape = CircleShape,
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = colors.surfaceVariant,
                                    contentColor = colors.textPrimary,
                                ),
                                modifier = Modifier
                                    .weight(1f)
                                    .height(40.dp),
                            ) {
                                Icon(Icons.Filled.Shuffle, null, modifier = Modifier.size(18.dp))
                                Spacer(modifier = Modifier.width(6.dp))
                                Text("Shuffle", fontWeight = FontWeight.SemiBold)
                            }
                        }
                        Spacer(modifier = Modifier.height(8.dp))
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Button(
                                enabled = displayedItems.isNotEmpty(),
                                onClick = { onAddPlaylistToQueue(browseId, displayedItems, effectiveContinuation, true) },
                                shape = CircleShape,
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = colors.surfaceVariant,
                                    contentColor = colors.textPrimary,
                                ),
                                modifier = Modifier
                                    .weight(1f)
                                    .height(38.dp),
                            ) {
                                Icon(Icons.Outlined.QueuePlayNext, null, modifier = Modifier.size(17.dp))
                                Spacer(modifier = Modifier.width(6.dp))
                                Text("Play next", fontSize = 13.sp, fontWeight = FontWeight.Medium)
                            }
                            Button(
                                enabled = displayedItems.isNotEmpty(),
                                onClick = { onAddPlaylistToQueue(browseId, displayedItems, effectiveContinuation, false) },
                                shape = CircleShape,
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = colors.surfaceVariant,
                                    contentColor = colors.textPrimary,
                                ),
                                modifier = Modifier
                                    .weight(1f)
                                    .height(38.dp),
                            ) {
                                Icon(Icons.AutoMirrored.Outlined.PlaylistAdd, null, modifier = Modifier.size(17.dp))
                                Spacer(modifier = Modifier.width(6.dp))
                                Text("Add to queue", fontSize = 13.sp, fontWeight = FontWeight.Medium)
                            }
                        }
                        if (items.size > 1) {
                            Spacer(modifier = Modifier.height(10.dp))
                            LazyRow(
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                items(PlaylistSortMode.entries) { mode ->
                                    val active = sortMode == mode
                                    Row(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(8.dp))
                                            .background(if (active) colors.chipSelectedBg else colors.chipUnselectedBg)
                                            .clickable {
                                                if (sortMode == mode) {
                                                    sortDesc = !sortDesc
                                                } else {
                                                    sortMode = mode
                                                    sortDesc = false
                                                }
                                            }
                                            .padding(horizontal = 10.dp, vertical = 6.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                                    ) {
                                        Text(
                                            text = mode.label,
                                            color = if (active) colors.chipSelectedText else colors.chipUnselectedText,
                                            fontSize = 12.sp,
                                            fontWeight = FontWeight.Medium,
                                        )
                                        if (active) {
                                            Icon(
                                                imageVector = if (sortDesc) Icons.Filled.ArrowDownward else Icons.Filled.ArrowUpward,
                                                contentDescription = null,
                                                tint = colors.chipSelectedText,
                                                modifier = Modifier.size(13.dp),
                                            )
                                        }
                                    }
                                }
                                if (continuation != null && (sortMode != PlaylistSortMode.MANUAL || sortDesc)) {
                                    item(key = "pl_load_all") {
                                        Row(
                                            modifier = Modifier
                                                .clip(RoundedCornerShape(8.dp))
                                                .background(colors.linkBlue.copy(alpha = 0.2f))
                                                .clickable(enabled = !isLoadingAllForSort) { loadAllPages() }
                                                .padding(horizontal = 10.dp, vertical = 6.dp),
                                            verticalAlignment = Alignment.CenterVertically,
                                        ) {
                                            Text(
                                                text = if (isLoadingAllForSort) "Loading all..." else "Load all",
                                                color = colors.linkBlue,
                                                fontSize = 12.sp,
                                                fontWeight = FontWeight.Medium,
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
                    HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
                }
            }

            if (error != null && items.isEmpty()) {
                item(key = "pl_err") {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(32.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Text("Failed to load playlist", color = colors.textPrimary)
                        Text(error ?: "", color = colors.textSecondary, fontSize = 13.sp)
                        Button(onClick = { load() }) { Text("Retry") }
                    }
                }
            } else {
                itemsIndexed(displayedItems, key = { idx, v -> "pv_${idx}_${v.id}" }) { idx, video ->
                    CompactVideoCard(
                        video = video,
                        onClick = { onPlayAll(displayedItems, idx, effectiveContinuation) },
                        onMoreClick = { onMoreClick(video) },
                    )
                }
                if (isLoadingMore) {
                    item(key = "pl_more") {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(16.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            CircularProgressIndicator(
                                color = colors.textSecondary,
                                strokeWidth = 2.dp,
                                modifier = Modifier.size(24.dp),
                            )
                        }
                    }
                }
            }
        }
    }

    if (showDeleteConfirm) {
        AlertDialog(
            onDismissRequest = { showDeleteConfirm = false },
            containerColor = colors.surfaceElevated,
            title = { Text("Delete playlist?", color = colors.textPrimary) },
            text = { Text("This playlist will be permanently deleted.", color = colors.textSecondary) },
            confirmButton = {
                TextButton(
                    onClick = {
                        showDeleteConfirm = false
                        scope.launch {
                            try {
                                repository.deletePlaylist(browseId)
                                Toast.makeText(context, "Playlist deleted", Toast.LENGTH_SHORT).show()
                                onBack()
                            } catch (e: Exception) {
                                Toast.makeText(
                                    context,
                                    e.message ?: "Failed to delete playlist",
                                    Toast.LENGTH_SHORT,
                                ).show()
                            }
                        }
                    },
                ) {
                    Text("Delete", color = colors.ytRed)
                }
            },
            dismissButton = {
                TextButton(onClick = { showDeleteConfirm = false }) {
                    Text("Cancel", color = colors.textSecondary)
                }
            },
        )
    }
}
