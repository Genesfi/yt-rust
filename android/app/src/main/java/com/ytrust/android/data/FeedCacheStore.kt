package com.ytrust.android.data

import org.json.JSONArray
import org.json.JSONObject
import uniffi.yt_core_ffi.AndroidFeedChip
import uniffi.yt_core_ffi.AndroidFeedPage
import uniffi.yt_core_ffi.AndroidNotificationKind
import uniffi.yt_core_ffi.AndroidNotificationItem
import uniffi.yt_core_ffi.AndroidNotificationsPage
import uniffi.yt_core_ffi.AndroidVideoItem
import java.io.File

internal class FeedCacheStore(private val filesDir: File) {
    private val homeFile = File(filesDir, "home_cache.json")
    private val notifFile = File(filesDir, "notif_cache.json")
    private val historyFile = File(filesDir, "history_cache.json")

    fun loadHome(): AndroidFeedPage? = runCatching {
        if (!homeFile.exists()) return null
        val root = JSONObject(homeFile.readText())
        val itemsArr = root.optJSONArray("items") ?: return null
        // Older snapshots can contain dialog actions and chip tokens as pagination.
        val currentActions = root.optInt("homeActionVersion") == 1
        val chipsArr = if (currentActions) root.optJSONArray("chips") else null
        val items = ArrayList<AndroidVideoItem>(itemsArr.length())
        for (i in 0 until itemsArr.length()) {
            items.add(jsonToVideo(itemsArr.getJSONObject(i)))
        }
        if (items.isEmpty()) return null
        val chips = ArrayList<AndroidFeedChip>(chipsArr?.length() ?: 0)
        if (chipsArr != null) {
            for (i in 0 until chipsArr.length()) {
                val c = chipsArr.getJSONObject(i)
                chips.add(
                    AndroidFeedChip(
                        title = c.optString("title", ""),
                        params = optStr(c, "params"),
                        continuation = optStr(c, "continuation"),
                        selected = c.optBoolean("selected", false),
                    ),
                )
            }
        }
        AndroidFeedPage(
            items = items,
            chips = chips,
            continuation = if (currentActions) optStr(root, "continuation") else null,
            isFallbackTrending = root.optBoolean("isFallbackTrending", false),
        )
    }.getOrNull()

    fun saveHome(page: AndroidFeedPage) {
        if (page.items.isEmpty()) return
        runCatching {
            val root = JSONObject()
            val itemsArr = JSONArray()
            for (item in page.items.take(60)) {
                itemsArr.put(videoToJson(item))
            }
            val chipsArr = JSONArray()
            for (chip in page.chips) {
                chipsArr.put(
                    JSONObject()
                        .put("title", chip.title)
                        .put("params", chip.params)
                        .put("continuation", chip.continuation)
                        .put("selected", chip.selected),
                )
            }
            root.put("savedAtMs", System.currentTimeMillis())
            root.put("items", itemsArr)
            root.put("homeActionVersion", 1)
            root.put("chips", chipsArr)
            root.put("continuation", page.continuation)
            root.put("isFallbackTrending", page.isFallbackTrending)
            writeAtomically(homeFile, root.toString())
        }
    }

    fun loadNotifications(): AndroidNotificationsPage? = runCatching {
        if (!notifFile.exists()) return null
        val root = JSONObject(notifFile.readText())
        val itemsArr = root.optJSONArray("items") ?: return null
        val items = ArrayList<AndroidNotificationItem>(itemsArr.length())
        for (i in 0 until itemsArr.length()) {
            val n = itemsArr.getJSONObject(i)
            items.add(
                AndroidNotificationItem(
                    // Older caches lack categories. Refresh instead of showing misleading counts.
                    kind = AndroidNotificationKind.valueOf(n.getString("kind")),
                    message = n.optString("message", ""),
                    sentTimeText = n.optString("sentTimeText", ""),
                    section = optStr(n, "section"),
                    channelAvatarUrl = optStr(n, "channelAvatarUrl"),
                    videoThumbnailUrl = optStr(n, "videoThumbnailUrl"),
                    videoId = optStr(n, "videoId"),
                    channelId = optStr(n, "channelId"),
                    read = n.optBoolean("read", false),
                    isLive = n.optBoolean("isLive", false),
                ),
            )
        }
        if (items.isEmpty()) return null
        AndroidNotificationsPage(
            items = items,
            unseenCount = root.optInt("unseenCount", 0).coerceAtLeast(0).toUInt(),
            seenToken = optStr(root, "seenToken"),
        )
    }.getOrNull()

    fun saveNotifications(page: AndroidNotificationsPage) {
        if (page.items.isEmpty()) return
        runCatching {
            val root = JSONObject()
            val itemsArr = JSONArray()
            for (n in page.items.take(60)) {
                itemsArr.put(
                    JSONObject()
                        .put("kind", n.kind.name)
                        .put("message", n.message)
                        .put("sentTimeText", n.sentTimeText)
                        .put("section", n.section)
                        .put("channelAvatarUrl", n.channelAvatarUrl)
                        .put("videoThumbnailUrl", n.videoThumbnailUrl)
                        .put("videoId", n.videoId)
                        .put("channelId", n.channelId)
                        .put("read", n.read)
                        .put("isLive", n.isLive),
                )
            }
            root.put("savedAtMs", System.currentTimeMillis())
            root.put("items", itemsArr)
            root.put("unseenCount", page.unseenCount.toInt())
            root.put("seenToken", page.seenToken)
            writeAtomically(notifFile, root.toString())
        }
    }

    fun loadHistory(): List<AndroidVideoItem> = runCatching {
        if (!historyFile.exists()) return emptyList()
        val root = JSONObject(historyFile.readText())
        val itemsArr = root.optJSONArray("items") ?: return emptyList()
        val items = ArrayList<AndroidVideoItem>(itemsArr.length())
        for (i in 0 until itemsArr.length()) {
            items.add(jsonToVideo(itemsArr.getJSONObject(i)))
        }
        items
    }.getOrDefault(emptyList())

    fun saveHistory(items: List<AndroidVideoItem>) {
        if (items.isEmpty()) return
        runCatching {
            val root = JSONObject()
            val itemsArr = JSONArray()
            for (item in items.take(40)) {
                itemsArr.put(videoToJson(item))
            }
            root.put("savedAtMs", System.currentTimeMillis())
            root.put("items", itemsArr)
            writeAtomically(historyFile, root.toString())
        }
    }

    private fun writeAtomically(target: File, content: String) {
        val tmp = File(filesDir, "${target.name}.tmp")
        tmp.writeText(content)
        if (!tmp.renameTo(target)) {
            target.writeText(content)
            tmp.delete()
        }
    }

    fun clearAll() {
        runCatching { homeFile.delete() }
        runCatching { notifFile.delete() }
        runCatching { historyFile.delete() }
    }

    private fun optStr(obj: JSONObject, key: String): String? =
        if (obj.has(key) && !obj.isNull(key)) obj.getString(key) else null

    private fun videoToJson(v: AndroidVideoItem): JSONObject = JSONObject()
        .put("id", v.id)
        .put("title", v.title)
        .put("channel", v.channel)
        .put("channelId", v.channelId)
        .put("channelAvatarUrl", v.channelAvatarUrl)
        .put("viewsText", v.viewsText)
        .put("publishedText", v.publishedText)
        .put("durationText", v.durationText)
        .put("thumbnailUrl", v.thumbnailUrl)
        .put("isLive", v.isLive)
        .put("isShort", v.isShort)
        .put("isUpcoming", v.isUpcoming)
        .put("upcomingText", v.upcomingText)
        .put("isMembersOnly", v.isMembersOnly)
        .put("watchedPercent", v.watchedPercent?.toDouble())
        .put("playlistBrowseId", v.playlistBrowseId)
        .put("mixPlaylistId", v.mixPlaylistId)
        .put("playlistSetVideoId", v.playlistSetVideoId)
        .put("notInterestedToken", v.notInterestedToken)
        .put("dontRecommendChannelToken", v.dontRecommendChannelToken)

    private fun jsonToVideo(v: JSONObject): AndroidVideoItem = AndroidVideoItem(
        id = v.optString("id", ""),
        title = v.optString("title", ""),
        channel = v.optString("channel", ""),
        channelId = optStr(v, "channelId"),
        channelAvatarUrl = optStr(v, "channelAvatarUrl"),
        viewsText = v.optString("viewsText", ""),
        publishedText = v.optString("publishedText", ""),
        durationText = v.optString("durationText", ""),
        thumbnailUrl = v.optString("thumbnailUrl", ""),
        isLive = v.optBoolean("isLive", false),
        isShort = v.optBoolean("isShort", false),
        isUpcoming = v.optBoolean("isUpcoming", false),
        upcomingText = v.optString("upcomingText", ""),
        isMembersOnly = v.optBoolean("isMembersOnly", false),
        watchedPercent = if (v.has("watchedPercent") && !v.isNull("watchedPercent")) {
            v.getDouble("watchedPercent").toFloat()
        } else {
            null
        },
        playlistBrowseId = optStr(v, "playlistBrowseId"),
        mixPlaylistId = optStr(v, "mixPlaylistId"),
        playlistSetVideoId = optStr(v, "playlistSetVideoId"),
        notInterestedToken = optStr(v, "notInterestedToken"),
        dontRecommendChannelToken = optStr(v, "dontRecommendChannelToken"),
    )
}
