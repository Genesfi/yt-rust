package com.ytrust.android.data

import android.content.Context
import android.content.SharedPreferences
import android.webkit.CookieManager
import com.ytrust.android.player.AndroidPoTokenMinter
import com.ytrust.android.player.AndroidTvJscSolver
import com.ytrust.android.player.buildQualityOptions
import com.ytrust.android.player.defaultWatchQuality
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import uniffi.yt_core_ffi.AndroidAccountInfo
import uniffi.yt_core_ffi.AndroidAiCutAnalysisResult
import uniffi.yt_core_ffi.AndroidAiCutConfig
import uniffi.yt_core_ffi.AndroidAiCutPreset
import uniffi.yt_core_ffi.AndroidAiProvider
import uniffi.yt_core_ffi.AndroidAutoCutConfig
import uniffi.yt_core_ffi.AndroidAutoCutMode
import uniffi.yt_core_ffi.AndroidAutoCutPreset
import uniffi.yt_core_ffi.AndroidChannelPage
import uniffi.yt_core_ffi.AndroidCommentPage
import uniffi.yt_core_ffi.AndroidCutSegment
import uniffi.yt_core_ffi.AndroidDeArrowBranding
import uniffi.yt_core_ffi.AndroidFeedPage
import uniffi.yt_core_ffi.AndroidHistoryPage
import uniffi.yt_core_ffi.AndroidRelatedPage
import uniffi.yt_core_ffi.AndroidUpNextFilterMode
import uniffi.yt_core_ffi.AndroidLiveChatEmote
import uniffi.yt_core_ffi.AndroidLiveChatPage
import uniffi.yt_core_ffi.AndroidLiveChatPollAction
import uniffi.yt_core_ffi.AndroidMixPage
import uniffi.yt_core_ffi.AndroidNotificationsPage
import uniffi.yt_core_ffi.AndroidPlaylistOption
import uniffi.yt_core_ffi.AndroidPlaylistPage
import uniffi.yt_core_ffi.AndroidPlaylistPrivacy
import uniffi.yt_core_ffi.AndroidPlaylistSummary
import uniffi.yt_core_ffi.AndroidSearchFilter
import uniffi.yt_core_ffi.AndroidSearchPage
import uniffi.yt_core_ffi.AndroidSearchSuggestion
import uniffi.yt_core_ffi.AndroidShortsFeedMode
import uniffi.yt_core_ffi.AndroidShortsPage
import uniffi.yt_core_ffi.AndroidSponsorCategory
import uniffi.yt_core_ffi.AndroidSponsorSegment
import uniffi.yt_core_ffi.AndroidSubscribedChannel
import uniffi.yt_core_ffi.AndroidTranscriptCue
import uniffi.yt_core_ffi.AndroidTvDeviceCode
import uniffi.yt_core_ffi.AndroidTvPollStatus
import uniffi.yt_core_ffi.AndroidVideoItem
import uniffi.yt_core_ffi.AndroidWatchData
import uniffi.yt_core_ffi.AndroidWatchtimeHandle
import uniffi.yt_core_ffi.YtAndroidClient
import uniffi.yt_core_ffi.buildSilenceCuts
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONArray
import org.json.JSONObject
import java.security.MessageDigest
import java.util.Locale
import kotlin.math.abs

internal const val DIRECT_TV_SOURCE = "InnerTube (TV OAuth) Direct"

class YtRepository(context: Context) {
    private val appContext = context.applicationContext
    private val prefs: SharedPreferences =
        appContext.getSharedPreferences("yt_rust_prefs", Context.MODE_PRIVATE)
    private val secureStore = SecureSessionStore(appContext)
    private val feedCache = FeedCacheStore(appContext.filesDir)

    val client: YtAndroidClient by lazy {
        YtAndroidClient(appContext.filesDir.absolutePath)
    }

    val poTokenMinter: AndroidPoTokenMinter by lazy {
        AndroidPoTokenMinter(appContext, client)
    }

    val tvJscSolver: AndroidTvJscSolver by lazy {
        AndroidTvJscSolver(appContext)
    }

    private val bgScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val accountMutex = Mutex()
    @Volatile private var generation = 0L

    private fun cacheForAccount(start: Long, write: () -> Unit) {
        bgScope.launch {
            accountMutex.withLock {
                if (start == generation) write()
            }
        }
    }

    private val initMutex = Mutex()

    @Volatile
    private var initialized = false

    @Volatile
    private var cachedAiConfig: AndroidAiCutConfig? = null

    private val _recentWatchedVideos = MutableStateFlow<List<AndroidVideoItem>>(emptyList())
    val recentWatchedVideos: StateFlow<List<AndroidVideoItem>> = _recentWatchedVideos.asStateFlow()

    private val _remoteSearchHistory = MutableStateFlow<List<AndroidSearchSuggestion>>(emptyList())
    val remoteSearchHistory: StateFlow<List<AndroidSearchSuggestion>> = _remoteSearchHistory.asStateFlow()
    private val searchHistoryLock = Any()
    private val searchDeleteUrls = LinkedHashMap<String, String>()
    private val removedSearchQueries = HashSet<String>()

    @Volatile
    private var lastSearchHistorySyncMs: Long = 0L

    fun recordLocalWatchHistory(video: AndroidVideoItem) {
        if (video.id.isBlank() || video.isShort) return
        val updated = (listOf(video) + _recentWatchedVideos.value.filterNot { it.id == video.id }).take(20)
        _recentWatchedVideos.value = updated
        cacheForAccount(generation) {
            val cached = feedCache.loadHistory()
            val merged = (listOf(video) + cached.filterNot { it.id == video.id }).take(40)
            feedCache.saveHistory(merged)
        }
    }

    suspend fun loadCachedHistory(): List<AndroidVideoItem> = withContext(Dispatchers.IO) {
        val disk = feedCache.loadHistory()
        val local = _recentWatchedVideos.value
        if (local.isEmpty()) {
            disk
        } else {
            (local + disk).distinctBy { it.id }
        }
    }

    fun prewarmInBackground() {
        bgScope.launch {
            runCatching { ensureInitialized() }
            runCatching { cachedAiConfig = getAiCutConfig() }
        }
    }

    private suspend fun ensureInitialized() {
        if (initialized) return
        initMutex.withLock {
            if (!initialized) {
                val savedRegion = prefs.getString("region_gl", null)
                    ?: Locale.getDefault().country.takeIf { it.length == 2 }
                    ?: "US"
                val savedLocale = prefs.getString("locale_code", null)
                    ?: Locale.getDefault().language.takeIf { it == "id" || it == "en" }
                    ?: "en"
                client.setRegion(savedRegion)
                client.setLocale(savedLocale)

                val encryptedCookie = secureStore.loadCookie()
                if (!encryptedCookie.isNullOrBlank() && !client.isSignedIn()) {
                    client.setSessionCookie(encryptedCookie, savedIndex(), savedPageId())
                }
                initialized = true
            }
        }
    }

    fun getRegion(): String =
        prefs.getString("region_gl", Locale.getDefault().country.takeIf { it.length == 2 } ?: "US")
            ?: "US"

    suspend fun setRegion(gl: String) = withContext(Dispatchers.IO) {
        prefs.edit().putString("region_gl", gl).apply()
        client.setRegion(gl)
    }

    fun setThemeMode(mode: String) {
        prefs.edit().putString("theme_mode", mode).apply()
    }

    fun getThemeMode(): String = prefs.getString("theme_mode", "dark") ?: "dark"

    fun getUpdateChannel(): String =
        if (prefs.getString("update_channel", "stable") == "beta") "beta" else "stable"

    fun setUpdateChannel(channel: String) {
        val norm = if (channel == "beta") "beta" else "stable"
        prefs.edit().putString("update_channel", norm).apply()
    }

    fun getLastUpdateCheckMs(): Long = prefs.getLong("last_update_check_ms", 0L)

    fun setLastUpdateCheckMs(ms: Long) {
        prefs.edit().putLong("last_update_check_ms", ms).apply()
    }

    fun getDismissedUpdateKey(): String? = prefs.getString("dismissed_update_key", null)

    fun setDismissedUpdateKey(key: String?) {
        if (key.isNullOrBlank()) {
            prefs.edit().remove("dismissed_update_key").apply()
        } else {
            prefs.edit().putString("dismissed_update_key", key).apply()
        }
    }

    fun isBackgroundPlaybackEnabled(): Boolean =
        prefs.getBoolean("background_playback", true)

    fun setBackgroundPlaybackEnabled(enabled: Boolean) {
        prefs.edit().putBoolean("background_playback", enabled).apply()
    }

    fun isAutoplayEnabled(): Boolean =
        prefs.getBoolean("autoplay_enabled", true)

    fun setAutoplayEnabled(enabled: Boolean) {
        prefs.edit().putBoolean("autoplay_enabled", enabled).apply()
    }

    fun isHideShortsEnabled(): Boolean =
        prefs.getBoolean("hide_shorts", false)

    fun setHideShortsEnabled(enabled: Boolean) {
        prefs.edit().putBoolean("hide_shorts", enabled).apply()
    }

    fun getSpoilerKeywords(): List<String> =
        parseSpoilerKeywords(prefs.getString("spoiler_keywords", "").orEmpty())

    fun setSpoilerKeywords(keywords: List<String>) {
        prefs.edit().putString("spoiler_keywords", formatSpoilerKeywords(keywords)).apply()
    }

    fun getContentFilterSettings(): ContentFilterSettings = ContentFilterSettings(
        hideShorts = isHideShortsEnabled(),
        spoilerKeywords = getSpoilerKeywords(),
    )

    fun filterVideos(
        items: List<AndroidVideoItem>,
        respectHideShorts: Boolean = true,
    ): List<AndroidVideoItem> = filterVideoItems(items, getContentFilterSettings(), respectHideShorts)

    private fun filterFeedPage(page: AndroidFeedPage): AndroidFeedPage {
        val filtered = filterVideos(page.items)
        return if (filtered.size == page.items.size) page else page.copy(items = filtered)
    }

    private fun filterSearchPage(page: AndroidSearchPage): AndroidSearchPage {
        val filtered = filterVideos(page.items)
        return if (filtered.size == page.items.size) page else page.copy(items = filtered)
    }

    fun getUpNextFilterMode(): AndroidUpNextFilterMode =
        when (prefs.getString("up_next_filter_mode", "all")) {
            "from_channel" -> AndroidUpNextFilterMode.FROM_CHANNEL
            "related" -> AndroidUpNextFilterMode.RELATED
            "for_you" -> AndroidUpNextFilterMode.FOR_YOU
            else -> AndroidUpNextFilterMode.ALL
        }

    fun setUpNextFilterMode(mode: AndroidUpNextFilterMode) {
        val key = when (mode) {
            AndroidUpNextFilterMode.FROM_CHANNEL -> "from_channel"
            AndroidUpNextFilterMode.RELATED -> "related"
            AndroidUpNextFilterMode.FOR_YOU -> "for_you"
            AndroidUpNextFilterMode.ALL -> "all"
        }
        prefs.edit().putString("up_next_filter_mode", key).apply()
    }

    fun getPreferredMaxQuality(): Int =
        prefs.getInt("preferred_max_quality", 1080)

    fun setPreferredMaxQuality(maxHeight: Int) {
        prefs.edit().putInt("preferred_max_quality", maxHeight).apply()
    }

    fun getLocale(): String =
        prefs.getString("locale_code", null)
            ?: Locale.getDefault().language.takeIf { it == "id" || it == "en" }
            ?: "en"

    suspend fun setLocale(code: String) = withContext(Dispatchers.IO) {
        prefs.edit().putString("locale_code", code).apply()
        client.setLocale(code)
    }

    fun isSponsorBlockEnabled(): Boolean =
        prefs.getBoolean("sponsorblock_enabled", true)

    fun setSponsorBlockEnabled(enabled: Boolean) {
        prefs.edit().putBoolean("sponsorblock_enabled", enabled).apply()
    }

    fun isSponsorAutoSkip(): Boolean =
        prefs.getBoolean("sponsorblock_autoskip", true)

    fun setSponsorAutoSkip(autoSkip: Boolean) {
        prefs.edit().putBoolean("sponsorblock_autoskip", autoSkip).apply()
    }

    fun isSponsorShowUndo(): Boolean =
        prefs.getBoolean("sponsorblock_show_undo", true)

    fun setSponsorShowUndo(show: Boolean) {
        prefs.edit().putBoolean("sponsorblock_show_undo", show).apply()
    }

    fun getSponsorCategoryAction(cat: AndroidSponsorCategory): String {
        val defaultAction = when (cat) {
            AndroidSponsorCategory.SPONSOR,
            AndroidSponsorCategory.SELF_PROMO,
            AndroidSponsorCategory.INTERACTION,
            AndroidSponsorCategory.INTRO,
            AndroidSponsorCategory.OUTRO, -> "auto"
            AndroidSponsorCategory.PREVIEW,
            AndroidSponsorCategory.MUSIC_OFFTOPIC, -> "manual"
            AndroidSponsorCategory.FILLER,
            AndroidSponsorCategory.HIGHLIGHT, -> "seekbar"
        }
        val stored = prefs.getString("sb_cat_${cat.name.lowercase()}", null)
        val valid = stored in setOf("auto", "manual", "seekbar", "off")
        val raw = if (valid && stored != null) stored else defaultAction
        return if (cat == AndroidSponsorCategory.HIGHLIGHT && (raw == "auto" || raw == "manual")) {
            "seekbar"
        } else {
            raw
        }
    }

    fun setSponsorCategoryAction(cat: AndroidSponsorCategory, action: String) {
        val norm = when {
            cat == AndroidSponsorCategory.HIGHLIGHT && (action == "auto" || action == "manual") -> "seekbar"
            action in setOf("auto", "manual", "seekbar", "off") -> action
            else -> "auto"
        }
        prefs.edit().putString("sb_cat_${cat.name.lowercase()}", norm).apply()
    }

    fun effectiveSponsorAction(cat: AndroidSponsorCategory): String {
        val raw = getSponsorCategoryAction(cat)
        return if (raw == "auto" && !isSponsorAutoSkip()) "manual" else raw
    }

    fun getSeekStepSeconds(): Int =
        prefs.getInt("seek_step_secs", 10).coerceIn(5, 30)

    fun setSeekStepSeconds(seconds: Int) {
        prefs.edit().putInt("seek_step_secs", seconds.coerceIn(5, 30)).apply()
    }

    fun isDeArrowEnabled(): Boolean =
        prefs.getBoolean("dearrow_enabled", false)

    fun setDeArrowEnabled(enabled: Boolean) {
        prefs.edit().putBoolean("dearrow_enabled", enabled).apply()
    }

    fun isAutoCutDefaultEnabled(): Boolean =
        getAutoCutRunMode() != "off"

    fun setAutoCutDefaultEnabled(enabled: Boolean) {
        setAutoCutRunMode(if (enabled) "all" else "off")
    }

    /** Matches Desktop AutoRunMode: "off", "queue", or "all". */
    fun getAutoCutRunMode(): String {
        val stored = prefs.getString("autocut_run_mode", null)
        if (stored == "off" || stored == "queue" || stored == "all") return stored
        return if (prefs.getBoolean("autocut_default_enabled", false)) "all" else "off"
    }

    fun setAutoCutRunMode(mode: String) {
        val norm = when (mode) {
            "queue", "all" -> mode
            else -> "off"
        }
        prefs.edit()
            .putString("autocut_run_mode", norm)
            .putBoolean("autocut_default_enabled", norm != "off")
            .apply()
    }

    fun isAutoRunAiCutEnabled(): Boolean =
        prefs.getBoolean("autocut_autorun_ai", true)

    fun setAutoRunAiCutEnabled(enabled: Boolean) {
        prefs.edit().putBoolean("autocut_autorun_ai", enabled).apply()
    }

    fun getAutoCutConfig(): AndroidAutoCutConfig {
        val mode = when (prefs.getString("autocut_mode", "hybrid")) {
            "fadecut" -> AndroidAutoCutMode.FADE_CUT
            else -> AndroidAutoCutMode.HYBRID
        }
        val preset = when (prefs.getString("autocut_preset", "normal")) {
            "relaxed" -> AndroidAutoCutPreset.RELAXED
            "tight" -> AndroidAutoCutPreset.TIGHT
            else -> AndroidAutoCutPreset.NORMAL
        }
        return AndroidAutoCutConfig(
            mode = mode,
            preset = preset,
            skipNonSpeechCues = prefs.getBoolean("autocut_skip_nonspeech", true),
            fadeMs = 180u,
        )
    }

    fun saveAutoCutConfig(cfg: AndroidAutoCutConfig) {
        val modeStr = if (cfg.mode == AndroidAutoCutMode.FADE_CUT) "fadecut" else "hybrid"
        val presetStr = when (cfg.preset) {
            AndroidAutoCutPreset.RELAXED -> "relaxed"
            AndroidAutoCutPreset.TIGHT -> "tight"
            AndroidAutoCutPreset.NORMAL -> "normal"
        }
        prefs.edit()
            .putString("autocut_mode", modeStr)
            .putString("autocut_preset", presetStr)
            .putBoolean("autocut_skip_nonspeech", cfg.skipNonSpeechCues)
            .apply()
    }

    fun getAiCutConfig(): AndroidAiCutConfig {
        cachedAiConfig?.let { return it }
        val provider = when (prefs.getString("aicut_provider", "gemini")) {
            "openai" -> AndroidAiProvider.OPEN_AI_COMPATIBLE
            else -> AndroidAiProvider.GEMINI
        }
        val preset = when (prefs.getString("aicut_preset", "storytelling")) {
            "banter" -> AndroidAiCutPreset.SKIP_DONATIONS_AND_BANTER
            "highlights" -> AndroidAiCutPreset.HIGHLIGHTS_ONLY
            "custom" -> AndroidAiCutPreset.CUSTOM
            else -> AndroidAiCutPreset.STORYTELLING_ONLY
        }
        return AndroidAiCutConfig(
            provider = provider,
            geminiApiKey = secureStore.loadSecret("ai_gemini_key") ?: "",
            geminiModel = prefs.getString("aicut_gemini_model", null) ?: "gemini-2.5-flash",
            openaiBaseUrl = prefs.getString("aicut_openai_base_url", null) ?: "https://api.openai.com/v1",
            openaiApiKey = secureStore.loadSecret("ai_openai_key") ?: "",
            openaiModel = prefs.getString("aicut_openai_model", null) ?: "gpt-4o-mini",
            autoRotateModels = prefs.getBoolean("aicut_auto_rotate", true),
            fallbackModels = prefs.getString("aicut_fallback_models", null) ?: "",
            fallbackSecondaryProvider = prefs.getBoolean("aicut_fallback_secondary", true),
            preset = preset,
            customPrompt = prefs.getString("aicut_custom_prompt", null)
                ?: "Keep only the main storytelling parts. Cut donation readings, chat shoutouts, and off-topic banter.",
        ).also { cachedAiConfig = it }
    }

    fun saveAiCutConfig(cfg: AndroidAiCutConfig) {
        cachedAiConfig = cfg
        val provStr = if (cfg.provider == AndroidAiProvider.OPEN_AI_COMPATIBLE) "openai" else "gemini"
        val presetStr = when (cfg.preset) {
            AndroidAiCutPreset.STORYTELLING_ONLY -> "storytelling"
            AndroidAiCutPreset.SKIP_DONATIONS_AND_BANTER -> "banter"
            AndroidAiCutPreset.HIGHLIGHTS_ONLY -> "highlights"
            AndroidAiCutPreset.CUSTOM -> "custom"
        }
        prefs.edit()
            .putString("aicut_provider", provStr)
            .putString("aicut_gemini_model", cfg.geminiModel.trim())
            .putString("aicut_openai_base_url", cfg.openaiBaseUrl.trim())
            .putString("aicut_openai_model", cfg.openaiModel.trim())
            .putBoolean("aicut_auto_rotate", cfg.autoRotateModels)
            .putString("aicut_fallback_models", cfg.fallbackModels)
            .putBoolean("aicut_fallback_secondary", cfg.fallbackSecondaryProvider)
            .putString("aicut_preset", presetStr)
            .putString("aicut_custom_prompt", cfg.customPrompt)
            .apply()
        bgScope.launch {
            secureStore.saveSecret("ai_gemini_key", cfg.geminiApiKey.trim())
            secureStore.saveSecret("ai_openai_key", cfg.openaiApiKey.trim())
        }
    }

    suspend fun getAiCutConfigAsync(): AndroidAiCutConfig = withContext(Dispatchers.IO) {
        getAiCutConfig()
    }

    fun hasAiCutConfigured(): Boolean {
        val cfg = getAiCutConfig()
        val hasGemini = cfg.geminiApiKey.isNotBlank() && cfg.geminiModel.isNotBlank()
        val isLocalOpenAi = cfg.openaiBaseUrl.contains("127.0.0.1") || cfg.openaiBaseUrl.contains("localhost")
        val hasOpenAi = cfg.openaiBaseUrl.isNotBlank() && cfg.openaiModel.isNotBlank() &&
            (isLocalOpenAi || cfg.openaiApiKey.isNotBlank())
        return hasGemini || hasOpenAi
    }

    private fun clearSearchHistorySyncState() {
        synchronized(searchHistoryLock) {
            searchDeleteUrls.clear()
            removedSearchQueries.clear()
        }
        _remoteSearchHistory.value = emptyList()
        lastSearchHistorySyncMs = 0L
    }

    fun getSearchHistory(): List<String> {
        val raw = prefs.getString("search_history", "") ?: ""
        return raw.split("\n").map { it.trim() }.filter { it.isNotEmpty() }
    }

    fun addSearchHistory(query: String) {
        val trimmed = query.trim()
        if (trimmed.isEmpty()) return
        val key = trimmed.lowercase(Locale.ROOT)
        val existingDu = synchronized(searchHistoryLock) {
            removedSearchQueries.remove(key)
            searchDeleteUrls[key]
        }
        val updated = (listOf(trimmed) + getSearchHistory().filterNot {
            it.equals(trimmed, ignoreCase = true)
        }).take(30)
        prefs.edit().putString("search_history", updated.joinToString("\n")).apply()
        if (_remoteSearchHistory.value.isNotEmpty()) {
            val nextRemote = (listOf(
                AndroidSearchSuggestion(
                    query = trimmed,
                    isHistory = true,
                    deleteUrl = existingDu,
                ),
            ) + _remoteSearchHistory.value.filterNot {
                it.query.equals(trimmed, ignoreCase = true)
            }).take(30)
            _remoteSearchHistory.value = nextRemote
        }
        lastSearchHistorySyncMs = 0L
    }

    fun removeSearchHistory(query: String) {
        val trimmed = query.trim()
        val key = trimmed.lowercase(Locale.ROOT)
        synchronized(searchHistoryLock) {
            if (key.isNotEmpty()) removedSearchQueries.add(key)
            searchDeleteUrls.remove(key)
        }
        val updated = getSearchHistory().filterNot { it.equals(trimmed, ignoreCase = true) }
        prefs.edit().putString("search_history", updated.joinToString("\n")).apply()
        _remoteSearchHistory.value = _remoteSearchHistory.value.filterNot {
            it.query.equals(trimmed, ignoreCase = true)
        }
    }

    suspend fun removeSearchHistorySynced(query: String, deleteUrl: String? = null) =
        withContext(Dispatchers.IO) {
            val trimmed = query.trim()
            val key = trimmed.lowercase(Locale.ROOT)
            val resolvedDu = synchronized(searchHistoryLock) {
                if (key.isNotEmpty()) removedSearchQueries.add(key)
                deleteUrl ?: searchDeleteUrls.remove(key)
            }
            val updated = getSearchHistory().filterNot { it.equals(trimmed, ignoreCase = true) }
            prefs.edit().putString("search_history", updated.joinToString("\n")).apply()
            _remoteSearchHistory.value = _remoteSearchHistory.value.filterNot {
                it.query.equals(trimmed, ignoreCase = true)
            }
            if (!resolvedDu.isNullOrBlank()) {
                runCatching {
                    ensureInitialized()
                    if (client.isSignedIn()) {
                        client.deleteSearchHistoryItem(resolvedDu)
                    }
                }
            }
        }

    fun clearSearchHistory() {
        prefs.edit().remove("search_history").apply()
        clearSearchHistorySyncState()
    }

    fun getWatchedShortIds(): Set<String> {
        val raw = prefs.getString("watched_short_ids", "") ?: ""
        return raw.split("\n").map { it.trim() }.filter { it.isNotEmpty() }.toSet()
    }

    fun markShortWatched(videoId: String) {
        val trimmed = videoId.trim()
        if (trimmed.isEmpty()) return
        val existing = (prefs.getString("watched_short_ids", "") ?: "")
            .split("\n")
            .map { it.trim() }
            .filter { it.isNotEmpty() }
        val updated = (listOf(trimmed) + existing.filterNot { it == trimmed }).take(300)
        prefs.edit().putString("watched_short_ids", updated.joinToString("\n")).apply()
    }

    suspend fun isSignedIn(): Boolean = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.isSignedIn()
    }

    data class SavedAccountItem(
        val id: String,
        val name: String,
        val avatarUrl: String? = null,
    )

    private fun savedIndex() = secureStore.loadSecret("active_index")?.toUIntOrNull() ?: 0u

    private fun savedPageId(): String? =
        secureStore.loadSecret("active_page_id")?.takeIf { it.isNotBlank() }

    private fun accounts(): List<org.json.JSONObject> {
        val data = secureStore.loadSecret("accounts") ?: return emptyList()
        val array = org.json.JSONArray(data)
        return List(array.length()) { array.getJSONObject(it) }
    }

    private fun toSavedItem(row: org.json.JSONObject): SavedAccountItem = SavedAccountItem(
        id = row.getString("id"),
        name = row.getString("name"),
        avatarUrl = row.optString("avatar").takeIf { it.isNotBlank() },
    )

    private fun rememberAccount(
        info: AndroidAccountInfo,
        cookie: String,
        index: UInt,
        pageId: String?,
    ) {
        val id = info.channelId?.takeIf { it.isNotBlank() }
            ?: pageId?.takeIf { it.isNotBlank() }?.let { "page:$it" }
            ?: return
        val record = org.json.JSONObject().put("id", id).put("name", info.name)
            .put("cookie", cookie).put("index", index.toString())
            .put("page_id", pageId.orEmpty())
            .put("avatar", info.avatarUrl.orEmpty())
        val existing = accounts().filter { row ->
            val rowId = row.optString("id")
            val rowPageId = row.optString("page_id").takeIf { it.isNotBlank() }
            rowId != id && !(pageId != null && rowPageId == pageId && row.optString("cookie") == cookie)
        }
        val list = (listOf(record) + existing).take(10)
        secureStore.saveSecret("accounts", org.json.JSONArray(list).toString())
    }

    suspend fun savedAccounts(): List<SavedAccountItem> = withContext(Dispatchers.IO) {
        accountMutex.withLock { accounts().map(::toSavedItem) }
    }

    private fun mergeDiscoveredIntoAccounts(
        discovered: List<uniffi.yt_core_ffi.AndroidAccountOption>,
        cookie: String,
    ): List<org.json.JSONObject> {
        val current = accounts().toMutableList()
        for (opt in discovered) {
            val pageId = opt.delegatedSessionId?.takeIf { it.isNotBlank() }
            val id = opt.channelId?.takeIf { it.isNotBlank() }
                ?: pageId?.let { "page:$it" }
                ?: continue
            val existingIdx = current.indexOfFirst { row ->
                val rowId = row.optString("id")
                val rowPageId = row.optString("page_id").takeIf { it.isNotBlank() }
                rowId == id || (pageId != null && rowPageId == pageId && row.optString("cookie") == cookie)
            }
            if (existingIdx >= 0) {
                val prev = current[existingIdx]
                val mergedId = if (opt.channelId.isNullOrBlank()) {
                    prev.optString("id").takeIf { it.isNotBlank() } ?: id
                } else {
                    id
                }
                val mergedPageId = pageId ?: prev.optString("page_id").takeIf { it.isNotBlank() }
                val mergedAvatar = opt.avatarUrl?.takeIf { it.isNotBlank() }
                    ?: prev.optString("avatar").takeIf { it.isNotBlank() }
                // Preserve an already-saved separate cookie/slot when refreshing a primary account
                // from another account's accounts_list so quick-switching never regresses.
                val keepPrevCookie = pageId == null &&
                    prev.optString("cookie").isNotBlank() &&
                    prev.optString("cookie") != cookie
                val record = org.json.JSONObject()
                    .put("id", mergedId)
                    .put("name", opt.name)
                    .put("cookie", if (keepPrevCookie) prev.getString("cookie") else cookie)
                    .put("index", if (keepPrevCookie) prev.getString("index") else opt.sessionIndex.toString())
                    .put("page_id", mergedPageId.orEmpty())
                    .put("avatar", mergedAvatar.orEmpty())
                current[existingIdx] = record
            } else {
                current.add(
                    org.json.JSONObject()
                        .put("id", id)
                        .put("name", opt.name)
                        .put("cookie", cookie)
                        .put("index", opt.sessionIndex.toString())
                        .put("page_id", pageId.orEmpty())
                        .put("avatar", opt.avatarUrl.orEmpty()),
                )
            }
        }
        val capped = current.take(10)
        secureStore.saveSecret("accounts", org.json.JSONArray(capped).toString())
        return capped
    }

    suspend fun discoverBrandAccounts(): List<SavedAccountItem> = withContext(Dispatchers.IO) {
        ensureInitialized()
        accountMutex.withLock {
            val cookie = secureStore.loadCookie()?.takeIf { it.isNotBlank() } ?: return@withLock emptyList()
            val discovered = runCatching { client.fetchAccountsList() }.getOrDefault(emptyList())
            if (discovered.isEmpty()) {
                return@withLock accounts().map(::toSavedItem)
            }
            mergeDiscoveredIntoAccounts(discovered, cookie).map(::toSavedItem)
        }
    }

    private fun resetAccountData() {
        generation++
        feedCache.clearAll()
        _recentWatchedVideos.value = emptyList()
        clearSearchHistorySyncState()
        prefs.edit().remove("watched_short_ids").remove("seen_notif_ids").apply()
    }

    private suspend fun activate(
        cookie: String,
        index: UInt,
        pageId: String?,
        expected: String?,
    ): AndroidAccountInfo {
        val normalizedPageId = pageId?.takeIf { it.isNotBlank() }
        val info = client.signInAccount(cookie, index, normalizedPageId, expected)
        resetAccountData()
        secureStore.saveCookie(cookie)
        secureStore.saveSecret("active_index", index.toString())
        secureStore.saveSecret("active_page_id", normalizedPageId.orEmpty())
        rememberAccount(info, cookie, index, normalizedPageId)
        return info
    }

    suspend fun switchAccount(id: String): AndroidAccountInfo = withContext(Dispatchers.IO) {
        ensureInitialized()
        accountMutex.withLock {
            val all = accounts()
            val row = all.first { it.getString("id") == id }
            val pageId = row.optString("page_id").takeIf { it.isNotBlank() }
            val expected = id.takeIf { it.startsWith("UC") }
            val activeCookie = secureStore.loadCookie()?.takeIf { it.isNotBlank() }
            val cookieCandidates = buildList {
                add(row.getString("cookie"))
                if (activeCookie != null && activeCookie !in this) add(activeCookie)
            }
            val savedIdx = row.getString("index").toUIntOrNull() ?: 0u
            val slotCandidates = buildList {
                add(savedIdx)
                add(0u)
                add(1u)
                all.forEach { other ->
                    other.optString("index").toUIntOrNull()?.let { add(it) }
                }
            }.distinct()

            var lastErr: Exception? = null
            val tried = mutableSetOf<Pair<String, UInt>>()
            for (cookie in cookieCandidates) {
                for (slot in slotCandidates) {
                    if (!tried.add(cookie to slot)) continue
                    try {
                        return@withLock activate(cookie, slot, pageId, expected)
                    } catch (e: kotlinx.coroutines.CancellationException) {
                        throw e
                    } catch (e: Exception) {
                        lastErr = e
                        if (expected == null) break
                    }
                }
            }
            throw (lastErr ?: IllegalStateException("Could not verify account"))
        }
    }

    suspend fun signInWithCookie(cookie: String, index: UInt): AndroidAccountInfo = withContext(Dispatchers.IO) {
        ensureInitialized()
        accountMutex.withLock {
            val info = activate(cookie, index, null, null)
            runCatching { client.fetchAccountsList() }.getOrNull()?.let { discovered ->
                if (discovered.isNotEmpty()) {
                    mergeDiscoveredIntoAccounts(discovered, cookie)
                }
            }
            info
        }
    }

    suspend fun signOut() = withContext(Dispatchers.IO) {
        ensureInitialized()
        accountMutex.withLock {
            client.setSessionCookie(null, 0u, null)
            resetAccountData()
            secureStore.clear()
        }
        withContext(Dispatchers.Main) {
            runCatching {
                CookieManager.getInstance().removeAllCookies(null)
                CookieManager.getInstance().flush()
            }
        }
    }

    suspend fun fetchAccountInfo(): AndroidAccountInfo? = withContext(Dispatchers.IO) {
        ensureInitialized()
        val start = generation
        val info = client.fetchAccountInfo() ?: return@withContext null
        accountMutex.withLock {
            if (start != generation) return@withLock null
            secureStore.loadCookie()?.let { rememberAccount(info, it, savedIndex(), savedPageId()) }
            info
        }
    }

    suspend fun loadCachedHome(): AndroidFeedPage? = withContext(Dispatchers.IO) {
        feedCache.loadHome()?.let(::filterFeedPage)
    }

    suspend fun fetchHome(
        params: String? = null,
        continuation: String? = null,
    ): AndroidFeedPage = withContext(Dispatchers.IO) {
        ensureInitialized()
        val start = generation
        val page = client.fetchHome(params, continuation)
        if (params == null && continuation == null && page.items.isNotEmpty()) {
            cacheForAccount(start) { feedCache.saveHome(page) }
        }
        filterFeedPage(page)
    }

    suspend fun fetchTrending(): AndroidFeedPage = withContext(Dispatchers.IO) {
        ensureInitialized()
        filterFeedPage(client.fetchTrending())
    }

    suspend fun syncSearchHistory(force: Boolean = false) = withContext(Dispatchers.IO) {
        ensureInitialized()
        if (!client.isSignedIn()) return@withContext
        val now = android.os.SystemClock.elapsedRealtime()
        if (!force && lastSearchHistorySyncMs > 0L && now - lastSearchHistorySyncMs < 15_000L) {
            return@withContext
        }
        runCatching { fetchSearchSuggestions("") }
    }

    suspend fun fetchSearchSuggestions(query: String): List<AndroidSearchSuggestion> =
        withContext(Dispatchers.IO) {
            ensureInitialized()
            val start = generation
            val raw = client.fetchSearchSuggestions(query)
            if (start != generation) return@withContext emptyList()
            val filtered = synchronized(searchHistoryLock) {
                raw.filterNot { item ->
                    val key = item.query.lowercase(Locale.ROOT)
                    item.isHistory && key in removedSearchQueries
                }.also { list ->
                    for (item in list) {
                        if (item.isHistory && !item.deleteUrl.isNullOrBlank()) {
                            searchDeleteUrls[item.query.lowercase(Locale.ROOT)] = item.deleteUrl!!
                        }
                    }
                }
            }
            if (query.isBlank()) {
                _remoteSearchHistory.value = filtered.filter { it.isHistory && !it.deleteUrl.isNullOrBlank() }
                lastSearchHistorySyncMs = android.os.SystemClock.elapsedRealtime()
            } else {
                val remoteHist = filtered.filter { it.isHistory && !it.deleteUrl.isNullOrBlank() }
                if (remoteHist.isNotEmpty()) {
                    val cur = _remoteSearchHistory.value
                    val seen = cur.mapTo(HashSet()) { it.query.lowercase(Locale.ROOT) }
                    val additions = remoteHist.filter { seen.add(it.query.lowercase(Locale.ROOT)) }
                    if (additions.isNotEmpty()) {
                        _remoteSearchHistory.value = cur + additions
                    }
                }
            }
            filtered
        }

    suspend fun search(
        query: String,
        filter: AndroidSearchFilter,
        continuation: String? = null,
    ): AndroidSearchPage = withContext(Dispatchers.IO) {
        ensureInitialized()
        filterSearchPage(client.search(query, filter, continuation))
    }

    suspend fun fetchSubscriptions(continuation: String? = null): AndroidFeedPage =
        withContext(Dispatchers.IO) {
            ensureInitialized()
            filterFeedPage(client.fetchSubscriptions(continuation))
        }

    suspend fun fetchSubscribedChannels(): List<AndroidSubscribedChannel> =
        withContext(Dispatchers.IO) {
            ensureInitialized()
            client.fetchSubscribedChannels()
        }

    suspend fun fetchChannel(
        channelId: String,
        params: String? = null,
        continuation: String? = null,
    ): AndroidChannelPage = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.fetchChannel(channelId, params, continuation)
    }

    suspend fun searchChannel(
        channelId: String,
        query: String,
        continuation: String? = null,
    ): AndroidFeedPage = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.searchChannel(channelId, query, continuation)
    }

    suspend fun fetchWatch(
        videoId: String,
        forceFallback: Boolean = false,
        allowWebViewPoToken: Boolean = true,
        directIosDenied: Boolean = false,
    ): AndroidWatchData = withContext(Dispatchers.IO) {
        ensureInitialized()
        var primaryErr: Exception? = null
        var lastFallbackErr: Exception? = null
        var sdFallback: AndroidWatchData? = null
        val preferred = getPreferredMaxQuality().takeIf { it > 0 } ?: 1080
        var denied = false
        var directTv: AndroidWatchData? = null
        var deniedPrimary: AndroidWatchData? = null

        suspend fun usable(data: AndroidWatchData): Boolean {
            if (data.isLive || (!allowWebViewPoToken && !forceFallback)) return true
            val choice = defaultWatchQuality(buildQualityOptions(data), preferred, data.isLive) ?: return false
            val fmt = choice.format
            val hls = data.hlsUrl
            val prefersHls = data.playerClientLabel.contains("VisionOS") || data.playerClientLabel.contains("iOS")
            if (!hls.isNullOrBlank() && (choice.isAutoHls || prefersHls ||
                    fmt?.url?.contains(".m3u8", true) == true || fmt?.url?.contains("/manifest/hls", true) == true)) {
                if (!forceFallback && !denied) return true
                val height = fmt?.qualityClass ?: preferred.toUInt()
                if (!client.hlsMediaDenied(hls, height, data.userAgent)) return true
                denied = true
                appendAppLog("WARN", "Fallback", "${data.playerClientLabel} HLS HTTP 403 for $videoId")
                return false
            }
            if (fmt == null) return false
            val track = data.audioTracks.firstOrNull { it.isDefault } ?: data.audioTracks.firstOrNull()
            val audio = if (fmt.hasAudio) null else (track?.url ?: data.audioUrl)
            if (!client.directMediaDenied(fmt.url, fmt.contentLength, audio, data.userAgent)) return true
            denied = true
            appendAppLog("WARN", "Fallback", "${data.playerClientLabel} direct media HTTP 403 for $videoId")
            // A rejected proxy block doesn't tell us whether a progressive Media3
            // request will play. Keep the signed-in VOD only as a last resort.
            if (data.playerClientLabel == "InnerTube (TV OAuth)" && hls.isNullOrBlank() &&
                fmt.url.startsWith("https://") && !fmt.url.contains(".m3u8") &&
                !fmt.url.contains("/manifest/")
            ) {
                val muxed = data.videoFormats.filter {
                    it.hasAudio && it.url.startsWith("https://") && !it.url.contains(".m3u8") &&
                        !it.url.contains("/manifest/") && it.qualityClass.toInt() <= preferred
                }
                directTv = data.copy(
                    playerClientLabel = DIRECT_TV_SOURCE,
                    videoFormats = muxed.ifEmpty { data.videoFormats },
                )
            }
            return false
        }

        suspend fun acceptFallback(data: AndroidWatchData): Boolean {
            // A small range can pass even when both the proxy and Media3 got 403.
            // Keep the alternate source instead of spending the last recovery on iOS again.
            if (directIosDenied && sdFallback != null && !data.isLive && data.hlsUrl.isNullOrBlank() &&
                data.playerClientLabel == "InnerTube (iOS)"
            ) {
                appendAppLog("INFO", "Fallback", "Skipping denied direct iOS retry for $videoId")
                return false
            }
            if (!usable(data)) return false
            val maxQ = data.videoFormats.maxOfOrNull { it.qualityClass } ?: 0u
            if (data.isLive || maxQ > 360u || preferred <= 360 || data.videoFormats.isEmpty() || !allowWebViewPoToken) {
                appendAppLog("INFO", "Fallback", "Selected ${data.playerClientLabel} max=${maxQ}p for $videoId")
                return true
            }
            if (sdFallback == null) sdFallback = data
            appendAppLog("INFO", "Fallback", "Keeping ${data.playerClientLabel} ${maxQ}p while checking HD for $videoId")
            return false
        }

        if (!forceFallback) {
            for (attempt in 0..1) {
                try {
                    val primary = client.fetchWatch(videoId)
                    if (allowWebViewPoToken && primary.playerClientLabel == "InnerTube (iOS)" && !usable(primary)) {
                        if (denied) deniedPrimary = primary
                        break
                    }
                    val hasAudio = !primary.audioUrl.isNullOrBlank() || primary.audioTracks.isNotEmpty()
                    val maxQ = primary.videoFormats.maxOfOrNull { it.qualityClass } ?: 0u
                    val isSdCapped = !primary.isLive && primary.videoFormats.isNotEmpty() && maxQ <= 360u &&
                        getPreferredMaxQuality() > 360
                    if (!isSdCapped || (!allowWebViewPoToken && hasAudio)) {
                        return@withContext primary
                    }
                    sdFallback = primary
                    break
                } catch (e: Exception) {
                    primaryErr = e
                    val m = e.message.orEmpty().lowercase()
                    val isTransient = m.contains("timed out") || m.contains("timeout") || m.contains("connection reset")
                    if (attempt == 0 && isTransient) {
                        kotlinx.coroutines.delay(250L)
                        continue
                    }
                    break
                }
            }
        }

        if (deniedPrimary != null || directIosDenied) {
            val producer = try {
                client.fetchProducerVod(videoId, preferred.toUInt())
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (_: Exception) {
                null
            }
            if (producer != null) {
                // Preserve signed-in metadata, comments, chapters and recommendations.
                val recovered = deniedPrimary?.copy(
                    videoFormats = producer.videoFormats,
                    audioTracks = producer.audioTracks,
                    audioUrl = producer.audioUrl,
                    hlsUrl = producer.hlsUrl,
                    userAgent = producer.userAgent,
                    playerClientLabel = producer.playerClientLabel,
                ) ?: producer
                val maxQ = recovered.videoFormats.maxOf { it.qualityClass }
                appendAppLog("INFO", "Fallback", "Verified iOS Producer HLS max=${maxQ}p for $videoId")
                if (maxQ > 360u || preferred <= 360) return@withContext recovered
                sdFallback = recovered
            } else {
                appendAppLog("INFO", "Fallback", "iOS Producer HLS unavailable for $videoId")
            }
        }

        val tvLinked = runCatching { client.isTvLinked() }.getOrDefault(false)
        // Fast-path fallback: when TV OAuth is linked (matching Desktop), try TVHTML5+EJS first
        // (~0.5s) instead of blocking up to 25s waiting for a BotGuard WebView PO token.
        if (tvLinked) {
            val tvFast = runCatching { fetchWatchViaTvFallback(videoId) }
                .onFailure {
                    lastFallbackErr = it as? Exception ?: Exception(it.message)
                    appendAppLog("WARN", "Fallback", "TV OAuth fallback failed for $videoId: ${it.message}")
                }
                .getOrNull()
            if (tvFast != null && acceptFallback(tvFast)) return@withContext tvFast
        }

        val msg = primaryErr?.message.orEmpty()
        val needsPoToken = forceFallback || denied ||
            sdFallback != null ||
            msg.contains("LOGIN_REQUIRED", ignoreCase = true) ||
            msg.contains("Sign in to confirm", ignoreCase = true) ||
            msg.contains("bot", ignoreCase = true) ||
            msg.contains("UNPLAYABLE", ignoreCase = true)

        if (needsPoToken) {
            val bindingId = client.getPoBindingId()
            if (bindingId.isNotBlank()) {
                val minted = runCatching {
                    poTokenMinter.mint(bindingId, videoId, allowWebView = allowWebViewPoToken)
                }
                    .onFailure {
                        lastFallbackErr = it as? Exception ?: Exception(it.message)
                        appendAppLog("WARN", "BotGuard", "PO mint failed for $videoId: ${it.message}")
                    }
                    .getOrNull()
                if (minted != null) {
                    runCatching {
                        val webSolved = fetchWatchViaWebFallback(videoId, minted.playerPot, minted.streamPot)
                        if (acceptFallback(webSolved)) return@withContext webSolved
                    }.onFailure {
                        lastFallbackErr = it as? Exception ?: Exception(it.message)
                        appendAppLog("WARN", "Fallback", "WEB+BotGuard failed for $videoId: ${it.message}")
                    }
                    runCatching {
                        val refreshed = client.fetchWatchWithPot(
                            videoId,
                            minted.playerPot,
                            minted.streamPot,
                        )
                        if (acceptFallback(refreshed)) return@withContext refreshed
                    }.onFailure {
                        lastFallbackErr = it as? Exception ?: Exception(it.message)
                        appendAppLog("WARN", "Fallback", "watch_with_pot failed for $videoId: ${it.message}")
                    }
                }
            }
        }

        if (!tvLinked) {
            val tvResult = runCatching { fetchWatchViaTvFallback(videoId) }
                .onFailure {
                    lastFallbackErr = it as? Exception ?: Exception(it.message)
                    appendAppLog("WARN", "Fallback", "TV fallback failed for $videoId: ${it.message}")
                }
                .getOrNull()
            if (tvResult != null && acceptFallback(tvResult)) return@withContext tvResult
        }
        sdFallback?.let {
            appendAppLog("INFO", "Fallback", "Using retained ${it.playerClientLabel} for $videoId")
            return@withContext it
        }
        directTv?.let {
            appendAppLog("INFO", "Fallback", "Trying TV OAuth via Media3 after range denials for $videoId")
            return@withContext it
        }
        if (denied) throw IllegalStateException("Stream returned HTTP 403. Retry to refresh playback.")
        throw (primaryErr ?: lastFallbackErr ?: IllegalStateException("Failed to resolve stream for $videoId"))
    }

    suspend fun proxyStreamUrl(
        rawUrl: String,
        contentLength: Long,
        userAgent: String,
        prefetchBlocks: Int = 0,
    ): String = withContext(Dispatchers.IO) {
        runCatching {
            client.proxyStreamUrl(
                rawUrl,
                contentLength.coerceAtLeast(0L).toULong(),
                userAgent,
                prefetchBlocks.coerceAtLeast(0).toUInt(),
            )
        }.getOrDefault(rawUrl)
    }

    suspend fun proxyHlsUrl(
        rawUrl: String,
        maxHeight: Int,
        isLive: Boolean,
    ): String = withContext(Dispatchers.IO) {
        runCatching {
            client.proxyHlsUrl(rawUrl, maxHeight.coerceAtLeast(0).toUInt(), isLive)
        }.getOrDefault(rawUrl)
    }

    suspend fun prefetchHlsShort(
        hlsUrl: String,
        maxHeight: Int,
    ) = withContext(Dispatchers.IO) {
        runCatching {
            client.prefetchHlsShort(hlsUrl, maxHeight.coerceAtLeast(0).toUInt())
        }
    }

    suspend fun cancelIdleProxySessions(keepUrls: List<String>) = withContext(Dispatchers.IO) {
        runCatching {
            client.cancelIdleProxySessions(keepUrls)
        }
    }

    private suspend fun fetchWatchViaWebFallback(
        videoId: String,
        playerPot: String,
        streamPot: String,
    ): AndroidWatchData {
        val prep = client.prepareWebWatch(
            videoId,
            playerPot,
            streamPot,
            tvJscSolver.cachedPlayerId(),
        )
        prep.readyWatch?.let { return it }
        val (nMap, sigMap) = tvJscSolver.solve(prep)
        return client.finalizeTvWatch(prep.challengeId, nMap, sigMap)
    }

    private suspend fun fetchWatchViaTvFallback(videoId: String): AndroidWatchData {
        val prep = client.prepareTvWatch(videoId, tvJscSolver.cachedPlayerId())
        prep.readyWatch?.let { return it }
        val (nMap, sigMap) = tvJscSolver.solve(prep)
        return client.finalizeTvWatch(prep.challengeId, nMap, sigMap)
    }

    suspend fun fetchComments(token: String): AndroidCommentPage = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.fetchComments(token)
    }

    suspend fun fetchCommentReplies(token: String): AndroidCommentPage = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.fetchCommentReplies(token)
    }

    suspend fun createComment(text: String, createParams: String) = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.createComment(text, createParams)
    }

    suspend fun createCommentReply(text: String, replyParams: String) = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.createCommentReply(text, replyParams)
    }

    suspend fun performCommentAction(actionParams: String) = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.performCommentAction(actionParams)
    }

    suspend fun setLike(videoId: String, like: Boolean) = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.setLike(videoId, like)
    }

    suspend fun setDislike(videoId: String, dislike: Boolean) = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.setDislike(videoId, dislike)
    }

    suspend fun setSubscribe(channelId: String, subscribe: Boolean) = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.setSubscribe(channelId, subscribe)
    }

    suspend fun modifyChannelNotification(params: String) = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.modifyChannelNotification(params)
    }

    suspend fun setWatchLater(videoId: String, add: Boolean) = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.setWatchLater(videoId, add)
    }

    suspend fun getAddToPlaylist(videoId: String): List<AndroidPlaylistOption> =
        withContext(Dispatchers.IO) {
            ensureInitialized()
            client.getAddToPlaylist(videoId)
        }

    suspend fun editPlaylistVideo(playlistId: String, videoId: String, add: Boolean) =
        withContext(Dispatchers.IO) {
            ensureInitialized()
            client.editPlaylistVideo(playlistId, videoId, add)
        }

    suspend fun removePlaylistItem(playlistId: String, videoId: String, setVideoId: String?) =
        withContext(Dispatchers.IO) {
            ensureInitialized()
            client.removePlaylistItem(playlistId, videoId, setVideoId)
        }

    suspend fun createPlaylist(
        title: String,
        description: String?,
        privacy: AndroidPlaylistPrivacy,
        videoIds: List<String>,
    ) = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.createPlaylist(title, description, privacy, videoIds)
    }

    suspend fun deletePlaylist(playlistId: String) = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.deletePlaylist(playlistId)
    }

    suspend fun sendFeedback(token: String) = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.sendFeedback(token)
    }

    suspend fun fetchHistory(
        query: String? = null,
        continuation: String? = null,
    ): AndroidHistoryPage = withContext(Dispatchers.IO) {
        ensureInitialized()
        val start = generation
        val page = client.fetchHistory(query, continuation)
        if (query.isNullOrBlank() && continuation.isNullOrBlank() && page.items.isNotEmpty()) {
            cacheForAccount(start) { feedCache.saveHistory(page.items) }
        }
        page
    }

    suspend fun fetchPlaylists(): List<AndroidPlaylistSummary> = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.fetchPlaylists()
    }

    suspend fun fetchPlaylist(
        browseId: String,
        continuation: String? = null,
    ): AndroidPlaylistPage = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.fetchPlaylist(browseId, continuation)
    }

    suspend fun fetchMixQueue(
        playlistId: String,
        videoId: String? = null,
        continuation: String? = null,
    ): AndroidMixPage = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.fetchMixQueue(playlistId, videoId, continuation)
    }

    private fun getSeenNotificationIds(): Set<String> =
        prefs.getStringSet("seen_notif_ids", emptySet()) ?: emptySet()

    fun markNotificationIdsSeen(videoIds: Collection<String>) {
        val fresh = videoIds.filter { it.isNotBlank() }
        if (fresh.isEmpty()) return
        val merged = (getSeenNotificationIds() + fresh).toList().takeLast(200).toSet()
        prefs.edit().putStringSet("seen_notif_ids", merged).apply()
    }

    suspend fun loadCachedNotifications(): AndroidNotificationsPage? =
        withContext(Dispatchers.IO) {
            feedCache.loadNotifications()
        }

    suspend fun fetchNotifications(): AndroidNotificationsPage = withContext(Dispatchers.IO) {
        ensureInitialized()
        val start = generation
        val page = client.fetchNotifications()
        val seenIds = getSeenNotificationIds()
        val adjustedItems = if (seenIds.isEmpty()) {
            page.items
        } else {
            page.items.map { item ->
                if (!item.read && item.videoId != null && seenIds.contains(item.videoId)) {
                    item.copy(read = true)
                } else {
                    item
                }
            }
        }
        val adjustedUnseen = if (page.seenToken == null) {
            adjustedItems.count { !it.read }.toUInt()
        } else {
            page.unseenCount
        }
        val result = page.copy(items = adjustedItems, unseenCount = adjustedUnseen)
        cacheForAccount(start) { feedCache.saveNotifications(result) }
        result
    }

    suspend fun fetchUnseenNotificationCount(): UInt = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.fetchUnseenNotificationCount()
    }

    suspend fun markNotificationsSeen(seenToken: String) = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.markNotificationsSeen(seenToken)
    }

    suspend fun reportPlay(videoId: String): AndroidWatchtimeHandle? = withContext(Dispatchers.IO) {
        ensureInitialized()
        runCatching { client.reportPlay(videoId) }.getOrNull()
    }

    suspend fun reportWatchtime(
        handle: AndroidWatchtimeHandle,
        fromSecs: Double,
        toSecs: Double,
        elapsedSecs: Double,
        isFinal: Boolean,
    ) = withContext(Dispatchers.IO) {
        runCatching { client.reportWatchtime(handle, fromSecs, toSecs, elapsedSecs, isFinal) }
    }

    suspend fun fetchShortsFeed(mode: AndroidShortsFeedMode): AndroidShortsPage =
        withContext(Dispatchers.IO) {
            ensureInitialized()
            client.fetchShortsFeed(mode)
        }

    suspend fun fetchShortsSequence(
        seedVideoId: String? = null,
        continuation: String? = null,
    ): AndroidShortsPage = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.fetchShortsSequence(seedVideoId, continuation)
    }

    suspend fun fetchTranscript(
        transcriptParams: String?,
        fallbackVttUrl: String?,
    ): List<AndroidTranscriptCue> = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.fetchTranscript(transcriptParams, fallbackVttUrl)
    }

    suspend fun isTvLinked(): Boolean = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.isTvLinked()
    }

    suspend fun unlinkTv() = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.unlinkTv()
    }

    suspend fun startTvLink(): AndroidTvDeviceCode = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.startTvLink()
    }

    suspend fun pollTvLink(dc: AndroidTvDeviceCode): AndroidTvPollStatus = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.pollTvLink(dc)
    }

    suspend fun refreshLiveChat(videoId: String): AndroidLiveChatPage = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.refreshLiveChat(videoId)
    }

    suspend fun fetchLiveChat(
        continuation: String,
        playerOffsetMs: Long? = null,
    ): AndroidLiveChatPage = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.fetchLiveChat(continuation, playerOffsetMs?.toULong())
    }

    suspend fun sendLiveChatMessage(
        params: String,
        message: String,
        emotes: List<AndroidLiveChatEmote> = emptyList(),
    ) = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.sendLiveChatMessage(params, message, emotes)
    }

    suspend fun voteLiveChatPoll(
        endpoint: String,
        payloadJson: String,
    ): AndroidLiveChatPollAction? = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.voteLiveChatPoll(endpoint, payloadJson)
    }

    suspend fun fetchSponsorSegments(videoId: String): List<AndroidSponsorSegment> =
        withContext(Dispatchers.IO) {
            val rustResult = runCatching { client.fetchSponsorSegmentsChecked(videoId) }
            rustResult.getOrNull()?.let { return@withContext it }
            val rustErr = rustResult.exceptionOrNull()?.message
            if (!rustErr.isNullOrBlank()) {
                appendAppLog("WARN", "SponsorBlock", "Rust fetch failed for $videoId ($rustErr); trying OkHttp")
            }
            fetchSponsorSegmentsViaOkHttp(videoId)
        }

    private fun fetchSponsorSegmentsViaOkHttp(videoId: String): List<AndroidSponsorSegment> {
        val digest = MessageDigest.getInstance("SHA-256")
            .digest(videoId.toByteArray(Charsets.UTF_8))
        val prefix = "%02x%02x".format(digest[0], digest[1])
        val categoriesJson = """["sponsor","selfpromo","interaction","intro","outro","preview","filler","music_offtopic","poi_highlight"]"""
        val actionsJson = """["skip","poi"]"""
        val url = "https://sponsor.ajay.app/api/skipSegments/$prefix"
            .toHttpUrl()
            .newBuilder()
            .addQueryParameter("categories", categoriesJson)
            .addQueryParameter("actionTypes", actionsJson)
            .build()

        for (httpClient in listOf(AppNetwork.sharedOkHttp, AppNetwork.mediaOkHttp)) {
            try {
                val req = Request.Builder()
                    .url(url)
                    .header("Accept", "application/json")
                    .build()
                httpClient.newCall(req).execute().use { resp ->
                    if (resp.code == 404) return emptyList()
                    if (!resp.isSuccessful) continue
                    val body = resp.body?.string().orEmpty()
                    if (body.isBlank()) return emptyList()
                    return parseSponsorSegmentsJson(videoId, body)
                }
            } catch (_: Exception) {
                // Try next HTTP stack (system DNS vs IPv4-preferred)
            }
        }
        return emptyList()
    }

    private fun parseSponsorSegmentsJson(videoId: String, body: String): List<AndroidSponsorSegment> {
        val arr = JSONArray(body)
        val out = mutableListOf<AndroidSponsorSegment>()
        for (i in 0 until arr.length()) {
            val videoObj = arr.optJSONObject(i) ?: continue
            if (videoObj.optString("videoID") != videoId) continue
            val segs = videoObj.optJSONArray("segments") ?: continue
            for (j in 0 until segs.length()) {
                val s = segs.optJSONObject(j) ?: continue
                val span = s.optJSONArray("segment") ?: continue
                if (span.length() < 2) continue
                val start = span.optDouble(0, Double.NaN)
                val end = span.optDouble(1, Double.NaN)
                val action = s.optString("actionType")
                val category = when (s.optString("category")) {
                    "sponsor" -> AndroidSponsorCategory.SPONSOR
                    "selfpromo" -> AndroidSponsorCategory.SELF_PROMO
                    "interaction" -> AndroidSponsorCategory.INTERACTION
                    "intro" -> AndroidSponsorCategory.INTRO
                    "outro" -> AndroidSponsorCategory.OUTRO
                    "preview" -> AndroidSponsorCategory.PREVIEW
                    "filler" -> AndroidSponsorCategory.FILLER
                    "music_offtopic" -> AndroidSponsorCategory.MUSIC_OFFTOPIC
                    "poi_highlight" -> AndroidSponsorCategory.HIGHLIGHT
                    else -> null
                } ?: continue
                val dur = s.optDouble("videoDuration", 0.0).let { if (it.isFinite()) it else 0.0 }
                val isPoi = action == "poi" || category == AndroidSponsorCategory.HIGHLIGHT
                if (isPoi) {
                    if (!start.isFinite() || start < 0.0) continue
                    out.add(
                        AndroidSponsorSegment(
                            start = start,
                            end = maxOf(end.takeIf { it.isFinite() } ?: start, start),
                            videoDuration = dur,
                            category = AndroidSponsorCategory.HIGHLIGHT,
                            isPoi = true,
                        ),
                    )
                } else {
                    if (action != "skip" || !start.isFinite() || !end.isFinite() || end <= start + 0.5) continue
                    out.add(
                        AndroidSponsorSegment(
                            start = start.coerceAtLeast(0.0),
                            end = end,
                            videoDuration = dur,
                            category = category,
                            isPoi = false,
                        ),
                    )
                }
            }
        }
        out.sortWith(compareBy<AndroidSponsorSegment> { it.start }.thenBy { it.end })
        val deduped = mutableListOf<AndroidSponsorSegment>()
        for (seg in out) {
            val prev = deduped.lastOrNull()
            if (prev != null &&
                prev.category == seg.category &&
                prev.isPoi == seg.isPoi &&
                abs(prev.start - seg.start) < 0.25 &&
                abs(prev.end - seg.end) < 0.25
            ) {
                continue
            }
            deduped.add(seg)
        }
        return deduped
    }

    suspend fun fetchDeArrow(videoId: String): AndroidDeArrowBranding? =
        withContext(Dispatchers.IO) {
            client.fetchDearrow(videoId)?.let { return@withContext it }
            fetchDeArrowViaOkHttp(videoId)
        }

    private fun fetchDeArrowViaOkHttp(videoId: String): AndroidDeArrowBranding? {
        val url = "https://sponsor.ajay.app/api/branding"
            .toHttpUrl()
            .newBuilder()
            .addQueryParameter("videoID", videoId)
            .build()
        for (httpClient in listOf(AppNetwork.sharedOkHttp, AppNetwork.mediaOkHttp)) {
            try {
                val req = Request.Builder()
                    .url(url)
                    .header("Accept", "application/json")
                    .build()
                httpClient.newCall(req).execute().use { resp ->
                    if (!resp.isSuccessful) continue
                    val body = resp.body?.string() ?: return null
                    val obj = JSONObject(body)
                    val titles = obj.optJSONArray("titles")
                    var bestTitle: String? = null
                    var bestTitleScore = Long.MIN_VALUE
                    var bestTitleOrig = false
                    if (titles != null) {
                        for (i in 0 until titles.length()) {
                            val t = titles.optJSONObject(i) ?: continue
                            val locked = t.optBoolean("locked", false)
                            val votes = t.optLong("votes", 0L)
                            if (!locked && votes < 0L) continue
                            val score = (if (locked) 1_000_000_000L else 0L) + votes
                            if (score > bestTitleScore) {
                                bestTitleScore = score
                                bestTitleOrig = t.optBoolean("original", false)
                                bestTitle = t.optString("title", "").trim().takeIf { it.isNotEmpty() }
                            }
                        }
                    }
                    val resolvedTitle = if (bestTitleOrig) null else bestTitle?.replace(Regex("(^|\\s)>(?=\\w)"), "$1")

                    val thumbs = obj.optJSONArray("thumbnails")
                    var bestTs: Double? = null
                    var bestThumbScore = Long.MIN_VALUE
                    var bestThumbOrig = false
                    if (thumbs != null) {
                        for (i in 0 until thumbs.length()) {
                            val t = thumbs.optJSONObject(i) ?: continue
                            val locked = t.optBoolean("locked", false)
                            val votes = t.optLong("votes", 0L)
                            if (!locked && votes < 0L) continue
                            val score = (if (locked) 1_000_000_000L else 0L) + votes
                            if (score > bestThumbScore) {
                                bestThumbScore = score
                                bestThumbOrig = t.optBoolean("original", false)
                                val ts = t.optDouble("timestamp", Double.NaN)
                                bestTs = if (ts.isFinite() && ts >= 0.0) ts else null
                            }
                        }
                    }
                    val resolvedThumb = if (!bestThumbOrig && bestTs != null) {
                        "https://dearrow-thumb.ajay.app/api/v1/getThumbnail?videoID=$videoId&time=%.2f".format(Locale.US, bestTs)
                    } else {
                        null
                    }
                    if (resolvedTitle == null && resolvedThumb == null) return null
                    return AndroidDeArrowBranding(title = resolvedTitle, thumbnailUrl = resolvedThumb)
                }
            } catch (_: Exception) {
                // try next client
            }
        }
        return null
    }

    suspend fun computeSilenceCuts(
        cues: List<AndroidTranscriptCue>,
        durationSecs: Double,
    ): List<AndroidCutSegment> = withContext(Dispatchers.Default) {
        buildSilenceCuts(cues, getAutoCutConfig(), durationSecs)
    }

    suspend fun fetchDislikes(videoId: String): String? = withContext(Dispatchers.IO) {
        client.fetchDislikes(videoId)
    }

    fun appendAppLog(level: String, tag: String, message: String) {
        bgScope.launch {
            runCatching { client.appendAndroidLog(level, tag, message) }
        }
    }

    suspend fun readRecentAppLogs(maxLines: Int = 160): String = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.readRecentAppLogs(maxLines.toUInt())
    }

    suspend fun clearAppLogs() = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.clearAppLogs()
    }

    suspend fun getLogFileSize(): Long = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.getLogFileSize().toLong()
    }

    suspend fun getWebConfigSummary(): String = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.getWebConfigSummary()
    }

    suspend fun pingSponsorBlockMs(): Long? = withContext(Dispatchers.IO) {
        client.pingSponsorblockMs()?.toLong()?.let { return@withContext it }
        pingSponsorBlockViaOkHttp(AppNetwork.sharedOkHttp)
            ?: pingSponsorBlockViaOkHttp(AppNetwork.mediaOkHttp)
    }

    private fun pingSponsorBlockViaOkHttp(httpClient: OkHttpClient): Long? {
        return try {
            val started = System.nanoTime()
            val req = Request.Builder()
                .url("https://sponsor.ajay.app/api/status")
                .header("Accept", "application/json")
                .build()
            httpClient.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) return null
                ((System.nanoTime() - started) / 1_000_000L).coerceAtLeast(1L)
            }
        } catch (_: Exception) {
            null
        }
    }

    suspend fun analyzeAiCuts(
        videoId: String,
        videoTitle: String,
        durationSecs: Double,
        cues: List<AndroidTranscriptCue>,
        presetOverride: AndroidAiCutPreset? = null,
        forceRefresh: Boolean = false,
    ): AndroidAiCutAnalysisResult = withContext(Dispatchers.IO) {
        ensureInitialized()
        val cfg = getAiCutConfig().let {
            if (presetOverride != null) it.copy(preset = presetOverride) else it
        }
        client.analyzeAiCuts(videoId, videoTitle, durationSecs, cues, cfg, forceRefresh)
    }

    suspend fun fetchAiModels(cfg: AndroidAiCutConfig = getAiCutConfig()): List<String> =
        withContext(Dispatchers.IO) {
            client.fetchAiModels(cfg)
        }

    suspend fun loadRelatedChip(
        videoId: String,
        mode: AndroidUpNextFilterMode,
        continuation: String?,
        channelName: String,
        videoTitle: String,
    ): AndroidRelatedPage = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.loadRelatedChip(videoId, mode, continuation, channelName, videoTitle)
    }

    suspend fun loadMoreRelated(
        videoId: String,
        continuation: String,
    ): AndroidRelatedPage = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.loadMoreRelated(videoId, continuation)
    }
}
