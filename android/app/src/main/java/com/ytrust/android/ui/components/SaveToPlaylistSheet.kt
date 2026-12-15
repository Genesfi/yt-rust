package com.ytrust.android.ui.components

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ytrust.android.data.YtRepository
import com.ytrust.android.ui.theme.YtTheme
import kotlinx.coroutines.launch
import uniffi.yt_core_ffi.AndroidPlaylistOption
import uniffi.yt_core_ffi.AndroidPlaylistPrivacy

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SaveToPlaylistBottomSheet(
    videoId: String,
    repository: YtRepository,
    onDismiss: () -> Unit,
    onMessage: (String) -> Unit,
) {
    val colors = YtTheme.colors
    val scope = rememberCoroutineScope()
    var options by remember { mutableStateOf<List<AndroidPlaylistOption>>(emptyList()) }
    var isLoading by remember { mutableStateOf(true) }
    var error by remember { mutableStateOf<String?>(null) }
    var showCreateDialog by remember { mutableStateOf(false) }

    fun reload() {
        scope.launch {
            isLoading = true
            error = null
            try {
                options = repository.getAddToPlaylist(videoId)
            } catch (e: Exception) {
                error = e.message ?: "Sign in required"
            } finally {
                isLoading = false
            }
        }
    }

    LaunchedEffect(videoId) { reload() }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = colors.surfaceElevated,
        shape = RoundedCornerShape(topStart = 16.dp, topEnd = 16.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(bottom = 24.dp),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Save video to...",
                    color = colors.textPrimary,
                    fontSize = 17.sp,
                    fontWeight = FontWeight.Bold,
                )
                TextButton(onClick = { showCreateDialog = true }) {
                    Icon(
                        imageVector = Icons.Filled.Add,
                        contentDescription = null,
                        tint = colors.linkBlue,
                        modifier = Modifier.size(18.dp),
                    )
                    Spacer(modifier = Modifier.width(4.dp))
                    Text("New playlist", color = colors.linkBlue, fontWeight = FontWeight.SemiBold)
                }
            }
            HorizontalDivider(thickness = 0.5.dp, color = colors.divider)

            when {
                isLoading -> {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(140.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        CircularProgressIndicator(color = colors.textSecondary, strokeWidth = 2.dp)
                    }
                }

                error != null -> {
                    Text(
                        text = error ?: "",
                        color = colors.textSecondary,
                        fontSize = 14.sp,
                        modifier = Modifier.padding(20.dp),
                    )
                }

                options.isEmpty() -> {
                    Text(
                        text = "No playlists available",
                        color = colors.textSecondary,
                        fontSize = 14.sp,
                        modifier = Modifier.padding(20.dp),
                    )
                }

                else -> {
                    LazyColumn(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(max = 360.dp),
                    ) {
                        items(options, key = { it.id }) { opt ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable {
                                        val targetAdd = !opt.isAdded
                                        options = options.map {
                                            if (it.id == opt.id) it.copy(isAdded = targetAdd) else it
                                        }
                                        scope.launch {
                                            try {
                                                repository.editPlaylistVideo(opt.id, videoId, targetAdd)
                                                onMessage(
                                                    if (targetAdd) "Saved to ${opt.title}"
                                                    else "Removed from ${opt.title}",
                                                )
                                            } catch (e: Exception) {
                                                // Revert on failure
                                                options = options.map {
                                                    if (it.id == opt.id) it.copy(isAdded = !targetAdd) else it
                                                }
                                                onMessage(e.message ?: "Failed to update playlist")
                                            }
                                        }
                                    }
                                    .padding(horizontal = 12.dp, vertical = 4.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Checkbox(
                                    checked = opt.isAdded,
                                    onCheckedChange = null,
                                    colors = CheckboxDefaults.colors(
                                        checkedColor = colors.linkBlue,
                                        uncheckedColor = colors.textSecondary,
                                    ),
                                )
                                Spacer(modifier = Modifier.width(10.dp))
                                Text(
                                    text = opt.title,
                                    color = colors.textPrimary,
                                    fontSize = 15.sp,
                                )
                            }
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
                        repository.createPlaylist(title, null, privacy, listOf(videoId))
                        onMessage("Created \"$title\"")
                        reload()
                    } catch (e: Exception) {
                        onMessage(e.message ?: "Failed to create playlist")
                    }
                }
            },
        )
    }
}

@Composable
fun CreatePlaylistDialog(
    onDismiss: () -> Unit,
    onCreate: (String, AndroidPlaylistPrivacy) -> Unit,
) {
    val colors = YtTheme.colors
    var title by remember { mutableStateOf("") }
    var privacy by remember { mutableStateOf(AndroidPlaylistPrivacy.PRIVATE) }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = colors.surfaceElevated,
        title = { Text("New playlist", color = colors.textPrimary) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                OutlinedTextField(
                    value = title,
                    onValueChange = { title = it },
                    placeholder = { Text("Title") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf(
                        AndroidPlaylistPrivacy.PRIVATE to "Private",
                        AndroidPlaylistPrivacy.UNLISTED to "Unlisted",
                        AndroidPlaylistPrivacy.PUBLIC to "Public",
                    ).forEach { (p, label) ->
                        val active = p == privacy
                        TextButton(onClick = { privacy = p }) {
                            Text(
                                text = label,
                                color = if (active) colors.linkBlue else colors.textSecondary,
                                fontWeight = if (active) FontWeight.Bold else FontWeight.Normal,
                            )
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(
                enabled = title.trim().isNotEmpty(),
                onClick = { onCreate(title.trim(), privacy) },
            ) {
                Text("Create", color = colors.linkBlue)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text("Cancel", color = colors.textSecondary)
            }
        },
    )
}
