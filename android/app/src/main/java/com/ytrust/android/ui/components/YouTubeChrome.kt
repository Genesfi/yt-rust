package com.ytrust.android.ui.components

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AccountCircle
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Notifications
import androidx.compose.material.icons.filled.Subscriptions
import androidx.compose.material.icons.filled.Whatshot
import androidx.compose.material.icons.outlined.AccountCircle
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.Notifications
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Subscriptions
import androidx.compose.material.icons.outlined.Whatshot
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.TopAppBarScrollBehavior
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import com.ytrust.android.R
import com.ytrust.android.ui.theme.YtTheme

enum class BottomTab(
    val label: String,
    val selectedIcon: ImageVector,
    val unselectedIcon: ImageVector,
) {
    Home("Home", Icons.Filled.Home, Icons.Outlined.Home),
    Shorts("Shorts", Icons.Filled.Whatshot, Icons.Outlined.Whatshot),
    Subscriptions("Subscriptions", Icons.Filled.Subscriptions, Icons.Outlined.Subscriptions),
    Notifications("Notifications", Icons.Filled.Notifications, Icons.Outlined.Notifications),
    You("You", Icons.Filled.AccountCircle, Icons.Outlined.AccountCircle),
}

@Composable
fun YouTubeBrandWordmark(modifier: Modifier = Modifier) {
    val colors = YtTheme.colors
    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Image(
            painter = painterResource(id = R.drawable.ic_ytrust_logo),
            contentDescription = "YT-Rust logo",
            contentScale = ContentScale.Fit,
            modifier = Modifier
                .width(32.dp)
                .height(23.dp),
        )
        Spacer(modifier = Modifier.width(6.dp))
        Text(
            text = "YT-Rust",
            color = colors.textPrimary,
            fontSize = 19.sp,
            fontWeight = FontWeight.ExtraBold,
            letterSpacing = (-0.7).sp,
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun YouTubeTopBar(
    onSearchClick: () -> Unit,
    scrollBehavior: TopAppBarScrollBehavior? = null,
    titleContent: @Composable () -> Unit = { YouTubeBrandWordmark() },
    extraActions: @Composable RowScope.() -> Unit = {},
) {
    val colors = YtTheme.colors
    TopAppBar(
        title = titleContent,
        actions = {
            IconButton(onClick = onSearchClick) {
                Icon(
                    imageVector = Icons.Outlined.Search,
                    contentDescription = "Search",
                    tint = colors.textPrimary,
                    modifier = Modifier.size(24.dp),
                )
            }
            extraActions()
        },
        colors = TopAppBarDefaults.topAppBarColors(
            containerColor = colors.background,
            scrolledContainerColor = colors.background,
            titleContentColor = colors.textPrimary,
            actionIconContentColor = colors.textPrimary,
        ),
        windowInsets = WindowInsets.statusBars,
        scrollBehavior = scrollBehavior,
    )
}

@Composable
fun YouTubeBottomBar(
    selectedTab: BottomTab,
    onSelectTab: (BottomTab) -> Unit,
    hasSubscriptionDot: Boolean = false,
    unseenNotificationCount: Int = 0,
    userAvatarUrl: String? = null,
    modifier: Modifier = Modifier,
) {
    val colors = YtTheme.colors
    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(colors.background)
            .navigationBarsPadding(),
    ) {
        HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(52.dp),
            horizontalArrangement = Arrangement.SpaceAround,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            BottomTab.entries.forEach { tab ->
                val selected = tab == selectedTab
                val interactionSource = remember { MutableInteractionSource() }
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .clickable(
                            interactionSource = interactionSource,
                            indication = null,
                        ) { onSelectTab(tab) }
                        .padding(vertical = 4.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.Center,
                ) {
                    Box(
                        modifier = Modifier.size(width = 38.dp, height = 26.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        if (tab == BottomTab.You && !userAvatarUrl.isNullOrBlank()) {
                            Box(
                                modifier = Modifier
                                    .size(24.dp)
                                    .clip(CircleShape)
                                    .then(
                                        if (selected) {
                                            Modifier.border(1.5.dp, colors.textPrimary, CircleShape)
                                        } else {
                                            Modifier
                                        },
                                    ),
                            ) {
                                AsyncImage(
                                    model = userAvatarUrl,
                                    contentDescription = tab.label,
                                    contentScale = ContentScale.Crop,
                                    modifier = Modifier.fillMaxSize(),
                                )
                            }
                        } else {
                            Icon(
                                imageVector = if (selected) tab.selectedIcon else tab.unselectedIcon,
                                contentDescription = tab.label,
                                tint = colors.textPrimary,
                                modifier = Modifier.size(24.dp),
                            )
                        }

                        if (tab == BottomTab.Subscriptions && hasSubscriptionDot) {
                            Box(
                                modifier = Modifier
                                    .align(Alignment.TopEnd)
                                    .offset(x = (-3).dp, y = 1.dp)
                                    .size(7.dp)
                                    .clip(CircleShape)
                                    .background(colors.ytRed),
                            )
                        }

                        if (tab == BottomTab.Notifications && unseenNotificationCount > 0) {
                            Box(
                                modifier = Modifier
                                    .align(Alignment.TopEnd)
                                    .offset(x = 2.dp, y = (-2).dp)
                                    .clip(CircleShape)
                                    .background(colors.ytRed)
                                    .padding(horizontal = 4.dp, vertical = 0.5.dp),
                            ) {
                                Text(
                                    text = if (unseenNotificationCount > 9) "9+" else "$unseenNotificationCount",
                                    color = Color.White,
                                    fontSize = 9.sp,
                                    lineHeight = 11.sp,
                                    fontWeight = FontWeight.Bold,
                                )
                            }
                        }
                    }
                    Spacer(modifier = Modifier.height(2.dp))
                    Text(
                        text = tab.label,
                        color = colors.textPrimary,
                        fontSize = 10.sp,
                        letterSpacing = (-0.2).sp,
                        fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                        maxLines = 1,
                        softWrap = false,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.padding(horizontal = 2.dp),
                    )
                }
            }
        }
    }
}
