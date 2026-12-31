package com.ytrust.android.ui.screens.auth

import android.annotation.SuppressLint
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import com.ytrust.android.ui.theme.YtTheme

private const val YOUTUBE_LOGIN_URL =
    "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fwww.youtube.com%2F"
private const val YOUTUBE_CHOOSE_ACCOUNT_URL =
    "https://accounts.google.com/AccountChooser?service=youtube&continue=https%3A%2F%2Fwww.youtube.com%2F"
private const val YOUTUBE_HOME_URL = "https://www.youtube.com/"

@SuppressLint("SetJavaScriptEnabled")
@Composable
fun GoogleSignInOverlay(
    chooseAccount: Boolean = false,
    onSignedInCookie: (String, UInt) -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = YtTheme.colors
    var isLoading by remember { mutableStateOf(true) }
    var redirectSlot by remember { mutableStateOf<UInt?>(null) }
    var delivered by remember { mutableStateOf(false) }
    var webViewRef by remember { mutableStateOf<WebView?>(null) }

    DisposableEffect(Unit) {
        onDispose {
            webViewRef?.stopLoading()
            webViewRef?.destroy()
            webViewRef = null
        }
    }

    BackHandler {
        val wv = webViewRef
        if (wv != null && wv.canGoBack()) {
            wv.goBack()
        } else {
            onDismiss()
        }
    }

    fun tryCaptureCookies(view: WebView?, url: String?) {
        if (delivered || view == null || url == null) return
        if (!url.startsWith(YOUTUBE_HOME_URL) && !url.startsWith("https://m.youtube.com/")) return
        val cm = CookieManager.getInstance()
        cm.flush()
        val rawCookie = cm.getCookie(YOUTUBE_HOME_URL) ?: return
        val hasSapisid = rawCookie.split(';').any { part ->
            val key = part.trim().substringBefore('=')
            key == "SAPISID" || key == "__Secure-3PAPISID"
        }
        if (hasSapisid) {
            val slot = android.net.Uri.parse(url).getQueryParameter("authuser")?.toUIntOrNull()
            view.evaluateJavascript(
                "String(window.ytcfg?.get?.('SESSION_INDEX') ?? '')",
            ) { result ->
                if (!delivered && view.url == url && webViewRef === view) {
                    delivered = true
                    onSignedInCookie(rawCookie, slot ?: redirectSlot ?: result.trim('"').toUIntOrNull() ?: 0u)
                }
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(colors.background)
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(52.dp)
                .padding(horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onDismiss) {
                Icon(
                    imageVector = Icons.Filled.Close,
                    contentDescription = "Close sign in",
                    tint = colors.textPrimary,
                )
            }
            Text(
                text = "Sign in to YouTube",
                color = colors.textPrimary,
                fontSize = 18.sp,
                fontWeight = FontWeight.SemiBold,
            )
        }
        if (isLoading) {
            LinearProgressIndicator(
                color = colors.ytRed,
                trackColor = colors.surfaceVariant,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(2.dp),
            )
        } else {
            HorizontalDivider(thickness = 0.5.dp, color = colors.divider)
        }

        Box(modifier = Modifier.fillMaxSize()) {
            AndroidView(
                factory = { ctx ->
                    val cm = CookieManager.getInstance()
                    cm.setAcceptCookie(true)
                    WebView(ctx).apply {
                        layoutParams = ViewGroup.LayoutParams(
                            ViewGroup.LayoutParams.MATCH_PARENT,
                            ViewGroup.LayoutParams.MATCH_PARENT,
                        )
                        cm.setAcceptThirdPartyCookies(this, true)
                        settings.javaScriptEnabled = true
                        settings.domStorageEnabled = true
                        settings.databaseEnabled = true
                        webViewClient = object : WebViewClient() {
                            override fun shouldOverrideUrlLoading(
                                view: WebView?,
                                request: WebResourceRequest?,
                            ): Boolean = false

                            override fun onPageStarted(
                                view: WebView?,
                                url: String?,
                                favicon: android.graphics.Bitmap?,
                            ) {
                                isLoading = true
                                if (url != null && (url.startsWith(YOUTUBE_HOME_URL) ||
                                        url.startsWith("https://m.youtube.com/"))) {
                                    android.net.Uri.parse(url).getQueryParameter("authuser")
                                        ?.toUIntOrNull()?.let { redirectSlot = it }
                                }
                            }

                            override fun onPageFinished(view: WebView?, url: String?) {
                                isLoading = false
                                tryCaptureCookies(view, url)
                            }
                        }
                        loadUrl(if (chooseAccount) YOUTUBE_CHOOSE_ACCOUNT_URL else YOUTUBE_LOGIN_URL)
                        webViewRef = this
                    }
                },
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
}
