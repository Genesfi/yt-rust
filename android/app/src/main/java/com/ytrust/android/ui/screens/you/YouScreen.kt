package com.ytrust.android.ui.screens.you

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.AccountCircle
import androidx.compose.material.icons.outlined.DarkMode
import androidx.compose.material.icons.outlined.DeleteOutline
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.Public
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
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
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ytrust.android.data.YtRepository
import com.ytrust.android.ui.theme.YtTheme
import kotlinx.coroutines.launch

@Composable
fun YouScreen(
    repository: YtRepository,
    themeMode: String,
    onThemeModeChange: (String) -> Unit,
    onAuthChanged: () -> Unit,
    bottomContentPadding: Dp = 0.dp,
    modifier: Modifier = Modifier,
) {
    val colors = YtTheme.colors
    val scope = rememberCoroutineScope()
    var isSignedIn by remember { mutableStateOf(false) }
    var currentRegion by remember { mutableStateOf(repository.getRegion()) }
    var showCookieDialog by remember { mutableStateOf(false) }
    var showRegionDialog by remember { mutableStateOf(false) }
    var cookieInput by remember { mutableStateOf("") }
    var historyCleared by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) {
        isSignedIn = repository.isSignedIn()
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(colors.background)
            .verticalScroll(rememberScrollState())
            .padding(bottom = bottomContentPadding + 24.dp),
    ) {
        // Profile Header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 18.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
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
            Spacer(modifier = Modifier.width(16.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = if (isSignedIn) "Google Account Connected" else "Guest Mode",
                    color = colors.textPrimary,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                )
                Spacer(modifier = Modifier.height(2.dp))
                Text(
                    text = if (isSignedIn) "Subscriptions & personalized feeds enabled"
                    else "Connect YouTube cookies to unlock Subscriptions",
                    color = colors.textSecondary,
                    fontSize = 13.sp,
                )
            }
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Button(
                onClick = { showCookieDialog = true },
                shape = CircleShape,
                colors = ButtonDefaults.buttonColors(
                    containerColor = colors.surfaceVariant,
                    contentColor = colors.textPrimary,
                ),
            ) {
                Text(if (isSignedIn) "Update Session" else "Sign in (Cookie)")
            }
            if (isSignedIn) {
                Button(
                    onClick = {
                        scope.launch {
                            repository.setSessionCookie(null)
                            isSignedIn = false
                            onAuthChanged()
                        }
                    },
                    shape = CircleShape,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = colors.surfaceVariant,
                        contentColor = colors.ytRed,
                    ),
                ) {
                    Text("Sign out")
                }
            }
        }

        Spacer(modifier = Modifier.height(16.dp))
        HorizontalDivider(thickness = 0.5.dp, color = colors.divider)

        // Appearance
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

        // Region
        SettingsRow(
            icon = Icons.Outlined.Public,
            title = "Content location",
            subtitle = currentRegion,
            onClick = { showRegionDialog = true },
        )

        // Clear search history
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

        // About
        SettingsRow(
            icon = Icons.Outlined.Info,
            title = "About YT-Rust Android",
            subtitle = "v0.3.5 · Rust yt-core (UniFFI) + Jetpack Compose + Media3 ExoPlayer",
            onClick = {},
        )
    }

    if (showCookieDialog) {
        AlertDialog(
            onDismissRequest = { showCookieDialog = false },
            containerColor = colors.surfaceElevated,
            title = { Text("YouTube Session Cookie", color = colors.textPrimary) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        text = "Paste your YouTube Cookie header (containing SAPISID) to load your Subscriptions feed. Full WebView Sign-In is planned for Phase 6.",
                        color = colors.textSecondary,
                        fontSize = 13.sp,
                    )
                    OutlinedTextField(
                        value = cookieInput,
                        onValueChange = { cookieInput = it },
                        placeholder = { Text("SAPISID=...; SID=...;") },
                        maxLines = 4,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val value = cookieInput.trim()
                        showCookieDialog = false
                        if (value.isNotEmpty()) {
                            scope.launch {
                                repository.setSessionCookie(value)
                                isSignedIn = true
                                onAuthChanged()
                            }
                        }
                    },
                ) {
                    Text("Save", color = colors.linkBlue)
                }
            },
            dismissButton = {
                TextButton(onClick = { showCookieDialog = false }) {
                    Text("Cancel", color = colors.textSecondary)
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
