package com.ytrust.android.data

import uniffi.yt_core_ffi.AndroidCommentItem

// The parent owns the thread. Only the selected nested author owns the mention.
internal fun AndroidCommentItem.nestedTarget(child: AndroidCommentItem) = child.copy(
    id = id,
    replyParams = child.replyParams ?: replyParams,
)

internal fun AndroidCommentItem.encodeMention(text: String): String {
    val handle = authorHandle ?: return text
    val token = replyMention ?: return text
    if (!text.startsWith(handle)) return text
    val rest = text.drop(handle.length)
    return if (rest.isEmpty() || rest.first().isWhitespace()) token + rest else text
}
