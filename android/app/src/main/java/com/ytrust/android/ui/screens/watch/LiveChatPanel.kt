package com.ytrust.android.ui.screens.watch

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.InlineTextContent
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.appendInlineContent
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.filled.ArrowDownward
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.PushPin
import androidx.compose.material.icons.outlined.SentimentSatisfied
import androidx.compose.material.icons.outlined.Tune
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.Placeholder
import androidx.compose.ui.text.PlaceholderVerticalAlign
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import com.ytrust.android.player.PlayerUiState
import com.ytrust.android.ui.components.ChannelAvatar
import com.ytrust.android.ui.theme.YtTheme
import kotlinx.coroutines.launch
import uniffi.yt_core_ffi.AndroidLiveChatEmote
import uniffi.yt_core_ffi.AndroidLiveChatKindTag
import uniffi.yt_core_ffi.AndroidLiveChatMessage
import uniffi.yt_core_ffi.AndroidLiveChatPoll

private const val LIVE_CHAT_BOTTOM_ANCHOR_KEY = "__live_chat_bottom_anchor__"

@Composable
fun LiveChatPanel(
    state: PlayerUiState,
    onSelectViewOption: (String) -> Unit,
    onVotePoll: (String, String) -> Unit,
    onSendMessage: (String) -> Unit,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = YtTheme.colors
    val scope = rememberCoroutineScope()
    val listState = rememberLazyListState()
    var showViewMenu by remember { mutableStateOf(false) }
    var pollCollapsed by remember { mutableStateOf(false) }

    val isAtBottom by remember {
        derivedStateOf {
            listState.firstVisibleItemIndex == 0
        }
    }

    val activeVideoId = state.activeVideo?.id
    LaunchedEffect(activeVideoId) {
        if (listState.firstVisibleItemIndex != 0 || listState.firstVisibleItemScrollOffset != 0) {
            listState.scrollToItem(0)
        }
    }
    LaunchedEffect(state.liveChatMessages.isEmpty()) {
        if (
            state.liveChatMessages.isEmpty() &&
            (listState.firstVisibleItemIndex != 0 || listState.firstVisibleItemScrollOffset != 0)
        ) {
            listState.scrollToItem(0)
        }
    }

    Column(
        modifier = modifier
            .background(colors.background)
            .windowInsetsPadding(WindowInsets.navigationBars.union(WindowInsets.ime)),
    ) {
        // Drag handle pill + Header matching official YT Android Live Chat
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
                .padding(start = 16.dp, end = 6.dp, top = 4.dp, bottom = 6.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = if (state.liveChatIsReplay) "Live chat replay" else "Live chat",
                    color = colors.textPrimary,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                )
                val selectedView = state.liveChatViewOptions.firstOrNull { it.selected }
                    ?: state.liveChatViewOptions.firstOrNull()
                val subLabel = listOfNotNull(
                    selectedView?.title?.takeIf { it.isNotBlank() } ?: "Top messages",
                    state.watchData?.viewsText?.takeIf { it.isNotBlank() && state.watchData.isLive },
                ).joinToString("  ·  ")
                Box {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier.clickable(enabled = state.liveChatViewOptions.size > 1) {
                            showViewMenu = true
                        },
                    ) {
                        Text(
                            text = subLabel,
                            color = colors.textSecondary,
                            fontSize = 12.sp,
                        )
                        if (state.liveChatViewOptions.size > 1) {
                            Icon(
                                imageVector = Icons.Filled.KeyboardArrowDown,
                                contentDescription = "Switch chat mode",
                                tint = colors.textSecondary,
                                modifier = Modifier.size(16.dp),
                            )
                        }
                    }
                    DropdownMenu(
                        expanded = showViewMenu,
                        onDismissRequest = { showViewMenu = false },
                        containerColor = colors.surfaceElevated,
                    ) {
                        state.liveChatViewOptions.forEach { opt ->
                            DropdownMenuItem(
                                text = {
                                    Column {
                                        Text(
                                            text = opt.title,
                                            color = colors.textPrimary,
                                            fontWeight = if (opt.selected) FontWeight.Bold else FontWeight.Normal,
                                        )
                                        if (opt.subtitle.isNotBlank()) {
                                            Text(opt.subtitle, color = colors.textSecondary, fontSize = 11.sp)
                                        }
                                    }
                                },
                                onClick = {
                                    showViewMenu = false
                                    scope.launch { listState.scrollToItem(0) }
                                    onSelectViewOption(opt.continuation)
                                },
                            )
                        }
                    }
                }
            }

            Row(verticalAlignment = Alignment.CenterVertically) {
                if (state.liveChatViewOptions.size > 1) {
                    IconButton(onClick = { showViewMenu = true }) {
                        Icon(
                            imageVector = Icons.Outlined.Tune,
                            contentDescription = "Chat filter",
                            tint = colors.textPrimary,
                        )
                    }
                }
                IconButton(onClick = onClose) {
                    Icon(
                        imageVector = Icons.Filled.Close,
                        contentDescription = "Close Live Chat",
                        tint = colors.textPrimary,
                    )
                }
            }
        }

        HorizontalDivider(thickness = 0.5.dp, color = colors.divider)

        // Messages + scrollable compact Poll inside weight(1f): zero IME-frame recomposition & zero lag
        val poll = state.liveChatPoll
        Column(modifier = Modifier.weight(1f).fillMaxWidth()) {
            if (poll != null && !poll.closed) {
                if (pollCollapsed) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(colors.surfaceElevated)
                            .clickable { pollCollapsed = false }
                            .padding(horizontal = 12.dp, vertical = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "Poll: ${poll.question}",
                            color = colors.textPrimary,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                        Text(
                            text = "Expand",
                            color = colors.linkBlue,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                } else {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(max = 152.dp)
                            .verticalScroll(rememberScrollState()),
                    ) {
                        LiveChatPollCard(
                            poll = poll,
                            onCollapse = { pollCollapsed = true },
                            onVoteChoice = onVotePoll,
                        )
                    }
                }
            }

            Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            when {
                state.isLoadingLiveChat && state.liveChatMessages.isEmpty() -> {
                    Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        CircularProgressIndicator(color = colors.textSecondary)
                    }
                }
                state.liveChatError != null && state.liveChatMessages.isEmpty() -> {
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(24.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = state.liveChatError,
                            color = colors.textSecondary,
                            fontSize = 13.sp,
                        )
                    }
                }
                state.liveChatMessages.isEmpty() -> {
                    Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Text(
                            text = if (state.liveChatIsReplay) "Waiting for chat replay messages..." else "No chat messages yet",
                            color = colors.textSecondary,
                            fontSize = 13.sp,
                        )
                    }
                }
                else -> {
                    val reversedMessages = remember(state.liveChatMessages) {
                        state.liveChatMessages.asReversed()
                    }
                    LazyColumn(
                        state = listState,
                        reverseLayout = true,
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 12.dp, end = 12.dp, top = 8.dp, bottom = 0.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp, Alignment.Top),
                    ) {
                        item(key = LIVE_CHAT_BOTTOM_ANCHOR_KEY) {
                            Spacer(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(1.dp),
                            )
                        }
                        items(
                            items = reversedMessages,
                            key = { it.id },
                        ) { msg ->
                            LiveChatMessageRow(msg = msg)
                        }
                    }
                }
            }

            if (!isAtBottom && state.liveChatMessages.isNotEmpty()) {
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .padding(bottom = 10.dp)
                        .clip(CircleShape)
                        .background(colors.linkBlue)
                        .clickable {
                            scope.launch {
                                listState.animateScrollToItem(0)
                            }
                        }
                        .padding(horizontal = 14.dp, vertical = 6.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Filled.ArrowDownward,
                            contentDescription = null,
                            tint = colors.onAccent,
                            modifier = Modifier.size(14.dp),
                        )
                        Text(
                            text = "Jump to latest",
                            color = colors.onAccent,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
            }
            }
        }

        // Pinned message bar anchored above composer (matches official YT screenshot)
        state.liveChatPinnedMessage?.let { pinned ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(colors.surfaceElevated)
                    .padding(horizontal = 12.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                ChannelAvatar(url = pinned.avatarUrl, channelName = pinned.author, size = 20.dp)
                Spacer(modifier = Modifier.width(8.dp))
                Icon(
                    imageVector = Icons.Filled.PushPin,
                    contentDescription = null,
                    tint = colors.textSecondary,
                    modifier = Modifier.size(13.dp),
                )
                Spacer(modifier = Modifier.width(4.dp))
                Text(
                    text = "${pinned.author}: ${pinned.text}",
                    color = colors.textPrimary,
                    fontSize = 12.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
            }
        }

        // Isolated composer composable prevents keystrokes & emoji toggle from recomposing 250 chat rows
        LiveChatComposerSection(
            sendParams = state.liveChatSendParams,
            isReplay = state.liveChatIsReplay,
            restrictedMessage = state.liveChatRestrictedMessage,
            emotes = state.liveChatEmotes,
            onSendMessage = { text ->
                onSendMessage(text)
                if (listState.firstVisibleItemIndex != 0 || listState.firstVisibleItemScrollOffset != 0) {
                    scope.launch { listState.animateScrollToItem(0) }
                }
            },
        )
    }
}

@Composable
private fun LiveChatComposerSection(
    sendParams: String?,
    isReplay: Boolean,
    restrictedMessage: String?,
    emotes: List<AndroidLiveChatEmote>,
    onSendMessage: (String) -> Unit,
) {
    val colors = YtTheme.colors
    var composerText by remember { mutableStateOf("") }
    var showEmotePicker by remember { mutableStateOf(false) }

    Column(modifier = Modifier.fillMaxWidth()) {
        if (showEmotePicker) {
            if (emotes.isNotEmpty()) {
                LiveChatEmotePickerTray(
                    emotes = emotes,
                    onEmoteClick = { em ->
                        composerText += if (composerText.isEmpty() || composerText.endsWith(" ")) {
                            "${em.shortcut} "
                        } else {
                            " ${em.shortcut} "
                        }
                    },
                )
            } else {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(colors.surfaceElevated)
                        .padding(horizontal = 12.dp, vertical = 6.dp),
                    horizontalArrangement = Arrangement.SpaceEvenly,
                ) {
                    listOf("❤️", "😂", "🎉", "😢", "😮", "😅", "🔥", "👏").forEach { emoji ->
                        Text(
                            text = emoji,
                            fontSize = 19.sp,
                            modifier = Modifier
                                .clip(CircleShape)
                                .clickable { composerText += emoji }
                                .padding(horizontal = 6.dp, vertical = 2.dp),
                        )
                    }
                }
            }
        }

        HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
        if (sendParams != null && !isReplay) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(22.dp))
                        .background(colors.surfaceVariant)
                        .padding(start = 14.dp, end = 6.dp, top = 6.dp, bottom = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(modifier = Modifier.weight(1f)) {
                        if (composerText.isEmpty()) {
                            Text("Chat...", color = colors.textSecondary, fontSize = 14.sp)
                        }
                        BasicTextField(
                            value = composerText,
                            onValueChange = { composerText = it },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
                            keyboardActions = KeyboardActions(
                                onSend = {
                                    val trimmed = composerText.trim()
                                    if (trimmed.isNotEmpty()) {
                                        onSendMessage(trimmed)
                                        composerText = ""
                                        showEmotePicker = false
                                    }
                                },
                            ),
                            textStyle = TextStyle(color = colors.textPrimary, fontSize = 14.sp),
                            cursorBrush = SolidColor(colors.textPrimary),
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                    IconButton(
                        onClick = { showEmotePicker = !showEmotePicker },
                        modifier = Modifier.size(30.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.SentimentSatisfied,
                            contentDescription = "Emotes",
                            tint = if (showEmotePicker) colors.linkBlue else colors.textSecondary,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                }
                Spacer(modifier = Modifier.width(6.dp))
                IconButton(
                    enabled = composerText.trim().isNotEmpty(),
                    onClick = {
                        val trimmed = composerText.trim()
                        if (trimmed.isNotEmpty()) {
                            onSendMessage(trimmed)
                            composerText = ""
                            showEmotePicker = false
                        }
                    },
                ) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Filled.Send,
                        contentDescription = "Send chat",
                        tint = if (composerText.trim().isNotEmpty()) colors.linkBlue else colors.textSecondary,
                    )
                }
            }
        } else if (!restrictedMessage.isNullOrBlank()) {
            Text(
                text = restrictedMessage,
                color = colors.textSecondary,
                fontSize = 12.sp,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 10.dp),
            )
        }
    }
}

@Composable
private fun LiveChatMessageRow(msg: AndroidLiveChatMessage) {
    val colors = YtTheme.colors
    val authorColor = when {
        msg.isOwner -> Color(0xFFFFD600)
        msg.isMod -> Color(0xFF5E84F1)
        msg.isMember -> colors.membersGreen
        else -> colors.textSecondary
    }

    if (msg.kindTag == AndroidLiveChatKindTag.SUPER_CHAT || msg.kindTag == AndroidLiveChatKindTag.MEMBERSHIP) {
        val cardBg = if (msg.kindTag == AndroidLiveChatKindTag.SUPER_CHAT && msg.superchatBgColor != 0u) {
            Color(msg.superchatBgColor.toInt() or (0xFF shl 24))
        } else {
            colors.membersGreen
        }
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(10.dp))
                .background(cardBg.copy(alpha = 0.22f))
                .padding(10.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                ChannelAvatar(url = msg.avatarUrl, channelName = msg.author, size = 24.dp)
                Spacer(modifier = Modifier.width(8.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(msg.author, color = colors.textPrimary, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                    if (msg.kindLabel.isNotBlank()) {
                        Text(msg.kindLabel, color = cardBg, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                    }
                }
            }
            if (msg.text.isNotBlank()) {
                Spacer(modifier = Modifier.height(6.dp))
                LiveChatRichRunsText(msg = msg, authorPrefix = false)
            }
        }
        return
    }

    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.Top,
    ) {
        ChannelAvatar(url = msg.avatarUrl, channelName = msg.author, size = 24.dp)
        Spacer(modifier = Modifier.width(8.dp))
        Column(modifier = Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = msg.author,
                    color = authorColor,
                    fontSize = 12.sp,
                    fontWeight = if (msg.isOwner || msg.isMod || msg.isMember) FontWeight.Bold else FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                if (!msg.badgeUrl.isNullOrBlank()) {
                    Spacer(modifier = Modifier.width(4.dp))
                    AsyncImage(
                        model = msg.badgeUrl,
                        contentDescription = msg.badgeTooltip,
                        contentScale = ContentScale.Fit,
                        modifier = Modifier.size(14.dp),
                    )
                }
                Spacer(modifier = Modifier.width(6.dp))
            }
            LiveChatRichRunsText(msg = msg, authorPrefix = false)
        }
    }
}

@Composable
private fun LiveChatRichRunsText(msg: AndroidLiveChatMessage, authorPrefix: Boolean) {
    val colors = YtTheme.colors
    if (msg.runs.isEmpty()) {
        Text(
            text = msg.text,
            color = colors.textPrimary,
            fontSize = 13.sp,
            lineHeight = 18.sp,
        )
        return
    }

    val (annotated, inlineContent) = remember(msg.id, msg.runs, msg.author, authorPrefix, colors.textSecondary) {
        val ic = HashMap<String, InlineTextContent>()
        val ann = buildAnnotatedString {
            if (authorPrefix) {
                withStyle(SpanStyle(color = colors.textSecondary, fontWeight = FontWeight.Medium)) {
                    append("${msg.author}  ")
                }
            }
            msg.runs.forEachIndexed { idx, run ->
                val url = run.emojiUrl
                if (run.isEmoji && !url.isNullOrBlank()) {
                    val id = "em_$idx"
                    appendInlineContent(id, run.text.ifBlank { "[emote]" })
                    ic[id] = InlineTextContent(
                        Placeholder(
                            width = 18.sp,
                            height = 18.sp,
                            placeholderVerticalAlign = PlaceholderVerticalAlign.Center,
                        ),
                    ) {
                        AsyncImage(
                            model = url,
                            contentDescription = run.text,
                            contentScale = ContentScale.Fit,
                            modifier = Modifier.fillMaxSize(),
                        )
                    }
                } else {
                    append(run.text)
                }
            }
        }
        ann to ic
    }

    Text(
        text = annotated,
        inlineContent = inlineContent,
        color = colors.textPrimary,
        fontSize = 13.sp,
        lineHeight = 19.sp,
    )
}

@Composable
private fun LiveChatPollCard(
    poll: AndroidLiveChatPoll,
    onCollapse: () -> Unit,
    onVoteChoice: (String, String) -> Unit,
) {
    val colors = YtTheme.colors
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 8.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(colors.surfaceElevated)
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (!poll.authorAvatarUrl.isNullOrBlank()) {
                ChannelAvatar(url = poll.authorAvatarUrl, channelName = "Poll", size = 20.dp)
                Spacer(modifier = Modifier.width(6.dp))
            }
            Text(
                text = poll.question,
                color = colors.textPrimary,
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.weight(1f),
            )
            IconButton(onClick = onCollapse, modifier = Modifier.size(24.dp)) {
                Icon(
                    imageVector = Icons.Filled.KeyboardArrowDown,
                    contentDescription = "Minimize poll",
                    tint = colors.textSecondary,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
        if (poll.metadataText.isNotBlank()) {
            Text(poll.metadataText, color = colors.textSecondary, fontSize = 11.sp)
        }
        poll.choices.forEach { choice ->
            val ratio = (choice.voteRatio ?: 0f).coerceIn(0f, 1f)
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(IntrinsicSize.Min)
                    .clip(RoundedCornerShape(8.dp))
                    .background(colors.surfaceVariant)
                    .clickable(enabled = choice.voteEndpoint != null && choice.votePayloadJson != null) {
                        val ep = choice.voteEndpoint ?: return@clickable
                        val payload = choice.votePayloadJson ?: return@clickable
                        onVoteChoice(ep, payload)
                    },
            ) {
                if (ratio > 0f) {
                    Box(
                        modifier = Modifier
                            .align(Alignment.CenterStart)
                            .fillMaxHeight()
                            .fillMaxWidth(ratio)
                            .background(colors.linkBlue.copy(alpha = if (choice.selected) 0.35f else 0.18f)),
                    )
                }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 10.dp, vertical = 8.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = choice.text,
                        color = colors.textPrimary,
                        fontSize = 13.sp,
                        fontWeight = if (choice.selected) FontWeight.Bold else FontWeight.Normal,
                        modifier = Modifier.weight(1f),
                    )
                    if (choice.votePercentage.isNotBlank()) {
                        Text(
                            text = choice.votePercentage,
                            color = colors.textSecondary,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun LiveChatEmotePickerTray(
    emotes: List<AndroidLiveChatEmote>,
    onEmoteClick: (AndroidLiveChatEmote) -> Unit,
) {
    val colors = YtTheme.colors
    LazyRow(
        modifier = Modifier
            .fillMaxWidth()
            .background(colors.surfaceElevated)
            .padding(vertical = 6.dp),
        contentPadding = PaddingValues(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        itemsIndexed(
            emotes.filter { !it.isLocked && !it.url.isNullOrBlank() }.take(80),
            key = { idx, em -> "${em.emojiId}_$idx" },
        ) { _, em ->
            Box(
                modifier = Modifier
                    .size(36.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .background(colors.surfaceVariant)
                    .clickable { onEmoteClick(em) }
                    .padding(4.dp),
                contentAlignment = Alignment.Center,
            ) {
                AsyncImage(
                    model = em.url,
                    contentDescription = em.shortcut,
                    contentScale = ContentScale.Fit,
                    modifier = Modifier.fillMaxSize(),
                )
            }
        }
    }
}
