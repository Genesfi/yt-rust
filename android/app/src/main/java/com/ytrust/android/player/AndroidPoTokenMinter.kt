package com.ytrust.android.player

import android.annotation.SuppressLint
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.webkit.JavascriptInterface
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import org.json.JSONObject
import uniffi.yt_core_ffi.YtAndroidClient
import uniffi.yt_core_ffi.botguardBridgeJs
import uniffi.yt_core_ffi.botguardStringToU8
import uniffi.yt_core_ffi.botguardU8ToBase64url

data class MintedPoTokens(
    val playerPot: String,
    val streamPot: String,
)

/**
 * On-demand hidden Android WebView BotGuard PO Token minter.
 * Zero memory overhead when idle; automatically tears down after 90s inactivity.
 */
class AndroidPoTokenMinter(
    context: Context,
    private val client: YtAndroidClient,
) {
    private val appContext = context.applicationContext
    private val mainHandler = Handler(Looper.getMainLooper())
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val mutex = Mutex()

    private var webView: WebView? = null
    private var minterReady = false
    private var minterExpiresAtMs = 0L
    private val streamPotCache = HashMap<String, String>()
    private var idleCleanupJob: Job? = null

    private var readyDeferred: CompletableDeferred<Unit>? = null
    private var mintDeferred: CompletableDeferred<Pair<String, String>>? = null
    private var activeSessionNonce: Long = 0L

    suspend fun mint(
        bindingId: String,
        videoId: String,
        allowWebView: Boolean = true,
    ): MintedPoTokens = mutex.withLock {
        idleCleanupJob?.cancel()
        try {
            val now = System.currentTimeMillis()
            if (minterReady && now >= minterExpiresAtMs) {
                minterReady = false
                streamPotCache.clear()
            }

            if (!minterReady) {
                if (!allowWebView) {
                    throw IllegalStateException("Skipping WebView BotGuard mint while in background")
                }
                initMinter()
            }

            val cachedStream = streamPotCache[bindingId]
            val needStream = cachedStream == null
            val sessionU8 = botguardStringToU8(bindingId)
            val videoU8 = botguardStringToU8(videoId)

            val deferred = CompletableDeferred<Pair<String, String>>()
            mintDeferred = deferred

            withContext(Dispatchers.Main) {
                val wv = webView ?: throw IllegalStateException("BotGuard WebView destroyed")
                wv.evaluateJavascript("window.ytmBgMint($needStream, $sessionU8, $videoU8);", null)
            }

            val (playerU8, streamU8) = try {
                withTimeout(20_000L) { deferred.await() }
            } catch (e: Exception) {
                minterReady = false
                throw e
            } finally {
                if (mintDeferred === deferred) mintDeferred = null
            }
            val playerPot = botguardU8ToBase64url(playerU8)
            val streamPot = if (streamU8.isNotBlank()) {
                botguardU8ToBase64url(streamU8).also { streamPotCache[bindingId] = it }
            } else {
                cachedStream ?: throw IllegalStateException("Missing stream poToken")
            }
            MintedPoTokens(playerPot = playerPot, streamPot = streamPot)
        } finally {
            scheduleIdleCleanup()
        }
    }

    @SuppressLint("SetJavaScriptEnabled")
    private suspend fun initMinter() {
        val pageLoaded = CompletableDeferred<Unit>()
        val minterInitDone = CompletableDeferred<Unit>()
        readyDeferred = minterInitDone
        val nonce = ++activeSessionNonce

        withContext(Dispatchers.Main) {
            destroyWebViewOnMain()
            val wv = WebView(appContext).apply {
                settings.javaScriptEnabled = true
                settings.domStorageEnabled = true
                settings.userAgentString =
                    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
                addJavascriptInterface(BridgeInterface(nonce), "YtBgBridge")
                webViewClient = object : WebViewClient() {
                    override fun onPageFinished(view: WebView, url: String?) {
                        view.evaluateJavascript(botguardBridgeJs()) {
                            if (!pageLoaded.isCompleted) {
                                pageLoaded.complete(Unit)
                            }
                        }
                    }

                    override fun onReceivedError(
                        view: WebView,
                        request: WebResourceRequest,
                        error: WebResourceError,
                    ) {
                        if (request.isForMainFrame && !pageLoaded.isCompleted) {
                            pageLoaded.completeExceptionally(
                                IllegalStateException("BotGuard page load failed: ${error.description}"),
                            )
                        }
                    }

                    override fun onReceivedHttpError(
                        view: WebView,
                        request: WebResourceRequest,
                        errorResponse: WebResourceResponse,
                    ) {
                        if (request.isForMainFrame && errorResponse.statusCode >= 400 && !pageLoaded.isCompleted) {
                            pageLoaded.completeExceptionally(
                                IllegalStateException("BotGuard HTTP ${errorResponse.statusCode}"),
                            )
                        }
                    }
                }
                loadUrl("https://www.youtube.com/robots.txt")
            }
            webView = wv
        }

        try {
            withTimeout(25_000L) { pageLoaded.await() }
            val challengeJson = client.botguardFetchChallenge()

            withContext(Dispatchers.Main) {
                webView?.evaluateJavascript("window.ytmBgRunChallenge($challengeJson);", null)
            }

            withTimeout(30_000L) { minterInitDone.await() }
            minterReady = true
        } catch (e: Exception) {
            minterReady = false
            withContext(Dispatchers.Main) { destroyWebViewOnMain() }
            throw e
        } finally {
            if (readyDeferred === minterInitDone) readyDeferred = null
        }
    }

    private inner class BridgeInterface(private val sessionNonce: Long) {
        @JavascriptInterface
        fun postMessage(raw: String) {
            if (sessionNonce != activeSessionNonce) return
            val json = runCatching { JSONObject(raw) }.getOrNull() ?: return
            when (json.optString("type")) {
                "bg-challenge" -> {
                    val bgResp = json.optString("resp")
                    scope.launch {
                        try {
                            val it = client.botguardGenerateIntegrityToken(bgResp)
                            val effectiveTtlMs = (it.ttlSecs.toLong() - 600L).coerceAtLeast(60L) * 1000L
                            minterExpiresAtMs = System.currentTimeMillis() + effectiveTtlMs
                            withContext(Dispatchers.Main) {
                                if (sessionNonce == activeSessionNonce) {
                                    webView?.evaluateJavascript(
                                        "window.ytmBgCreateMinter(${it.u8Expr});",
                                        null,
                                    )
                                }
                            }
                        } catch (e: Exception) {
                            readyDeferred?.completeExceptionally(e)
                        }
                    }
                }

                "minter-ready" -> {
                    readyDeferred?.complete(Unit)
                }

                "minted" -> {
                    val playerU8 = json.optString("player_u8")
                    val streamU8 = json.optString("stream_u8")
                    mintDeferred?.complete(playerU8 to streamU8)
                }

                "error" -> {
                    val err = IllegalStateException(json.optString("error", "BotGuard JS error"))
                    readyDeferred?.completeExceptionally(err)
                    mintDeferred?.completeExceptionally(err)
                }
            }
        }
    }

    private fun scheduleIdleCleanup() {
        idleCleanupJob?.cancel()
        idleCleanupJob = scope.launch {
            delay(90_000L)
            mutex.withLock {
                minterReady = false
                streamPotCache.clear()
                withContext(Dispatchers.Main) {
                    destroyWebViewOnMain()
                }
            }
        }
    }

    private fun destroyWebViewOnMain() {
        webView?.let { wv ->
            wv.stopLoading()
            wv.loadUrl("about:blank")
            wv.clearHistory()
            wv.removeJavascriptInterface("YtBgBridge")
            wv.removeAllViews()
            wv.destroy()
        }
        webView = null
    }

    fun release() {
        idleCleanupJob?.cancel()
        mainHandler.post { destroyWebViewOnMain() }
    }
}
