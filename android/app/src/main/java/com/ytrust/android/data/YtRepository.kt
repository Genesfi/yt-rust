package com.ytrust.android.data

import android.content.Context
import android.content.SharedPreferences
import android.webkit.CookieManager
import com.ytrust.android.player.AndroidPoTokenMinter
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.yt_core_ffi.AndroidAccountInfo
import uniffi.yt_core_ffi.AndroidChannelPage
import uniffi.yt_core_ffi.AndroidCommentPage
import uniffi.yt_core_ffi.AndroidFeedPage
import uniffi.yt_core_ffi.AndroidHistoryPage
import uniffi.yt_core_ffi.AndroidNotificationsPage
import uniffi.yt_core_ffi.AndroidPlaylistOption
import uniffi.yt_core_ffi.AndroidPlaylistPage
import uniffi.yt_core_ffi.AndroidPlaylistPrivacy
import uniffi.yt_core_ffi.AndroidPlaylistSummary
import uniffi.yt_core_ffi.AndroidSearchFilter
import uniffi.yt_core_ffi.AndroidSearchPage
import uniffi.yt_core_ffi.AndroidShortsFeedMode
import uniffi.yt_core_ffi.AndroidShortsPage
import uniffi.yt_core_ffi.AndroidSubscribedChannel
import uniffi.yt_core_ffi.AndroidTranscriptCue
import uniffi.yt_core_ffi.AndroidWatchData
import uniffi.yt_core_ffi.AndroidWatchtimeHandle
import uniffi.yt_core_ffi.YtAndroidClient
import java.util.Locale

class YtRepository(context: Context) {
    private val appContext = context.applicationContext
    private val prefs: SharedPreferences =
        appContext.getSharedPreferences("yt_rust_prefs", Context.MODE_PRIVATE)
    private val secureStore = SecureSessionStore(appContext)

    val client: YtAndroidClient by lazy {
        YtAndroidClient(appContext.filesDir.absolutePath)
    }

    val poTokenMinter: AndroidPoTokenMinter by lazy {
        AndroidPoTokenMinter(appContext, client)
    }

    private var initialized = false

    private suspend fun ensureInitialized() {
        if (!initialized) {
            initialized = true
            val savedRegion = prefs.getString("region_gl", null)
                ?: Locale.getDefault().country.takeIf { it.length == 2 }
                ?: "US"
            val savedLocale = prefs.getString("locale_code", null)
                ?: Locale.getDefault().language.takeIf { it == "id" || it == "en" }
                ?: "en"
            client.setRegion(savedRegion)
            client.setLocale(savedLocale)

            // Sync Keystore-encrypted session cookie into Rust client if present
            val encryptedCookie = secureStore.loadCookie()
            if (!encryptedCookie.isNullOrBlank() && !client.isSignedIn()) {
                client.setSessionCookie(encryptedCookie)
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

    fun isBackgroundPlaybackEnabled(): Boolean =
        prefs.getBoolean("background_playback", true)

    fun setBackgroundPlaybackEnabled(enabled: Boolean) {
        prefs.edit().putBoolean("background_playback", enabled).apply()
    }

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
        ensureInitialized()
        client.isSignedIn()
    }

    suspend fun signInWithCookie(cookie: String): AndroidAccountInfo? = withContext(Dispatchers.IO) {
        ensureInitialized()
        secureStore.saveCookie(cookie)
        client.setSessionCookie(cookie)
        runCatching { client.fetchAccountInfo() }.getOrNull()
    }

    suspend fun signOut() = withContext(Dispatchers.IO) {
        ensureInitialized()
        secureStore.clear()
        client.setSessionCookie(null)
        withContext(Dispatchers.Main) {
            runCatching {
                CookieManager.getInstance().removeAllCookies(null)
                CookieManager.getInstance().flush()
            }
        }
    }

    suspend fun fetchAccountInfo(): AndroidAccountInfo? = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.fetchAccountInfo()
    }

    suspend fun fetchHome(
        params: String? = null,
        continuation: String? = null,
    ): AndroidFeedPage = withContext(Dispatchers.IO) {
        ensureInitialized()
        client.fetchHome(params, continuation)
    }

    suspend fun fetchTrending(): AndroidFeedPage = withContext(Dispatchers.IO) {
        ensureInitialized()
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
        ensureInitialized()
        client.search(query, filter, continuation)
    }

    suspend fun fetchSubscriptions(continuation: String? = null): AndroidFeedPage =
        withContext(Dispatchers.IO) {
            ensureInitialized()
            client.fetchSubscriptions(continuation)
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

    suspend fun fetchWatch(videoId: String): AndroidWatchData = withContext(Dispatchers.IO) {
        ensureInitialized()
        try {
            client.fetchWatch(videoId)
        } catch (primaryErr: Exception) {
            val msg = primaryErr.message.orEmpty()
            val needsPoToken = msg.contains("LOGIN_REQUIRED", ignoreCase = true) ||
                msg.contains("Sign in to confirm", ignoreCase = true) ||
                msg.contains("bot", ignoreCase = true) ||
                msg.contains("UNPLAYABLE", ignoreCase = true)
            if (!needsPoToken) throw primaryErr

            val bindingId = client.getPoBindingId().ifBlank { videoId }
            val minted = runCatching { poTokenMinter.mint(bindingId, videoId) }.getOrNull()
                ?: throw primaryErr
            client.fetchWatchWithPot(videoId, minted.playerPot, minted.streamPot)
        }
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
        client.fetchHistory(query, continuation)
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

    private fun getSeenNotificationIds(): Set<String> =
        prefs.getStringSet("seen_notif_ids", emptySet()) ?: emptySet()

    fun markNotificationIdsSeen(videoIds: Collection<String>) {
        val fresh = videoIds.filter { it.isNotBlank() }
        if (fresh.isEmpty()) return
        val merged = (getSeenNotificationIds() + fresh).toList().takeLast(200).toSet()
        prefs.edit().putStringSet("seen_notif_ids", merged).apply()
    }

    suspend fun fetchNotifications(): AndroidNotificationsPage = withContext(Dispatchers.IO) {
        ensureInitialized()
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
        page.copy(items = adjustedItems, unseenCount = adjustedUnseen)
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
}
