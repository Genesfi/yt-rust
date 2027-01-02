package com.ytrust.android.data

import uniffi.yt_core_ffi.AndroidVideoItem

/**
 * Pure content-filtering rules matching desktop yt-rust Phase 13 filters:
 * Hide Shorts and case-insensitive title spoiler/keyword filtering.
 */
data class ContentFilterSettings(
    val hideShorts: Boolean = false,
    val spoilerKeywords: List<String> = emptyList(),
)

fun parseSpoilerKeywords(raw: String): List<String> =
    raw.split(',', '\n')
        .map { it.trim() }
        .filter { it.isNotEmpty() }
        .distinctBy { it.lowercase() }

fun formatSpoilerKeywords(keywords: List<String>): String =
    keywords.joinToString(", ")

fun shouldHideVideo(
    title: String,
    isShort: Boolean,
    settings: ContentFilterSettings,
    respectHideShorts: Boolean = true,
): Boolean {
    if (respectHideShorts && settings.hideShorts && isShort) return true
    if (settings.spoilerKeywords.isEmpty()) return false
    val lowerTitle = title.lowercase()
    return settings.spoilerKeywords.any { kw ->
        val needle = kw.trim().lowercase()
        needle.isNotEmpty() && lowerTitle.contains(needle)
    }
}

fun filterVideoItems(
    items: List<AndroidVideoItem>,
    settings: ContentFilterSettings,
    respectHideShorts: Boolean = true,
): List<AndroidVideoItem> {
    if ((!respectHideShorts || !settings.hideShorts) && settings.spoilerKeywords.isEmpty()) {
        return items
    }
    return items.filterNot { shouldHideVideo(it.title, it.isShort, settings, respectHideShorts) }
}
