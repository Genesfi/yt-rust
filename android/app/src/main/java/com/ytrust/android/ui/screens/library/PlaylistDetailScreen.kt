package com.ytrust.android.ui.screens.library

import androidx.compose.foundation.background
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
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.DeleteOutline
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Shuffle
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

@Composable
fun PlaylistDetailScreen(
    browseId: String,
    repository: YtRepository,
    onBack: () -> Unit,
    onPlayAll: (List<AndroidVideoItem>, Int) -> Unit,
    onMoreClick: (AndroidVideoItem) -> Unit,
    bottomContentPadding: Dp = 0.dp,
) {
    val colors = YtTheme.colors
    val scope = rememberCoroutineScope()
    val listState = rememberLazyListState()

    var page by remember { mutableStateOf<AndroidPlaylistPage?>(null) }
    var items by remember { mutableStateOf<List<AndroidVideoItem>>(emptyList()) }
    var continuation by remember { mutableStateOf<String?>(null) }
    var isLoading by remember { mutableStateOf(true) }
    var isLoadingMore by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var showDeleteConfirm by remember { mutableStateOf(false) }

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
                        val infoLine = listOf(
                            meta.ownerName,
                            "${items.size} videos",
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
                                enabled = items.isNotEmpty(),
                                onClick = { onPlayAll(items, 0) },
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
                                enabled = items.isNotEmpty(),
                                onClick = { onPlayAll(items.shuffled(), 0) },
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
                itemsIndexed(items, key = { idx, v -> "pv_${idx}_${v.id}" }) { idx, video ->
                    CompactVideoCard(
                        video = video,
                        onClick = { onPlayAll(items, idx) },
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
                            runCatching { repository.deletePlaylist(browseId) }
                            onBack()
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
