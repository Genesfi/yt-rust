package com.ytrust.android.data

import android.content.Context
import android.content.SharedPreferences
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.yt_core_ffi.AndroidChannelPage
import uniffi.yt_core_ffi.AndroidCommentPage
import uniffi.yt_core_ffi.AndroidFeedPage
import uniffi.yt_core_ffi.AndroidSearchFilter
import uniffi.yt_core_ffi.AndroidSearchPage
import uniffi.yt_core_ffi.AndroidSubscribedChannel
import uniffi.yt_core_ffi.AndroidWatchData
import uniffi.yt_core_ffi.YtAndroidClient
import java.util.Locale

class YtRepository(context: Context) {
    private val appContext = context.applicationContext
    private val prefs: SharedPreferences =
        appContext.getSharedPreferences("yt_rust_prefs", Context.MODE_PRIVATE)

    val client: YtAndroidClient by lazy {
        YtAndroidClient(appContext.filesDir.absolutePath)
    }

    private var regionApplied = false

    private suspend fun ensureRegionAndLocale() {
        if (!regionApplied) {
            regionApplied = true
            val savedRegion = prefs.getString("region_gl", null)
                ?: Locale.getDefault().country.takeIf { it.length == 2 }
                ?: "US"
            val savedLocale = prefs.getString("locale_code", null)
                ?: Locale.getDefault().language.takeIf { it == "id" || it == "en" }
                ?: "en"
            client.setRegion(savedRegion)
            client.setLocale(savedLocale)
        }
    }

    fun getRegion(): String =
        prefs.getString("region_gl", Locale.getDefault().country.takeIf { it.length == 2 } ?: "US")
            ?: "US"

    suspend fun setRegion(gl: String) = withContext(Dispatchers.IO) {
        prefs.edit().putString("region_gl", gl).apply()
        client.setRegion(gl)
    }

    fun isDarkThemeOverride(): Boolean? = when (prefs.getString("theme_mode", "dark")) {
        "dark" -> true
        "light" -> false
        else -> null
    }

    fun setThemeMode(mode: String) {
        prefs.edit().putString("theme_mode", mode).apply()
    }

    fun getThemeMode(): String = prefs.getString("theme_mode", "dark") ?: "dark"

    fun getSearchHistory(): List<String> {
        val raw = prefs.getString("search_history", "") ?: ""
        return raw.split("\n").map { it.trim() }.filter { it.isNotEmpty() }
    }

    fun addSearchHistory(query: String) {
        val trimmed = query.trim()
        if (trimmed.isEmpty()) return
        val updated = (listOf(trimmed) + getSearchHistory().filterNot {
            it.equals(trimmed, ignoreCase = true)
        }).take(25)
        prefs.edit().putString("search_history", updated.joinToString("\n")).apply()
    }

    fun removeSearchHistory(query: String) {
        val updated = getSearchHistory().filterNot { it.equals(query, ignoreCase = true) }
        prefs.edit().putString("search_history", updated.joinToString("\n")).apply()
    }

    fun clearSearchHistory() {
        prefs.edit().remove("search_history").apply()
    }

    suspend fun isSignedIn(): Boolean = withContext(Dispatchers.IO) {
        client.isSignedIn()
    }

    suspend fun setSessionCookie(cookie: String?) = withContext(Dispatchers.IO) {
        client.setSessionCookie(cookie)
    }

    suspend fun fetchHome(
        params: String? = null,
        continuation: String? = null,
    ): AndroidFeedPage = withContext(Dispatchers.IO) {
        ensureRegionAndLocale()
        client.fetchHome(params, continuation)
    }

    suspend fun fetchTrending(): AndroidFeedPage = withContext(Dispatchers.IO) {
        ensureRegionAndLocale()
        client.fetchTrending()
    }

    suspend fun fetchSearchSuggestions(query: String): List<String> = withContext(Dispatchers.IO) {
        client.fetchSearchSuggestions(query)
    }

    suspend fun search(
        query: String,
        filter: AndroidSearchFilter,
        continuation: String? = null,
    ): AndroidSearchPage = withContext(Dispatchers.IO) {
        ensureRegionAndLocale()
        client.search(query, filter, continuation)
    }

    suspend fun fetchSubscriptions(continuation: String? = null): AndroidFeedPage =
        withContext(Dispatchers.IO) {
            ensureRegionAndLocale()
            client.fetchSubscriptions(continuation)
        }

    suspend fun fetchSubscribedChannels(): List<AndroidSubscribedChannel> =
        withContext(Dispatchers.IO) {
            ensureRegionAndLocale()
            client.fetchSubscribedChannels()
        }

    suspend fun fetchChannel(
        channelId: String,
        params: String? = null,
        continuation: String? = null,
    ): AndroidChannelPage = withContext(Dispatchers.IO) {
        ensureRegionAndLocale()
        client.fetchChannel(channelId, params, continuation)
    }

    suspend fun searchChannel(
        channelId: String,
        query: String,
        continuation: String? = null,
    ): AndroidFeedPage = withContext(Dispatchers.IO) {
        ensureRegionAndLocale()
        client.searchChannel(channelId, query, continuation)
    }

    suspend fun fetchWatch(videoId: String): AndroidWatchData = withContext(Dispatchers.IO) {
        ensureRegionAndLocale()
        client.fetchWatch(videoId)
    }

    suspend fun fetchComments(token: String): AndroidCommentPage = withContext(Dispatchers.IO) {
        ensureRegionAndLocale()
        client.fetchComments(token)
    }
}
