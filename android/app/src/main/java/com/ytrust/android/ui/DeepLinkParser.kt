package com.ytrust.android.ui

import android.content.Intent
import android.net.Uri
import uniffi.yt_core_ffi.AndroidVideoItem

sealed interface DeepLinkTarget {
    data class Video(val videoId: String, val startSecs: Long = 0L, val listId: String? = null) : DeepLinkTarget
    data class Short(val videoId: String) : DeepLinkTarget
    data class Playlist(val browseId: String) : DeepLinkTarget
    data class Channel(val channelId: String) : DeepLinkTarget
    data class Search(val query: String) : DeepLinkTarget
}

object DeepLinkParser {
    fun parseIntent(intent: Intent?): DeepLinkTarget? {
        if (intent?.action != Intent.ACTION_VIEW) return null
        val uri = intent.data ?: return null
        return parseUri(uri)
    }

    fun parseUri(uri: Uri): DeepLinkTarget? {
        val host = uri.host?.lowercase()?.removePrefix("www.")?.removePrefix("m.") ?: return null
        if (host != "youtube.com" && host != "youtu.be") return null

        val segments = uri.pathSegments.orEmpty().filter { it.isNotBlank() }
        val startSecs = parseTimestampSecs(uri.getQueryParameter("t") ?: uri.getQueryParameter("start"))

        if (host == "youtu.be") {
            val id = segments.firstOrNull()?.takeIf { it.isNotBlank() } ?: return null
            return DeepLinkTarget.Video(videoId = id, startSecs = startSecs)
        }

        val first = segments.firstOrNull().orEmpty()
        return when {
            first == "watch" -> {
                val vid = uri.getQueryParameter("v")?.takeIf { it.isNotBlank() }
                val listId = uri.getQueryParameter("list")?.takeIf { it.isNotBlank() }
                when {
                    vid != null -> DeepLinkTarget.Video(videoId = vid, startSecs = startSecs, listId = listId)
                    listId != null -> DeepLinkTarget.Playlist(
                        browseId = if (listId.startsWith("VL")) listId else "VL$listId",
                    )
                    else -> null
                }
            }
            first == "shorts" -> {
                val sid = segments.getOrNull(1)?.takeIf { it.isNotBlank() } ?: return null
                DeepLinkTarget.Short(videoId = sid)
            }
            first == "live" || first == "embed" -> {
                val vid = segments.getOrNull(1)?.takeIf { it.isNotBlank() } ?: return null
                DeepLinkTarget.Video(videoId = vid, startSecs = startSecs)
            }
            first == "playlist" -> {
                val listId = uri.getQueryParameter("list")?.takeIf { it.isNotBlank() } ?: return null
                DeepLinkTarget.Playlist(
                    browseId = if (listId.startsWith("VL")) listId else "VL$listId",
                )
            }
            first == "channel" -> {
                val cid = segments.getOrNull(1)?.takeIf { it.startsWith("UC") } ?: return null
                DeepLinkTarget.Channel(channelId = cid)
            }
            first.startsWith("@") -> {
                DeepLinkTarget.Search(query = first)
            }
            else -> null
        }
    }

    fun placeholderVideoItem(videoId: String, isShort: Boolean = false): AndroidVideoItem =
        AndroidVideoItem(
            id = videoId,
            title = if (isShort) "YouTube Short" else "Loading video...",
            channel = "",
            channelId = null,
            channelAvatarUrl = null,
            viewsText = "",
            publishedText = "",
            durationText = "",
            thumbnailUrl = "https://i.ytimg.com/vi/$videoId/hqdefault.jpg",
            isLive = false,
            isShort = isShort,
            isUpcoming = false,
            upcomingText = "",
            isMembersOnly = false,
            watchedPercent = null,
            playlistBrowseId = null,
            mixPlaylistId = null,
            playlistSetVideoId = null,
            notInterestedToken = null,
            dontRecommendChannelToken = null,
        )

    private fun parseTimestampSecs(raw: String?): Long {
        if (raw.isNullOrBlank()) return 0L
        raw.toLongOrNull()?.let { return it.coerceAtLeast(0L) }
        var total = 0L
        var current = 0L
        for (ch in raw.lowercase()) {
            when {
                ch.isDigit() -> current = current * 10 + (ch - '0')
                ch == 'h' -> {
                    total += current * 3600L
                    current = 0L
                }
                ch == 'm' -> {
                    total += current * 60L
                    current = 0L
                }
                ch == 's' -> {
                    total += current
                    current = 0L
                }
            }
        }
        return (total + current).coerceAtLeast(0L)
    }
}
