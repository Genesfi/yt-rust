package com.ytrust.android.ui.components

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.text.InlineTextContent
import androidx.compose.foundation.text.appendInlineContent
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.Placeholder
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.PlaceholderVerticalAlign
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import uniffi.yt_core_ffi.AndroidLiveChatEmote

/**
 * Renders comment/reply text replacing known YouTube `:shortcode:` tokens with inline emoji images
 * fetched from `commentsHeaderRenderer.customEmojis`.
 */
@Composable
fun CommentRichText(
    text: String,
    emotes: List<AndroidLiveChatEmote>,
    color: Color,
    fontSize: TextUnit,
    lineHeight: TextUnit,
    modifier: Modifier = Modifier,
    hasReplyMention: Boolean = false,
) {
    fun highlight(value: AnnotatedString): AnnotatedString {
        if (!hasReplyMention) return value
        val start = value.text.indexOf('@')
        if (start < 0 || value.text.startsWith("@@", start)) return value
        val end = value.text.indexOfAny(charArrayOf(' ', '\n', '\t', '\r', '\u00a0'), start)
            .let { if (it < 0) value.length else it }
        return buildAnnotatedString {
            append(value)
            addStyle(SpanStyle(color = Color(0xFF3EA6FF)), start, end)
        }
    }
    if (!text.contains(':') || emotes.isEmpty()) {
        Text(
            text = highlight(AnnotatedString(text)),
            color = color,
            fontSize = fontSize,
            lineHeight = lineHeight,
            modifier = modifier,
        )
        return
    }

    val (annotated, inlineContent) = remember<Pair<androidx.compose.ui.text.AnnotatedString?, Map<String, InlineTextContent>>>(text, emotes, fontSize) {
        val byShortcut = emotes
            .asSequence()
            .filter { em ->
                em.shortcut.length >= 3 &&
                    em.shortcut.startsWith(':') &&
                    em.shortcut.endsWith(':') &&
                    !em.url.isNullOrBlank()
            }
            .sortedByDescending { it.shortcut.length }
            .toList()

        if (byShortcut.isEmpty()) {
            return@remember null to emptyMap()
        }

        val emoteSize = (fontSize.value + 4f).sp
        val ic = HashMap<String, InlineTextContent>()
        var replacedAny = false
        val ann = buildAnnotatedString {
            var i = 0
            var emIdx = 0
            while (i < text.length) {
                if (text[i] == ':') {
                    val matched = byShortcut.firstOrNull { em ->
                        text.startsWith(em.shortcut, startIndex = i)
                    }
                    val url = matched?.url
                    if (matched != null && !url.isNullOrBlank()) {
                        val id = "cem_${emIdx++}"
                        appendInlineContent(id, matched.shortcut)
                        ic[id] = InlineTextContent(
                            Placeholder(
                                width = emoteSize,
                                height = emoteSize,
                                placeholderVerticalAlign = PlaceholderVerticalAlign.Center,
                            ),
                        ) {
                            AsyncImage(
                                model = url,
                                contentDescription = matched.shortcut,
                                contentScale = ContentScale.Fit,
                                modifier = Modifier.fillMaxSize(),
                            )
                        }
                        i += matched.shortcut.length
                        replacedAny = true
                        continue
                    }
                }
                append(text[i])
                i++
            }
        }
        if (replacedAny) ann to ic else null to emptyMap()
    }

    if (annotated == null) {
        Text(
            text = highlight(AnnotatedString(text)),
            color = color,
            fontSize = fontSize,
            lineHeight = lineHeight,
            modifier = modifier,
        )
    } else {
        Text(
            text = highlight(annotated),
            inlineContent = inlineContent,
            color = color,
            fontSize = fontSize,
            lineHeight = lineHeight,
            modifier = modifier,
        )
    }
}

fun mergeCommentEmotes(
    existing: List<AndroidLiveChatEmote>,
    incoming: List<AndroidLiveChatEmote>,
): List<AndroidLiveChatEmote> {
    if (incoming.isEmpty()) return existing
    if (existing.isEmpty()) return incoming
    val seen = existing.mapTo(HashSet()) { it.emojiId }
    val out = ArrayList<AndroidLiveChatEmote>(existing.size + incoming.size)
    out.addAll(existing)
    for (em in incoming) {
        if (seen.add(em.emojiId)) {
            out.add(em)
        }
    }
    return out
}
