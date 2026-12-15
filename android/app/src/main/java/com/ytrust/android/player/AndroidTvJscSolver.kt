package com.ytrust.android.player

import android.annotation.SuppressLint
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.webkit.JavascriptInterface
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
import kotlinx.coroutines.withTimeout
import org.json.JSONArray
import org.json.JSONObject
import uniffi.yt_core_ffi.AndroidTvWatchPrep
import java.io.File

/**
 * On-demand hidden Android WebView V8 runner for yt-dlp/ejs TVHTML5 `n` and `signatureCipher` challenges.
 * Preprocesses `player_es6_tcl` once per player version and caches the lightweight preprocessed solver on disk.
 */
class AndroidTvJscSolver(context: Context) {
    private val appContext = context.applicationContext
    private val mainHandler = Handler(Looper.getMainLooper())
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val mutex = Mutex()
    private val cacheDir = File(appContext.filesDir, "tv_ejs_cache").apply { mkdirs() }

    private var webView: WebView? = null
    private var loadedPlayerId: String? = null
    private var idleJob: Job? = null

    private var bridgePayloadBaseJs: String = ""
    private var bridgePayloadSolverJs: String = ""
    private var activeDeferred: CompletableDeferred<Pair<Map<String, String>, Map<String, String>>>? = null
    private var activePreprocessDeferred: CompletableDeferred<String>? = null

    fun cachedPlayerId(): String? {
        val cached = cacheDir.listFiles()
            ?.firstOrNull { it.isFile && it.name.endsWith("_v2.js") && it.length() > 0L }
            ?.name
            ?.removeSuffix("_v2.js")
        return cached
    }

    suspend fun solve(prep: AndroidTvWatchPrep): Pair<Map<String, String>, Map<String, String>> =
        mutex.withLock {
            idleJob?.cancel()
            try {
                val cacheFile = File(cacheDir, "${prep.playerId}_v2.js")
                if (!cacheFile.exists() || cacheFile.length() == 0L) {
                    val pre = preprocessInWebView(prep)
                    cacheDir.listFiles()?.forEach { if (it.name != cacheFile.name) it.delete() }
                    cacheFile.writeText(pre)
                    loadedPlayerId = null
                }

                if (loadedPlayerId != prep.playerId || webView == null) {
                    try {
                        loadPreprocessedInWebView(prep.playerId, cacheFile.readText())
                    } catch (e: Exception) {
                        cacheFile.delete()
                        throw e
                    }
                }

                evaluateBatch(prep.ns, prep.sigs)
            } finally {
                bridgePayloadBaseJs = ""
                bridgePayloadSolverJs = ""
                scheduleIdleTeardown()
            }
        }

    private suspend fun preprocessInWebView(prep: AndroidTvWatchPrep): String {
        val deferred = CompletableDeferred<String>()
        activePreprocessDeferred = deferred
        bridgePayloadBaseJs = prep.playerJs
        bridgePayloadSolverJs = buildBootstrapJs(prep.solverLibJs, prep.solverCoreJs)
        ensureWebViewReady()

        mainHandler.post {
            val wv = webView ?: return@post
            wv.evaluateJavascript(
                """
                (function() {
                    try {
                        var solverSrc = window._tvBridge.getSolverJs();
                        eval(solverSrc);
                        var baseJs = window._tvBridge.getBaseJs();
                        var out = _jscFn({
                            type: "player",
                            player: baseJs,
                            requests: [
                                { type: "n", challenges: [] },
                                { type: "sig", challenges: [] }
                            ],
                            output_preprocessed: true
                        });
                        if (!out || out.type !== "result" || !out.preprocessed_player) {
                            window._tvBridge.onPreprocessError((out && out.error) ? out.error : "EJS preprocess failed");
                            return;
                        }
                        window._tvBridge.onPreprocessed(out.preprocessed_player);
                    } catch (e) {
                        window._tvBridge.onPreprocessError(String(e));
                    }
                })();
                """.trimIndent(),
                null,
            )
        }
        try {
            return withTimeout(45_000L) { deferred.await() }
        } finally {
            bridgePayloadBaseJs = ""
            bridgePayloadSolverJs = ""
            if (activePreprocessDeferred === deferred) activePreprocessDeferred = null
        }
    }

    private suspend fun loadPreprocessedInWebView(playerId: String, preprocessedJs: String) {
        val deferred = CompletableDeferred<String>()
        activePreprocessDeferred = deferred
        bridgePayloadSolverJs = preprocessedJs
        ensureWebViewReady()

        mainHandler.post {
            val wv = webView ?: return@post
            wv.evaluateJavascript(
                """
                (function() {
                    try {
                        window._r = { n: null, sig: null };
                        var pre = window._tvBridge.getSolverJs();
                        (new Function("_result", pre))(window._r);
                        if (typeof window._r.n !== "function" && typeof window._r.sig !== "function") {
                            window._tvBridge.onPreprocessError("Loaded solver exposes neither n nor sig");
                            return;
                        }
                        window._tvBridge.onPreprocessed("ok");
                    } catch (e) {
                        window._tvBridge.onPreprocessError(String(e));
                    }
                })();
                """.trimIndent(),
                null,
            )
        }
        try {
            withTimeout(15_000L) { deferred.await() }
            loadedPlayerId = playerId
        } finally {
            bridgePayloadSolverJs = ""
            if (activePreprocessDeferred === deferred) activePreprocessDeferred = null
        }
    }

    private suspend fun evaluateBatch(
        ns: List<String>,
        sigs: List<String>,
    ): Pair<Map<String, String>, Map<String, String>> {
        val deferred = CompletableDeferred<Pair<Map<String, String>, Map<String, String>>>()
        activeDeferred = deferred

        val nsJson = JSONArray(ns).toString()
        val sigsJson = JSONArray(sigs).toString()
        mainHandler.post {
            val wv = webView ?: return@post
            wv.evaluateJavascript(
                """
                (function() {
                    try {
                        var ns = $nsJson;
                        var sigs = $sigsJson;
                        var nOut = {};
                        var sigOut = {};
                        if (typeof window._r.n === "function") {
                            for (var i = 0; i < ns.length; i++) {
                                nOut[ns[i]] = window._r.n(ns[i]);
                            }
                        }
                        if (typeof window._r.sig === "function") {
                            for (var j = 0; j < sigs.length; j++) {
                                sigOut[sigs[j]] = window._r.sig(sigs[j]);
                            }
                        }
                        window._tvBridge.onSolved(JSON.stringify({ n: nOut, sig: sigOut }));
                    } catch (e) {
                        window._tvBridge.onSolveError(String(e));
                    }
                })();
                """.trimIndent(),
                null,
            )
        }
        return withTimeout(15_000L) { deferred.await() }
    }

    @SuppressLint("SetJavaScriptEnabled")
    private suspend fun ensureWebViewReady() {
        if (webView != null) return
        val ready = CompletableDeferred<Unit>()
        var createdWv: WebView? = null
        mainHandler.post {
            if (webView != null) {
                ready.complete(Unit)
                return@post
            }
            val wv = WebView(appContext)
            wv.settings.javaScriptEnabled = true
            wv.addJavascriptInterface(Bridge(), "_tvBridge")
            wv.webViewClient = object : WebViewClient() {
                override fun onPageFinished(view: WebView?, url: String?) {
                    webView = view
                    if (!ready.isCompleted) ready.complete(Unit)
                }
            }
            createdWv = wv
            wv.loadDataWithBaseURL("https://www.youtube.com/", "<!doctype html><html><body></body></html>", "text/html", "utf-8", null)
        }
        try {
            withTimeout(10_000L) { ready.await() }
        } catch (e: Exception) {
            mainHandler.post {
                createdWv?.stopLoading()
                createdWv?.destroy()
                webView = null
            }
            throw e
        }
    }

    private fun scheduleIdleTeardown() {
        idleJob?.cancel()
        idleJob = scope.launch {
            delay(90_000L)
            mutex.withLock { releaseInternal() }
        }
    }

    fun release() {
        idleJob?.cancel()
        releaseInternal()
    }

    private fun releaseInternal() {
        loadedPlayerId = null
        bridgePayloadBaseJs = ""
        bridgePayloadSolverJs = ""
        mainHandler.post {
            webView?.let { wv ->
                wv.stopLoading()
                wv.loadUrl("about:blank")
                wv.clearHistory()
                wv.removeJavascriptInterface("_tvBridge")
                wv.removeAllViews()
                wv.destroy()
            }
            webView = null
        }
    }

    private inner class Bridge {
        @JavascriptInterface
        fun getBaseJs(): String = bridgePayloadBaseJs

        @JavascriptInterface
        fun getSolverJs(): String = bridgePayloadSolverJs

        @JavascriptInterface
        fun onPreprocessed(result: String) {
            activePreprocessDeferred?.takeIf { !it.isCompleted }?.complete(result)
        }

        @JavascriptInterface
        fun onPreprocessError(err: String) {
            activePreprocessDeferred?.takeIf { !it.isCompleted }?.completeExceptionally(IllegalStateException(err))
        }

        @JavascriptInterface
        fun onSolved(json: String) {
            try {
                val root = JSONObject(json)
                val nObj = root.optJSONObject("n")
                val sigObj = root.optJSONObject("sig")
                val nMap = HashMap<String, String>()
                val sigMap = HashMap<String, String>()
                if (nObj != null) {
                    val keys = nObj.keys()
                    while (keys.hasNext()) {
                        val k = keys.next()
                        nMap[k] = nObj.getString(k)
                    }
                }
                if (sigObj != null) {
                    val keys = sigObj.keys()
                    while (keys.hasNext()) {
                        val k = keys.next()
                        sigMap[k] = sigObj.getString(k)
                    }
                }
                activeDeferred?.takeIf { !it.isCompleted }?.complete(nMap to sigMap)
            } catch (e: Exception) {
                activeDeferred?.takeIf { !it.isCompleted }?.completeExceptionally(e)
            }
        }

        @JavascriptInterface
        fun onSolveError(err: String) {
            activeDeferred?.takeIf { !it.isCompleted }?.completeExceptionally(IllegalStateException(err))
        }
    }

    private fun buildBootstrapJs(lib: String, core: String): String = """
        if (typeof globalThis.structuredClone !== "function") {
            globalThis.structuredClone = function _sc(v) {
                if (v === null || typeof v !== "object") return v;
                if (v instanceof RegExp) return new RegExp(v.source, v.flags);
                if (v instanceof Date) return new Date(v.getTime());
                if (Array.isArray(v)) return v.map(_sc);
                var o = {};
                for (var k in v) { if (Object.prototype.hasOwnProperty.call(v, k)) o[k] = _sc(v[k]); }
                return o;
            };
        }
        $lib
        var _ejsLib = (typeof lib === "object" && lib && lib.lib) ? lib.lib : lib;
        Object.assign(globalThis, _ejsLib);
        globalThis.require = function(name) {
            if (_ejsLib && _ejsLib[name]) return _ejsLib[name];
            throw new Error("Dynamic require of " + name + " is not supported");
        };
        $core
        var _jscFn = (typeof jsc === "function") ? jsc : (jsc && jsc.default);
    """.trimIndent()
}
