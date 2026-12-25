package com.ytrust.android.ui.screens.library

import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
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
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.DeleteSweep
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.PauseCircleOutline
import androidx.compose.material.icons.filled.PlayCircleOutline
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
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
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ytrust.android.data.YtRepository
import com.ytrust.android.ui.components.CompactShimmerList
import com.ytrust.android.ui.components.CompactVideoCard
import com.ytrust.android.ui.theme.YtTheme
import kotlinx.coroutines.launch
import uniffi.yt_core_ffi.AndroidVideoItem

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HistoryScreen(
    repository: YtRepository,
    onBack: () -> Unit,
    onVideoClick: (AndroidVideoItem) -> Unit,
    onMoreClick: (AndroidVideoItem) -> Unit,
    bottomContentPadding: Dp = 0.dp,
) {
    val colors = YtTheme.colors
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val listState = rememberLazyListState()

    var items by remember { mutableStateOf<List<AndroidVideoItem>>(emptyList()) }
    var feedbackTokens by remember { mutableStateOf<Map<String, String>>(emptyMap()) }
    var continuation by remember { mutableStateOf<String?>(null) }
    var clearToken by remember { mutableStateOf<String?>(null) }
    var pauseToken by remember { mutableStateOf<String?>(null) }
    var isPaused by remember { mutableStateOf(false) }

    var isSearchMode by remember { mutableStateOf(false) }
    var searchQuery by remember { mutableStateOf("") }
    var isLoading by remember { mutableStateOf(true) }
    var isRefreshing by remember { mutableStateOf(false) }
    var isLoadingMore by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var showMenu by remember { mutableStateOf(false) }
    var showClearConfirm by remember { mutableStateOf(false) }

    fun load(query: String? = null, isRefresh: Boolean = false) {
        if (isRefresh && (isRefreshing || isLoading)) return
        scope.launch {
            if (isRefresh) {
                isRefreshing = true
            } else {
                isLoading = true
                error = null
            }
            try {
                val page = repository.fetchHistory(query = query?.takeIf { it.isNotBlank() })
                items = page.items.distinctBy { it.id }
                feedbackTokens = page.feedbackTokens
                continuation = page.continuation
                clearToken = page.clearToken
                pauseToken = page.pauseToken
                isPaused = page.isPaused
                error = null
            } catch (e: Exception) {
                val msg = e.message ?: "Failed to load Watch history"
                if (isRefresh && items.isNotEmpty()) {
                    Toast.makeText(context, msg, Toast.LENGTH_SHORT).show()
                } else {
                    error = msg
                }
            } finally {
                if (isRefresh) {
                    isRefreshing = false
                } else {
                    isLoading = false
                }
            }
        }
    }

    BackHandler(enabled = isSearchMode) {
        isSearchMode = false
        searchQuery = ""
        load()
    }

    fun loadMore() {
        val tok = continuation ?: return
        if (isLoadingMore || isLoading) return
        scope.launch {
            isLoadingMore = true
            try {
                val page = repository.fetchHistory(continuation = tok)
                val seen = items.mapTo(HashSet()) { it.id }
                items = items + page.items.filter { seen.add(it.id) }
                feedbackTokens = feedbackTokens + page.feedbackTokens
                continuation = page.continuation
            } catch (_: Exception) {
            } finally {
                isLoadingMore = false
            }
        }
    }

    LaunchedEffect(Unit) { load() }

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
            IconButton(
                onClick = {
                    if (isSearchMode) {
                        isSearchMode = false
                        searchQuery = ""
                        load()
                    } else {
                        onBack()
                    }
                },
            ) {
                Icon(
                    imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                    contentDescription = "Back",
                    tint = colors.textPrimary,
                )
            }

            if (isSearchMode) {
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .height(36.dp)
                        .clip(CircleShape)
                        .background(colors.surfaceVariant)
                        .padding(horizontal = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    BasicTextField(
                        value = searchQuery,
                        onValueChange = { searchQuery = it },
                        singleLine = true,
                        textStyle = TextStyle(color = colors.textPrimary, fontSize = 14.sp),
                        cursorBrush = SolidColor(colors.textPrimary),
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                        keyboardActions = KeyboardActions(onSearch = { load(searchQuery) }),
                        modifier = Modifier.weight(1f),
                        decorationBox = { inner ->
                            if (searchQuery.isEmpty()) {
                                Text("Search watch history", color = colors.textSecondary, fontSize = 14.sp)
                            }
                            inner()
                        },
                    )
                    if (searchQuery.isNotEmpty()) {
                        Icon(
                            imageVector = Icons.Filled.Close,
                            contentDescription = "Clear",
                            tint = colors.textSecondary,
                            modifier = Modifier
                                .size(18.dp)
                                .clickable { searchQuery = "" },
                        )
                    }
                }
                Spacer(modifier = Modifier.width(8.dp))
            } else {
                Text(
                    text = "History",
                    color = colors.textPrimary,
                    fontSize = 19.sp,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.weight(1f),
                )
                IconButton(
                    onClick = { load(query = searchQuery, isRefresh = items.isNotEmpty()) },
                    enabled = !isLoading && !isRefreshing,
                ) {
                    Icon(Icons.Filled.Refresh, "Reload history", tint = colors.textPrimary)
                }
                IconButton(onClick = { isSearchMode = true }) {
                    Icon(Icons.Filled.Search, "Search history", tint = colors.textPrimary)
                }
                Box {
                    IconButton(onClick = { showMenu = true }) {
                        Icon(Icons.Filled.MoreVert, "History options", tint = colors.textPrimary)
                    }
                    DropdownMenu(
                        expanded = showMenu,
                        onDismissRequest = { showMenu = false },
                        containerColor = colors.surfaceElevated,
                    ) {
                        if (clearToken != null) {
                            DropdownMenuItem(
                                text = { Text("Clear all watch history", color = colors.textPrimary) },
                                leadingIcon = { Icon(Icons.Filled.DeleteSweep, null, tint = colors.textPrimary) },
                                onClick = {
                                    showMenu = false
                                    showClearConfirm = true
                                },
                            )
                        }
                        if (pauseToken != null) {
                            DropdownMenuItem(
                                text = {
                                    Text(
                                        text = if (isPaused) "Turn on watch history" else "Pause watch history",
                                        color = colors.textPrimary,
                                    )
                                },
                                leadingIcon = {
                                    Icon(
                                        imageVector = if (isPaused) Icons.Filled.PlayCircleOutline else Icons.Filled.PauseCircleOutline,
                                        contentDescription = null,
                                        tint = colors.textPrimary,
                                    )
                                },
                                onClick = {
                                    showMenu = false
                                    val tok = pauseToken ?: return@DropdownMenuItem
                                    scope.launch {
                                        try {
                                            repository.sendFeedback(tok)
                                            load(searchQuery)
                                        } catch (e: Exception) {
                                            Toast.makeText(
                                                context,
                                                e.message ?: "Failed to update watch history",
                                                Toast.LENGTH_SHORT,
                                            ).show()
                                        }
                                    }
                                },
                            )
                        }
                    }
                }
            }
        }
        HorizontalDivider(thickness = 0.5.dp, color = colors.divider)

        PullToRefreshBox(
            isRefreshing = isRefreshing,
            onRefresh = { load(query = searchQuery, isRefresh = true) },
            modifier = Modifier.fillMaxSize(),
        ) {
            LazyColumn(
                state = listState,
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(bottom = bottomContentPadding + 16.dp),
            ) {
            when {
                isLoading -> item(key = "hist_shimmer") { CompactShimmerList(count = 7) }
                error != null && items.isEmpty() -> item(key = "hist_err") {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(32.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Text("Failed to load history", color = colors.textPrimary)
                        Text(error ?: "", color = colors.textSecondary, fontSize = 13.sp)
                        Button(onClick = { load(searchQuery) }) { Text("Retry") }
                    }
                }

                items.isEmpty() -> item(key = "hist_empty") {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(48.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text("This list has no videos.", color = colors.textSecondary)
                    }
                }

                else -> {
                    items(items, key = { "hv_${it.id}" }) { video ->
                        Row(verticalAlignment = Alignment.Top) {
                            CompactVideoCard(
                                video = video,
                                onClick = { onVideoClick(video) },
                                onMoreClick = { onMoreClick(video) },
                                modifier = Modifier.weight(1f),
                            )
                            val remTok = feedbackTokens[video.id]
                            if (remTok != null) {
                                IconButton(
                                    onClick = {
                                        val prev = items
                                        items = items.filterNot { it.id == video.id }
                                        scope.launch {
                                            try {
                                                repository.sendFeedback(remTok)
                                            } catch (e: Exception) {
                                                items = prev
                                                Toast.makeText(
                                                    context,
                                                    e.message ?: "Failed to remove item",
                                                    Toast.LENGTH_SHORT,
                                                ).show()
                                            }
                                        }
                                    },
                                    modifier = Modifier
                                        .padding(top = 6.dp, end = 4.dp)
                                        .size(32.dp),
                                ) {
                                    Icon(
                                        imageVector = Icons.Filled.Close,
                                        contentDescription = "Remove from history",
                                        tint = colors.textSecondary,
                                        modifier = Modifier.size(16.dp),
                                    )
                                }
                            }
                        }
                    }
                    if (isLoadingMore) {
                        item(key = "hist_more") {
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
        }
    }

    if (showClearConfirm) {
        AlertDialog(
            onDismissRequest = { showClearConfirm = false },
            containerColor = colors.surfaceElevated,
            title = { Text("Clear watch history?", color = colors.textPrimary) },
            text = {
                Text(
                    "Your YouTube watch history will be cleared from all apps on all devices.",
                    color = colors.textSecondary,
                    fontSize = 14.sp,
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        showClearConfirm = false
                        val tok = clearToken ?: return@TextButton
                        scope.launch {
                            try {
                                repository.sendFeedback(tok)
                                items = emptyList()
                            } catch (e: Exception) {
                                Toast.makeText(
                                    context,
                                    e.message ?: "Failed to clear history",
                                    Toast.LENGTH_SHORT,
                                ).show()
                            }
                        }
                    },
                ) {
                    Text("Clear watch history", color = colors.ytRed)
                }
            },
            dismissButton = {
                TextButton(onClick = { showClearConfirm = false }) {
                    Text("Cancel", color = colors.textSecondary)
                }
            },
        )
    }
}
