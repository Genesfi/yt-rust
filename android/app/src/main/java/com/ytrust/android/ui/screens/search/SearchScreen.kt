package com.ytrust.android.ui.screens.search

import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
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
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.NorthWest
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Tune
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewModelScope
import com.ytrust.android.data.YtRepository
import com.ytrust.android.ui.components.ChannelAvatar
import com.ytrust.android.ui.components.FeedShimmerList
import com.ytrust.android.ui.components.FullBleedVideoCard
import com.ytrust.android.ui.components.ShortsHorizontalShelfSection
import com.ytrust.android.ui.components.SimpleChip
import com.ytrust.android.ui.components.YouTubeFilterChipRow
import com.ytrust.android.ui.theme.YtTheme
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.yt_core_ffi.AndroidSearchChannel
import uniffi.yt_core_ffi.AndroidSearchDate
import uniffi.yt_core_ffi.AndroidSearchDuration
import uniffi.yt_core_ffi.AndroidSearchFilter
import uniffi.yt_core_ffi.AndroidSearchSort
import uniffi.yt_core_ffi.AndroidSearchSuggestion
import uniffi.yt_core_ffi.AndroidSearchType
import uniffi.yt_core_ffi.AndroidVideoItem

data class SearchUiState(
    val query: String = "",
    val submittedQuery: String = "",
    val isEditing: Boolean = true,
    val history: List<String> = emptyList(),
    val remoteHistory: List<AndroidSearchSuggestion> = emptyList(),
    val suggestions: List<AndroidSearchSuggestion> = emptyList(),
    val selectedSuggestionIndex: Int? = null,
    val typedDraft: String = "",
    val filter: AndroidSearchFilter = AndroidSearchFilter(
        kind = AndroidSearchType.ALL,
        date = AndroidSearchDate.ANYTIME,
        duration = AndroidSearchDuration.ANY,
        sort = AndroidSearchSort.RELEVANCE,
    ),
    val channels: List<AndroidSearchChannel> = emptyList(),
    val videos: List<AndroidVideoItem> = emptyList(),
    val shorts: List<AndroidVideoItem> = emptyList(),
    val subscribedOverrides: Map<String, Boolean> = emptyMap(),
    val continuation: String? = null,
    val isLoading: Boolean = false,
    val isLoadingMore: Boolean = false,
    val error: String? = null,
) {
    val activeFilterCount: Int
        get() = listOf(
            filter.date != AndroidSearchDate.ANYTIME,
            filter.duration != AndroidSearchDuration.ANY,
            filter.sort != AndroidSearchSort.RELEVANCE,
        ).count { it }

    val displaySuggestions: List<AndroidSearchSuggestion>
        get() {
            val baseTyped = (if (selectedSuggestionIndex != null) typedDraft else query).trim()
            val out = ArrayList<AndroidSearchSuggestion>()
            val seen = HashSet<String>()
            if (baseTyped.isEmpty()) {
                for (item in remoteHistory) {
                    val q = item.query.trim()
                    if (q.isNotEmpty() && seen.add(q.lowercase())) {
                        out += item.copy(query = q, isHistory = true)
                    }
                    if (out.size >= 20) return out
                }
                for (h in history) {
                    val q = h.trim()
                    if (q.isNotEmpty() && seen.add(q.lowercase())) {
                        out += AndroidSearchSuggestion(query = q, isHistory = true, deleteUrl = null)
                    }
                    if (out.size >= 20) return out
                }
                return out
            }

            val typedLower = baseTyped.lowercase()
            val hasGeneral = suggestions.any { !it.isHistory }
            val histCap = if (hasGeneral) 4 else 8
            fun pushHistory(q: String, deleteUrl: String?) {
                if (out.size >= histCap) return
                val trimmed = q.trim()
                if (trimmed.isNotEmpty() && seen.add(trimmed.lowercase())) {
                    out += AndroidSearchSuggestion(
                        query = trimmed,
                        isHistory = true,
                        deleteUrl = deleteUrl,
                    )
                }
            }

            suggestions.filter { it.isHistory }.forEach { pushHistory(it.query, it.deleteUrl) }
            remoteHistory.filter { it.query.lowercase().startsWith(typedLower) }
                .forEach { pushHistory(it.query, it.deleteUrl) }
            history.filter { it.lowercase().startsWith(typedLower) }
                .forEach { pushHistory(it, null) }
            remoteHistory.filter { it.query.lowercase().contains(typedLower) }
                .forEach { pushHistory(it.query, it.deleteUrl) }
            history.filter { it.lowercase().contains(typedLower) }
                .forEach { pushHistory(it, null) }

            for (s in suggestions) {
                if (out.size >= 12) break
                if (s.isHistory) continue
                val q = s.query.trim()
                if (q.isNotEmpty() && seen.add(q.lowercase())) {
                    out += AndroidSearchSuggestion(query = q, isHistory = false, deleteUrl = null)
                }
            }
            return out
        }
}

class SearchViewModel(private val repository: YtRepository) : ViewModel() {
    private val _uiState = MutableStateFlow(
        SearchUiState(
            history = repository.getSearchHistory(),
            remoteHistory = repository.remoteSearchHistory.value,
        ),
    )
    val uiState: StateFlow<SearchUiState> = _uiState.asStateFlow()

    private var suggestionJob: Job? = null

    init {
        viewModelScope.launch {
            repository.remoteSearchHistory.collect { synced ->
                _uiState.update { it.copy(remoteHistory = synced) }
            }
        }
        viewModelScope.launch {
            repository.syncSearchHistory(force = true)
        }
    }

    fun onQueryChange(newQuery: String) {
        _uiState.update {
            it.copy(
                query = newQuery,
                typedDraft = newQuery,
                selectedSuggestionIndex = null,
                isEditing = true,
            )
        }
        suggestionJob?.cancel()
        val trimmed = newQuery.trim()
        if (trimmed.isEmpty()) {
            _uiState.update { it.copy(suggestions = emptyList()) }
            return
        }
        suggestionJob = viewModelScope.launch {
            delay(130)
            try {
                val list = repository.fetchSearchSuggestions(trimmed)
                _uiState.update { cur ->
                    if (cur.query.trim() == trimmed && cur.selectedSuggestionIndex == null) {
                        cur.copy(suggestions = list)
                    } else {
                        cur
                    }
                }
            } catch (_: Exception) {
            }
        }
    }

    fun navigateSuggestion(delta: Int) {
        _uiState.update { cur ->
            val items = cur.displaySuggestions
            if (items.isEmpty()) return@update cur
            val draft = if (cur.selectedSuggestionIndex == null) cur.query else cur.typedDraft
            val nextIdx = if (delta > 0) {
                when (cur.selectedSuggestionIndex) {
                    null -> 0
                    in 0 until items.lastIndex -> cur.selectedSuggestionIndex + 1
                    else -> null
                }
            } else {
                when (cur.selectedSuggestionIndex) {
                    null -> items.lastIndex
                    0 -> null
                    else -> cur.selectedSuggestionIndex - 1
                }
            }
            cur.copy(
                typedDraft = draft,
                selectedSuggestionIndex = nextIdx,
                query = if (nextIdx != null) items[nextIdx].query else draft,
            )
        }
    }

    fun dismissSelection() {
        _uiState.update { cur ->
            if (cur.selectedSuggestionIndex != null) {
                cur.copy(
                    query = cur.typedDraft,
                    selectedSuggestionIndex = null,
                )
            } else {
                cur
            }
        }
    }

    fun startEditing() {
        _uiState.update {
            it.copy(
                isEditing = true,
                typedDraft = it.query,
                selectedSuggestionIndex = null,
                history = repository.getSearchHistory(),
                remoteHistory = repository.remoteSearchHistory.value,
            )
        }
        viewModelScope.launch {
            repository.syncSearchHistory()
        }
    }

    fun cancelEditing() {
        suggestionJob?.cancel()
        _uiState.update {
            it.copy(
                isEditing = false,
                query = it.submittedQuery,
                typedDraft = it.submittedQuery,
                selectedSuggestionIndex = null,
            )
        }
    }

    fun toggleChannelSubscribe(
        channelId: String,
        currentSubscribed: Boolean,
        onError: (String) -> Unit,
    ) {
        val next = !currentSubscribed
        _uiState.update { it.copy(subscribedOverrides = it.subscribedOverrides + (channelId to next)) }
        viewModelScope.launch {
            try {
                repository.setSubscribe(channelId, next)
            } catch (e: Exception) {
                _uiState.update { it.copy(subscribedOverrides = it.subscribedOverrides + (channelId to currentSubscribed)) }
                onError(e.message ?: "Sign in required to subscribe")
            }
        }
    }

    fun clearQuery() {
        suggestionJob?.cancel()
        _uiState.update {
            it.copy(
                query = "",
                typedDraft = "",
                selectedSuggestionIndex = null,
                isEditing = true,
                suggestions = emptyList(),
                history = repository.getSearchHistory(),
                remoteHistory = repository.remoteSearchHistory.value,
            )
        }
        viewModelScope.launch {
            repository.syncSearchHistory()
        }
    }

    fun removeHistoryItem(item: AndroidSearchSuggestion) {
        val q = item.query
        _uiState.update { cur ->
            cur.copy(
                history = cur.history.filterNot { it.equals(q, ignoreCase = true) },
                remoteHistory = cur.remoteHistory.filterNot { it.query.equals(q, ignoreCase = true) },
                suggestions = cur.suggestions.filterNot { it.isHistory && it.query.equals(q, ignoreCase = true) },
                selectedSuggestionIndex = null,
            )
        }
        viewModelScope.launch {
            repository.removeSearchHistorySynced(q, item.deleteUrl)
            _uiState.update { it.copy(history = repository.getSearchHistory()) }
        }
    }

    fun submitSearch(queryOverride: String? = null) {
        val q = (queryOverride ?: _uiState.value.query).trim()
        if (q.isEmpty()) return
        suggestionJob?.cancel()
        repository.addSearchHistory(q)
        _uiState.update {
            it.copy(
                query = q,
                typedDraft = q,
                submittedQuery = q,
                selectedSuggestionIndex = null,
                isEditing = false,
                history = repository.getSearchHistory(),
                remoteHistory = repository.remoteSearchHistory.value,
            )
        }
        executeSearch(q, _uiState.value.filter)
    }

    fun setTypeFilter(type: AndroidSearchType) {
        val updated = _uiState.value.filter.copy(kind = type)
        applyFilter(updated)
    }

    fun applyFilter(filter: AndroidSearchFilter) {
        _uiState.update { it.copy(filter = filter) }
        val q = _uiState.value.submittedQuery
        if (q.isNotEmpty()) {
            executeSearch(q, filter)
        }
    }

    private fun executeSearch(query: String, filter: AndroidSearchFilter) {
        viewModelScope.launch {
            _uiState.update {
                it.copy(
                    isLoading = true,
                    error = null,
                    channels = emptyList(),
                    videos = emptyList(),
                    shorts = emptyList(),
                    continuation = null,
                )
            }
            try {
                val page = repository.search(query, filter, continuation = null)
                val (shorts, videos) = page.items.partition { it.isShort }
                _uiState.update {
                    it.copy(
                        channels = page.channels.distinctBy { c -> c.id },
                        videos = videos.distinctBy { v -> v.id },
                        shorts = shorts.distinctBy { s -> s.id },
                        continuation = page.continuation,
                        isLoading = false,
                    )
                }
            } catch (e: Exception) {
                _uiState.update {
                    it.copy(
                        isLoading = false,
                        error = e.message ?: "Search failed",
                    )
                }
            }
        }
    }

    fun loadMore() {
        val current = _uiState.value
        val token = current.continuation ?: return
        if (current.isLoadingMore || current.isLoading) return

        viewModelScope.launch {
            _uiState.update { it.copy(isLoadingMore = true) }
            try {
                val page = repository.search(current.submittedQuery, current.filter, token)
                val seenV = current.videos.mapTo(HashSet()) { it.id }
                val seenS = current.shorts.mapTo(HashSet()) { it.id }
                val seenC = current.channels.mapTo(HashSet()) { it.id }
                val (moreShorts, moreVideos) = page.items.partition { it.isShort }
                _uiState.update {
                    it.copy(
                        channels = it.channels + page.channels.filter { c -> seenC.add(c.id) },
                        videos = it.videos + moreVideos.filter { v -> seenV.add(v.id) },
                        shorts = it.shorts + moreShorts.filter { s -> seenS.add(s.id) },
                        continuation = page.continuation,
                        isLoadingMore = false,
                    )
                }
            } catch (_: Exception) {
                _uiState.update { it.copy(isLoadingMore = false) }
            }
        }
    }

    companion object {
        fun factory(repository: YtRepository): ViewModelProvider.Factory =
            object : ViewModelProvider.Factory {
                @Suppress("UNCHECKED_CAST")
                override fun <T : ViewModel> create(modelClass: Class<T>): T =
                    SearchViewModel(repository) as T
            }
    }
}

@Composable
fun SearchScreen(
    viewModel: SearchViewModel,
    onBack: () -> Unit,
    onVideoClick: (AndroidVideoItem) -> Unit,
    onChannelClick: (String) -> Unit,
    onMoreClick: (AndroidVideoItem) -> Unit,
    bottomContentPadding: Dp = 0.dp,
    modifier: Modifier = Modifier,
) {
    val state by viewModel.uiState.collectAsState()
    val colors = YtTheme.colors
    val context = LocalContext.current
    val focusRequester = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    var showFiltersSheet by remember { mutableStateOf(false) }
    var textFieldValue by remember {
        mutableStateOf(TextFieldValue(state.query, TextRange(state.query.length)))
    }
    LaunchedEffect(state.query) {
        if (textFieldValue.text != state.query) {
            textFieldValue = TextFieldValue(state.query, TextRange(state.query.length))
        }
    }

    LaunchedEffect(state.isEditing) {
        if (state.isEditing) {
            runCatching { focusRequester.requestFocus() }
        }
    }
    BackHandler(enabled = state.isEditing && state.submittedQuery.isNotEmpty()) {
        viewModel.cancelEditing()
        keyboard?.hide()
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(colors.background)
            .statusBarsPadding(),
    ) {
        // Authentic YouTube Android Search TopBar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(56.dp)
                .padding(horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(
                onClick = {
                    if (state.isEditing && state.submittedQuery.isNotEmpty()) {
                        viewModel.cancelEditing()
                        keyboard?.hide()
                    } else {
                        keyboard?.hide()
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

            // Rounded YouTube search pill
            Row(
                modifier = Modifier
                    .weight(1f)
                    .height(38.dp)
                    .clip(CircleShape)
                    .background(colors.surfaceVariant)
                    .clickable { viewModel.startEditing() }
                    .padding(start = 16.dp, end = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(modifier = Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
                    if (state.query.isEmpty()) {
                        Text(
                            text = "Search YouTube",
                            color = colors.textSecondary,
                            fontSize = 15.sp,
                        )
                    }
                    BasicTextField(
                        value = textFieldValue,
                        onValueChange = { next ->
                            textFieldValue = next
                            if (next.text != state.query) {
                                viewModel.onQueryChange(next.text)
                            }
                        },
                        singleLine = true,
                        textStyle = TextStyle(
                            color = colors.textPrimary,
                            fontSize = 15.sp,
                        ),
                        cursorBrush = SolidColor(colors.textPrimary),
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                        keyboardActions = KeyboardActions(
                            onSearch = {
                                keyboard?.hide()
                                viewModel.submitSearch()
                            },
                        ),
                        modifier = Modifier
                            .fillMaxWidth()
                            .focusRequester(focusRequester)
                            .onPreviewKeyEvent { event ->
                                if (!state.isEditing || event.type != KeyEventType.KeyDown) {
                                    false
                                } else {
                                    when (event.key) {
                                        Key.DirectionDown -> {
                                            if (state.displaySuggestions.isNotEmpty()) {
                                                viewModel.navigateSuggestion(1)
                                                true
                                            } else {
                                                false
                                            }
                                        }
                                        Key.DirectionUp -> {
                                            if (state.displaySuggestions.isNotEmpty()) {
                                                viewModel.navigateSuggestion(-1)
                                                true
                                            } else {
                                                false
                                            }
                                        }
                                        Key.Escape -> {
                                            if (state.selectedSuggestionIndex != null) {
                                                viewModel.dismissSelection()
                                                true
                                            } else {
                                                false
                                            }
                                        }
                                        Key.Enter -> {
                                            keyboard?.hide()
                                            viewModel.submitSearch()
                                            true
                                        }
                                        else -> false
                                    }
                                }
                            },
                    )
                }
                if (state.query.isNotEmpty()) {
                    IconButton(
                        onClick = { viewModel.clearQuery() },
                        modifier = Modifier.size(30.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Filled.Close,
                            contentDescription = "Clear",
                            tint = colors.textSecondary,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
            }

            if (!state.isEditing) {
                Box {
                    IconButton(onClick = { showFiltersSheet = true }) {
                        Icon(
                            imageVector = Icons.Filled.Tune,
                            contentDescription = "Search filters",
                            tint = colors.textPrimary,
                        )
                    }
                    if (state.activeFilterCount > 0) {
                        Box(
                            modifier = Modifier
                                .align(Alignment.TopEnd)
                                .padding(top = 10.dp, end = 10.dp)
                                .size(8.dp)
                                .clip(CircleShape)
                                .background(colors.ytRed),
                        )
                    }
                }
            } else {
                Spacer(modifier = Modifier.width(8.dp))
            }
        }

        if (state.isEditing) {
            // Live autocomplete suggestions mixed with synced search history
            val displayItems = state.displaySuggestions
            val typedPrefix = (
                if (state.selectedSuggestionIndex != null) state.typedDraft else state.query
                ).trim()
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(bottom = bottomContentPadding + 16.dp),
            ) {
                itemsIndexed(
                    items = displayItems,
                    key = { _, item -> "s_${item.isHistory}_${item.query.lowercase()}" },
                ) { idx, item ->
                    SuggestionRow(
                        text = item.query,
                        typedPrefix = typedPrefix,
                        isHistory = item.isHistory,
                        isSelected = idx == state.selectedSuggestionIndex,
                        onClick = {
                            keyboard?.hide()
                            viewModel.submitSearch(item.query)
                        },
                        onInsertClick = { viewModel.onQueryChange(item.query) },
                        onRemoveClick = if (item.isHistory) {
                            { viewModel.removeHistoryItem(item) }
                        } else {
                            null
                        },
                    )
                }
            }
        } else {
            val listState = rememberLazyListState()
            val shouldLoadMore by remember {
                derivedStateOf {
                    val layout = listState.layoutInfo
                    val last = layout.visibleItemsInfo.lastOrNull()?.index ?: 0
                    layout.totalItemsCount > 0 && last >= layout.totalItemsCount - 4
                }
            }
            LaunchedEffect(shouldLoadMore, state.continuation) {
                if (shouldLoadMore && state.continuation != null && !state.isLoadingMore) {
                    viewModel.loadMore()
                }
            }

            val typeChips = listOf(
                AndroidSearchType.ALL to "All",
                AndroidSearchType.VIDEOS to "Videos",
                AndroidSearchType.CHANNELS to "Channels",
                AndroidSearchType.PLAYLISTS to "Playlists",
                AndroidSearchType.LIVE to "Live",
            )

            YouTubeFilterChipRow(
                chips = typeChips.map { (t, label) -> SimpleChip(label, state.filter.kind == t) },
                onChipClick = { idx -> viewModel.setTypeFilter(typeChips[idx].first) },
                leadingContent = {
                    Row(
                        modifier = Modifier
                            .height(32.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(
                                if (state.activeFilterCount > 0) colors.chipSelectedBg
                                else colors.chipUnselectedBg,
                            )
                            .clickable { showFiltersSheet = true }
                            .padding(horizontal = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Filled.Tune,
                            contentDescription = null,
                            tint = if (state.activeFilterCount > 0) colors.chipSelectedText else colors.chipUnselectedText,
                            modifier = Modifier.size(16.dp),
                        )
                        val filterLabel = if (state.activeFilterCount > 0) "Filters (${state.activeFilterCount})" else "Filters"
                        Text(
                            text = filterLabel,
                            color = if (state.activeFilterCount > 0) colors.chipSelectedText else colors.chipUnselectedText,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                },
            )

            LazyColumn(
                state = listState,
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(bottom = bottomContentPadding + 16.dp),
            ) {
                when {
                    state.isLoading -> {
                        item(key = "search_shimmer") { FeedShimmerList(count = 4) }
                    }

                    state.error != null -> {
                        item(key = "search_error") {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(32.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Text("Search failed", color = colors.textPrimary, fontWeight = FontWeight.SemiBold)
                                Text(state.error ?: "", color = colors.textSecondary, fontSize = 13.sp)
                                Button(
                                    onClick = { viewModel.submitSearch(state.submittedQuery) },
                                    colors = ButtonDefaults.buttonColors(
                                        containerColor = colors.chipSelectedBg,
                                        contentColor = colors.chipSelectedText,
                                    ),
                                ) { Text("Retry") }
                            }
                        }
                    }

                    state.channels.isEmpty() && state.videos.isEmpty() && state.shorts.isEmpty() -> {
                        item(key = "empty") {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(48.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    text = "No results found for \"${state.submittedQuery}\"",
                                    color = colors.textSecondary,
                                    fontSize = 14.sp,
                                )
                            }
                        }
                    }

                    else -> {
                        val isAllTab = state.filter.kind == AndroidSearchType.ALL
                        val hasMediaResults = state.videos.isNotEmpty() || state.shorts.isNotEmpty()
                        val capChannels = isAllTab && hasMediaResults && state.channels.size > 2
                        val visibleChannels = if (capChannels) state.channels.take(2) else state.channels

                        if (isAllTab && state.channels.size > 1) {
                            item(key = "search_channels_header") {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 16.dp, vertical = 8.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Text(
                                        text = "Channels",
                                        color = colors.textPrimary,
                                        fontSize = 16.sp,
                                        fontWeight = FontWeight.Bold,
                                    )
                                    if (capChannels) {
                                        Text(
                                            text = "See all",
                                            color = colors.linkBlue,
                                            fontSize = 13.sp,
                                            fontWeight = FontWeight.Medium,
                                            modifier = Modifier
                                                .clip(RoundedCornerShape(8.dp))
                                                .clickable { viewModel.setTypeFilter(AndroidSearchType.CHANNELS) }
                                                .padding(horizontal = 6.dp, vertical = 4.dp),
                                        )
                                    }
                                }
                            }
                        }

                        items(visibleChannels, key = { "ch_${it.id}" }) { ch ->
                            val isSub = state.subscribedOverrides[ch.id] ?: ch.isSubscribed
                            SearchChannelCard(
                                channel = ch,
                                isSubscribed = isSub,
                                onToggleSubscribe = {
                                    viewModel.toggleChannelSubscribe(ch.id, isSub) { msg ->
                                        Toast.makeText(context, msg, Toast.LENGTH_SHORT).show()
                                    }
                                },
                                onClick = { onChannelClick(ch.id) },
                            )
                        }

                        if (state.shorts.isNotEmpty()) {
                            item(key = "search_shorts") {
                                ShortsHorizontalShelfSection(
                                    shorts = state.shorts,
                                    onShortClick = onVideoClick,
                                    onMoreClick = onMoreClick,
                                )
                            }
                        }

                        items(state.videos, key = { "sv_${it.id}" }) { video ->
                            FullBleedVideoCard(
                                video = video,
                                onClick = { onVideoClick(video) },
                                onChannelClick = video.channelId?.let { cid -> { onChannelClick(cid) } },
                                onMoreClick = { onMoreClick(video) },
                            )
                        }

                        if (state.isLoadingMore) {
                            item(key = "search_more") {
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(20.dp),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    CircularProgressIndicator(
                                        color = colors.textSecondary,
                                        strokeWidth = 2.dp,
                                        modifier = Modifier.size(26.dp),
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if (showFiltersSheet) {
        SearchFiltersBottomSheet(
            currentFilter = state.filter,
            onDismiss = { showFiltersSheet = false },
            onApply = { newFilter ->
                showFiltersSheet = false
                viewModel.applyFilter(newFilter)
            },
        )
    }
}

private fun buildAnnotatedSuggestion(suggestion: String, typed: String) =
    buildAnnotatedString {
        val t = typed.trim()
        if (t.isNotEmpty() && suggestion.length >= t.length &&
            suggestion.regionMatches(0, t, 0, t.length, ignoreCase = true)
        ) {
            withStyle(SpanStyle(fontWeight = FontWeight.Normal)) {
                append(suggestion.substring(0, t.length))
            }
            if (t.length < suggestion.length) {
                withStyle(SpanStyle(fontWeight = FontWeight.Bold)) {
                    append(suggestion.substring(t.length))
                }
            }
        } else {
            withStyle(SpanStyle(fontWeight = FontWeight.Medium)) {
                append(suggestion)
            }
        }
    }

@Composable
private fun SuggestionRow(
    text: String,
    typedPrefix: String,
    isHistory: Boolean,
    isSelected: Boolean,
    onClick: () -> Unit,
    onInsertClick: () -> Unit,
    onRemoveClick: (() -> Unit)?,
) {
    val colors = YtTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(if (isSelected) colors.surfaceVariant else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(start = 16.dp, end = 6.dp, top = 6.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = if (isHistory) Icons.Filled.History else Icons.Filled.Search,
            contentDescription = null,
            tint = colors.textPrimary,
            modifier = Modifier.size(22.dp),
        )
        Spacer(modifier = Modifier.width(18.dp))
        Text(
            text = buildAnnotatedSuggestion(text, typedPrefix),
            color = colors.textPrimary,
            fontSize = 15.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        if (onRemoveClick != null) {
            IconButton(
                onClick = onRemoveClick,
                modifier = Modifier.size(36.dp),
            ) {
                Icon(
                    imageVector = Icons.Filled.Close,
                    contentDescription = "Remove from search history",
                    tint = colors.textSecondary,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
        IconButton(onClick = onInsertClick) {
            Icon(
                imageVector = Icons.Filled.NorthWest,
                contentDescription = "Fill query",
                tint = colors.textSecondary,
                modifier = Modifier.size(20.dp),
            )
        }
    }
}

@Composable
private fun SearchChannelCard(
    channel: AndroidSearchChannel,
    isSubscribed: Boolean,
    onToggleSubscribe: () -> Unit,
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
        ChannelAvatar(
            url = channel.avatarUrl,
            channelName = channel.title,
            size = 64.dp,
        )
        Spacer(modifier = Modifier.width(16.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = channel.title,
                color = colors.textPrimary,
                fontSize = 15.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            val meta = listOf(channel.handle, channel.subscribersText, channel.videoCountText)
                .filter { it.isNotBlank() }
                .joinToString(" · ")
            if (meta.isNotBlank()) {
                Spacer(modifier = Modifier.height(2.dp))
                Text(
                    text = meta,
                    color = colors.textSecondary,
                    fontSize = 12.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (channel.descriptionSnippet.isNotBlank()) {
                Spacer(modifier = Modifier.height(3.dp))
                Text(
                    text = channel.descriptionSnippet,
                    color = colors.textSecondary,
                    fontSize = 12.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        Spacer(modifier = Modifier.width(10.dp))
        Box(
            modifier = Modifier
                .clip(CircleShape)
                .background(if (isSubscribed) colors.surfaceVariant else colors.chipSelectedBg)
                .clickable(onClick = onToggleSubscribe)
                .padding(horizontal = 14.dp, vertical = 7.dp),
        ) {
            Text(
                text = if (isSubscribed) "Subscribed" else "Subscribe",
                color = if (isSubscribed) colors.textPrimary else colors.chipSelectedText,
                fontSize = 12.sp,
                fontWeight = FontWeight.SemiBold,
            )
        }
    }
    HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
private fun SearchFiltersBottomSheet(
    currentFilter: AndroidSearchFilter,
    onDismiss: () -> Unit,
    onApply: (AndroidSearchFilter) -> Unit,
) {
    val colors = YtTheme.colors
    var draft by remember(currentFilter) { mutableStateOf(currentFilter) }
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)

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
                .padding(horizontal = 16.dp)
                .padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Search filters",
                    color = colors.textPrimary,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                )
                TextButton(
                    onClick = {
                        draft = AndroidSearchFilter(
                            kind = AndroidSearchType.ALL,
                            date = AndroidSearchDate.ANYTIME,
                            duration = AndroidSearchDuration.ANY,
                            sort = AndroidSearchSort.RELEVANCE,
                        )
                    },
                ) {
                    Text("Reset", color = colors.linkBlue)
                }
            }

            FilterGroup(
                title = "Sort by",
                options = listOf(
                    AndroidSearchSort.RELEVANCE to "Relevance",
                    AndroidSearchSort.UPLOAD_DATE to "Upload date",
                    AndroidSearchSort.VIEW_COUNT to "View count",
                    AndroidSearchSort.RATING to "Rating",
                ),
                selected = draft.sort,
                onSelect = { draft = draft.copy(sort = it) },
            )

            FilterGroup(
                title = "Upload date",
                options = listOf(
                    AndroidSearchDate.ANYTIME to "Anytime",
                    AndroidSearchDate.LAST_HOUR to "Last hour",
                    AndroidSearchDate.TODAY to "Today",
                    AndroidSearchDate.THIS_WEEK to "This week",
                    AndroidSearchDate.THIS_MONTH to "This month",
                    AndroidSearchDate.THIS_YEAR to "This year",
                ),
                selected = draft.date,
                onSelect = { draft = draft.copy(date = it) },
            )

            FilterGroup(
                title = "Duration",
                options = listOf(
                    AndroidSearchDuration.ANY to "Any",
                    AndroidSearchDuration.SHORT to "Under 4 minutes",
                    AndroidSearchDuration.MEDIUM to "4–20 minutes",
                    AndroidSearchDuration.LONG to "Over 20 minutes",
                ),
                selected = draft.duration,
                onSelect = { draft = draft.copy(duration = it) },
            )

            Button(
                onClick = { onApply(draft) },
                modifier = Modifier
                    .fillMaxWidth()
                    .height(44.dp),
                shape = CircleShape,
                colors = ButtonDefaults.buttonColors(
                    containerColor = colors.chipSelectedBg,
                    contentColor = colors.chipSelectedText,
                ),
            ) {
                Text("Apply", fontWeight = FontWeight.SemiBold)
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun <T> FilterGroup(
    title: String,
    options: List<Pair<T, String>>,
    selected: T,
    onSelect: (T) -> Unit,
) {
    val colors = YtTheme.colors
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            text = title,
            color = colors.textSecondary,
            fontSize = 13.sp,
            fontWeight = FontWeight.Medium,
        )
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            options.forEach { (value, label) ->
                val active = value == selected
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .background(if (active) colors.chipSelectedBg else colors.chipUnselectedBg)
                        .clickable { onSelect(value) }
                        .padding(horizontal = 12.dp, vertical = 7.dp),
                ) {
                    Text(
                        text = label,
                        color = if (active) colors.chipSelectedText else colors.chipUnselectedText,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Medium,
                    )
                }
            }
        }
    }
}
