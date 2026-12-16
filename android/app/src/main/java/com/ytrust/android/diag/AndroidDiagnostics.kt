package com.ytrust.android.diag

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.Build
import android.os.Debug
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.webkit.WebView
import coil3.SingletonImageLoader
import com.ytrust.android.BuildConfig
import com.ytrust.android.data.AppNetwork
import com.ytrust.android.data.YtRepository
import com.ytrust.android.player.YtPlayerController
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.io.PrintWriter
import java.io.StringWriter
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong
import kotlin.math.max

enum class HealthLevel { OK, INFO, WARN, ERROR }

data class HealthCheckItem(
    val name: String,
    val status: String,
    val detail: String,
    val level: HealthLevel,
)

data class AndroidCacheUsage(
    val mediaCacheBytes: Long = 0L,
    val imageCacheBytes: Long = 0L,
    val feedAndConfigBytes: Long = 0L,
    val tvEjsBytes: Long = 0L,
    val webViewBytes: Long = 0L,
    val logsBytes: Long = 0L,
    val totalBytes: Long = 0L,
    val hangLogLines: Int = 0,
    val crashLogExists: Boolean = false,
)

data class RuntimeMemoryStats(
    val jvmUsedBytes: Long,
    val jvmMaxBytes: Long,
    val nativeHeapBytes: Long,
    val rssBytes: Long,
    val threadCount: Int,
)

data class AndroidDiagnosticsSnapshot(
    val checkedAtUtc: String,
    val checks: List<HealthCheckItem>,
    val cache: AndroidCacheUsage,
    val memory: RuntimeMemoryStats,
    val networkTransport: String,
    val activeSourceLabel: String,
    val activeQualityLabel: String,
    val rebufferCount: Int,
    val stallCount: Int,
    val lastStartupMs: Long,
    val lastPlaybackError: String?,
    val webConfigSummary: String,
    val signedIn: Boolean,
    val tvLinked: Boolean,
    val recentLogs: String,
)

object AndroidDiagnostics {
    private val rebufferCounter = AtomicInteger(0)
    private val stallCounter = AtomicInteger(0)
    private val lastStartupMsRef = AtomicLong(0L)

    @Volatile
    var lastPlaybackError: String? = null
        private set

    @Volatile
    private var crashHandlerInstalled = false

    @Volatile
    private var watchdogStarted = false

    @Volatile
    private var appFilesDir: File? = null

    fun installHandlers(context: Context) {
        val appCtx = context.applicationContext
        appFilesDir = appCtx.filesDir

        if (!crashHandlerInstalled) {
            crashHandlerInstalled = true
            val prev = Thread.getDefaultUncaughtExceptionHandler()
            Thread.setDefaultUncaughtExceptionHandler { thread, throwable ->
                runCatching {
                    val sw = StringWriter()
                    throwable.printStackTrace(PrintWriter(sw))
                    val crashFile = File(appCtx.filesDir, "crash.log")
                    val report = buildString {
                        appendLine("YT-Rust Android crash at ${utcNow()}")
                        appendLine("Version: ${BuildConfig.VERSION_NAME} (API ${Build.VERSION.SDK_INT}, ABI=${Build.SUPPORTED_ABIS.firstOrNull()})")
                        appendLine("Thread: ${thread.name}")
                        appendLine(sw.toString())
                    }
                    crashFile.writeText(report.take(64 * 1024))
                }
                prev?.uncaughtException(thread, throwable)
            }
        }

        if (!watchdogStarted) {
            watchdogStarted = true
            startMainLooperWatchdog(appCtx.filesDir)
        }
    }

    private fun startMainLooperWatchdog(filesDir: File) {
        val mainHandler = Handler(Looper.getMainLooper())
        val thread = Thread {
            val pong = AtomicLong(0L)
            while (!Thread.currentThread().isInterrupted) {
                val pingSeq = SystemClock.uptimeMillis()
                mainHandler.post { pong.set(pingSeq) }
                try {
                    Thread.sleep(3200L)
                } catch (_: InterruptedException) {
                    break
                }
                if (pong.get() != pingSeq) {
                    appendHangLine(filesDir, "Main thread stalled > 3.2s")
                    try {
                        Thread.sleep(3000L)
                    } catch (_: InterruptedException) {
                        break
                    }
                }
            }
        }.apply {
            name = "yt-main-watchdog"
            isDaemon = true
        }
        thread.start()
    }

    fun recordRebuffer(repository: YtRepository?, videoId: String, reason: String) {
        val count = rebufferCounter.incrementAndGet()
        repository?.appendAppLog("WARN", "Playback", "Rebuffer #$count ($videoId): $reason")
    }

    fun recordBufferingStall(context: Context, repository: YtRepository?, videoId: String, detail: String) {
        stallCounter.incrementAndGet()
        appendHangLine(context.applicationContext.filesDir, "Buffering stall ($videoId): $detail")
        repository?.appendAppLog("WARN", "Stall", "Buffering stall ($videoId): $detail")
    }

    fun recordStartupLatency(ms: Long) {
        lastStartupMsRef.set(ms)
    }

    fun recordPlaybackError(repository: YtRepository?, msg: String) {
        lastPlaybackError = msg
        repository?.appendAppLog("ERROR", "Player", msg)
    }

    private fun appendHangLine(filesDir: File, msg: String) {
        runCatching {
            val f = File(filesDir, "hang.log")
            val existing = if (f.exists()) f.readLines().takeLast(200) else emptyList()
            val updated = existing + "[${utcNow()}] $msg"
            f.writeText(updated.joinToString("\n") + "\n")
        }
    }

    fun sampleMemory(): RuntimeMemoryStats {
        val rt = Runtime.getRuntime()
        val jvmUsed = max(0L, rt.totalMemory() - rt.freeMemory())
        val jvmMax = rt.maxMemory()
        val nativeHeap = Debug.getNativeHeapAllocatedSize()
        val rss = readProcRssBytes()
        val threads = Thread.activeCount()
        return RuntimeMemoryStats(jvmUsed, jvmMax, nativeHeap, rss, threads)
    }

    private fun readProcRssBytes(): Long {
        return runCatching {
            val parts = File("/proc/self/statm").readText().trim().split(Regex("\\s+"))
            val pages = parts.getOrNull(1)?.toLongOrNull() ?: 0L
            pages * 4096L
        }.getOrDefault(0L)
    }

    fun detectNetworkTransport(context: Context): String {
        val cm = context.applicationContext.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
            ?: return "Unknown"
        val net = cm.activeNetwork ?: return "Offline"
        val caps = cm.getNetworkCapabilities(net) ?: return "Offline"
        val transport = when {
            caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> "Wi-Fi"
            caps.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> "Cellular"
            caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) -> "Ethernet"
            caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN) -> "VPN"
            else -> "Connected"
        }
        val validated = caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)
        return if (validated) transport else "$transport (Unvalidated)"
    }

    suspend fun collectSnapshot(
        context: Context,
        repository: YtRepository,
        playerController: YtPlayerController,
    ): AndroidDiagnosticsSnapshot = withContext(Dispatchers.IO) {
        val appCtx = context.applicationContext
        val mem = sampleMemory()
        val net = detectNetworkTransport(appCtx)
        val pState = playerController.state.value
        val signedIn = repository.isSignedIn()
        val tvLinked = runCatching { repository.isTvLinked() }.getOrDefault(false)
        val webCfgSummary = runCatching { repository.getWebConfigSummary() }.getOrDefault("Unavailable")
        val sbPingMs = runCatching { repository.pingSponsorBlockMs() }.getOrNull()
        val recentLogs = runCatching { repository.readRecentAppLogs(160) }.getOrDefault("")

        val webViewPkg = runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                WebView.getCurrentWebViewPackage()?.let { "${it.packageName} ${it.versionName ?: ""}".trim() }
            } else {
                null
            }
        }.getOrNull()

        val checks = buildList {
            val engineStatus = when {
                pState.watchError != null -> "Error" to HealthLevel.ERROR
                pState.isPlaying && pState.audioOnlyMode -> "Audio-only" to HealthLevel.OK
                pState.isPlaying -> "Playing" to HealthLevel.OK
                pState.isBuffering -> "Buffering" to HealthLevel.WARN
                pState.activeVideo != null -> "Paused" to HealthLevel.INFO
                else -> "Standby" to HealthLevel.INFO
            }
            val activeQ = pState.qualities.firstOrNull { it.id == pState.selectedQualityId }?.label ?: "Auto"
            val sourceLabel = pState.watchData?.playerClientLabel ?: "None"
            add(
                HealthCheckItem(
                    name = "Media3 / ExoPlayer",
                    status = engineStatus.first,
                    detail = "$sourceLabel · $activeQ · startup ${lastStartupMsRef.get()} ms",
                    level = engineStatus.second,
                ),
            )
            add(
                HealthCheckItem(
                    name = "WebView / PO Token",
                    status = if (webViewPkg != null) "Available" else "Missing",
                    detail = webViewPkg ?: "No system WebView package found",
                    level = if (webViewPkg != null) HealthLevel.OK else HealthLevel.WARN,
                ),
            )
            add(
                HealthCheckItem(
                    name = "InnerTube & Auth",
                    status = if (signedIn) "Signed in" else "Guest",
                    detail = "$webCfgSummary · TV Link: ${if (tvLinked) "Linked" else "Off"}",
                    level = HealthLevel.INFO,
                ),
            )
            add(
                HealthCheckItem(
                    name = "SponsorBlock API",
                    status = if (sbPingMs != null) "Reachable" else "Unreachable",
                    detail = if (sbPingMs != null) "${sbPingMs} ms" else "Timed out or offline",
                    level = if (sbPingMs != null) HealthLevel.OK else HealthLevel.WARN,
                ),
            )
            add(
                HealthCheckItem(
                    name = "Network",
                    status = net,
                    detail = "Rebuffers: ${rebufferCounter.get()} · Stalls: ${stallCounter.get()}",
                    level = if (net == "Offline") HealthLevel.ERROR else HealthLevel.INFO,
                ),
            )
        }

        val filesDir = appCtx.filesDir
        val cacheDir = appCtx.cacheDir
        val mediaBytes = AppNetwork.getMediaCacheBytes(appCtx)
        val imageBytes = AppNetwork.dirSizeBytes(File(cacheDir, "image_cache"))
        val feedBytes = listOf(
            "home_cache.json",
            "notif_cache.json",
            "history_cache.json",
            "web_config_cache.json",
            "player_sts.txt",
        ).sumOf { File(filesDir, it).let { f -> if (f.exists()) f.length() else 0L } }
        val tvEjsBytes = AppNetwork.dirSizeBytes(File(filesDir, "tv_ejs_cache")) +
            AppNetwork.dirSizeBytes(File(filesDir, "ejs"))
        val webViewBytes = appCtx.dataDir?.let { d ->
            AppNetwork.dirSizeBytes(File(d, "app_webview"))
        } ?: 0L
        val rustLogBytes = runCatching { repository.getLogFileSize() }.getOrDefault(0L)
        val hangFile = File(filesDir, "hang.log")
        val crashFile = File(filesDir, "crash.log")
        val hangLines = if (hangFile.exists()) hangFile.readLines().count { it.isNotBlank() } else 0
        val extraLogBytes = (if (hangFile.exists()) hangFile.length() else 0L) +
            (if (crashFile.exists()) crashFile.length() else 0L)
        val totalLogs = rustLogBytes + extraLogBytes

        val cacheUsage = AndroidCacheUsage(
            mediaCacheBytes = mediaBytes,
            imageCacheBytes = imageBytes,
            feedAndConfigBytes = feedBytes,
            tvEjsBytes = tvEjsBytes,
            webViewBytes = webViewBytes,
            logsBytes = totalLogs,
            totalBytes = mediaBytes + imageBytes + feedBytes + tvEjsBytes + webViewBytes + totalLogs,
            hangLogLines = hangLines,
            crashLogExists = crashFile.exists(),
        )

        AndroidDiagnosticsSnapshot(
            checkedAtUtc = utcNow(),
            checks = checks,
            cache = cacheUsage,
            memory = mem,
            networkTransport = net,
            activeSourceLabel = pState.watchData?.playerClientLabel ?: "Standby",
            activeQualityLabel = pState.qualities.firstOrNull { it.id == pState.selectedQualityId }?.label ?: "Auto",
            rebufferCount = rebufferCounter.get(),
            stallCount = stallCounter.get(),
            lastStartupMs = lastStartupMsRef.get(),
            lastPlaybackError = lastPlaybackError,
            webConfigSummary = webCfgSummary,
            signedIn = signedIn,
            tvLinked = tvLinked,
            recentLogs = recentLogs,
        )
    }

    suspend fun clearTempCaches(context: Context): Long = withContext(Dispatchers.IO) {
        val appCtx = context.applicationContext
        var freed = AppNetwork.getMediaCacheBytes(appCtx)
        AppNetwork.clearMediaCache(appCtx)

        runCatching {
            val loader = SingletonImageLoader.get(appCtx)
            freed += loader.diskCache?.size ?: 0L
            loader.diskCache?.clear()
            loader.memoryCache?.clear()
        }

        val filesDir = appCtx.filesDir
        for (name in listOf("home_cache.json", "notif_cache.json", "history_cache.json", "web_config_cache.json", "player_sts.txt")) {
            val f = File(filesDir, name)
            if (f.exists()) {
                freed += f.length()
                f.delete()
            }
        }
        freed
    }

    suspend fun clearAllLogs(context: Context, repository: YtRepository) = withContext(Dispatchers.IO) {
        val filesDir = context.applicationContext.filesDir
        File(filesDir, "hang.log").delete()
        File(filesDir, "crash.log").delete()
        repository.clearAppLogs()
    }

    fun readCrashLog(context: Context): String? {
        val f = File(context.applicationContext.filesDir, "crash.log")
        return if (f.exists()) runCatching { f.readText() }.getOrNull() else null
    }

    fun buildReport(snapshot: AndroidDiagnosticsSnapshot): String = buildString {
        appendLine("yt-rust-android v${BuildConfig.VERSION_NAME} (Android ${Build.VERSION.RELEASE} API ${Build.VERSION.SDK_INT} / ${Build.SUPPORTED_ABIS.firstOrNull()})")
        appendLine("Checked at: ${snapshot.checkedAtUtc}")
        appendLine()
        appendLine("[Runtime & Memory]")
        appendLine("Network: ${snapshot.networkTransport}")
        appendLine("Active source: ${snapshot.activeSourceLabel} (${snapshot.activeQualityLabel})")
        appendLine("Startup latency: ${snapshot.lastStartupMs} ms · Rebuffers: ${snapshot.rebufferCount} · Stalls: ${snapshot.stallCount}")
        snapshot.lastPlaybackError?.let { appendLine("Last playback error: $it") }
        appendLine("JVM Heap: ${formatBytes(snapshot.memory.jvmUsedBytes)} / ${formatBytes(snapshot.memory.jvmMaxBytes)}")
        appendLine("Native Heap: ${formatBytes(snapshot.memory.nativeHeapBytes)} · Process RSS: ${formatBytes(snapshot.memory.rssBytes)} · Threads: ${snapshot.memory.threadCount}")
        appendLine()
        appendLine("[Health Checks]")
        snapshot.checks.forEach { c ->
            appendLine("- ${c.name}: ${c.status} (${c.detail})")
        }
        appendLine()
        appendLine("[Cache & Storage]")
        appendLine("Media cache: ${formatBytes(snapshot.cache.mediaCacheBytes)}")
        appendLine("Image cache: ${formatBytes(snapshot.cache.imageCacheBytes)}")
        appendLine("Feed/Config cache: ${formatBytes(snapshot.cache.feedAndConfigBytes)}")
        appendLine("TV EJS cache: ${formatBytes(snapshot.cache.tvEjsBytes)}")
        appendLine("WebView data: ${formatBytes(snapshot.cache.webViewBytes)}")
        appendLine("Logs: ${formatBytes(snapshot.cache.logsBytes)} (hang=${snapshot.cache.hangLogLines}, crash=${snapshot.cache.crashLogExists})")
        appendLine("Total tracked: ${formatBytes(snapshot.cache.totalBytes)}")
        if (snapshot.recentLogs.isNotBlank()) {
            appendLine()
            appendLine("[Recent app.log]")
            appendLine(snapshot.recentLogs.trimEnd())
        }
    }

    fun formatBytes(bytes: Long): String {
        val b = max(0L, bytes).toDouble()
        return when {
            b >= 1024.0 * 1024.0 * 1024.0 -> String.format(Locale.US, "%.2f GB", b / (1024.0 * 1024.0 * 1024.0))
            b >= 1024.0 * 1024.0 -> String.format(Locale.US, "%.1f MB", b / (1024.0 * 1024.0))
            b >= 1024.0 -> String.format(Locale.US, "%.1f KB", b / 1024.0)
            else -> "$bytes B"
        }
    }

    private fun utcNow(): String {
        val sdf = SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss.SSS'Z'", Locale.US)
        sdf.timeZone = TimeZone.getTimeZone("UTC")
        return sdf.format(Date())
    }
}
