package com.ytrust.android.player

internal const val MAX_LIVE_CHAT_VISIBLE_MESSAGES = 250
internal const val MAX_LIVE_CHAT_REPLAY_PENDING = 2000

/**
 * Bounded FIFO deduplication set for live and replay chat message IDs.
 *
 * The default [MAX_CAPACITY] covers the visible window ([MAX_LIVE_CHAT_VISIBLE_MESSAGES]),
 * the replay buffer ([MAX_LIVE_CHAT_REPLAY_PENDING]), and overlapping poll pages or
 * reconnect deliveries while capping retained IDs during long streams.
 */
internal class LiveChatSeenIds(
    val maxSize: Int = MAX_CAPACITY,
) {
    private val ids = LinkedHashSet<String>()

    init {
        require(maxSize > 0) { "maxSize must be positive, got $maxSize" }
    }

    val size: Int
        get() = ids.size

    fun contains(id: String): Boolean = id in ids

    fun add(id: String): Boolean {
        if (!ids.add(id)) return false
        while (ids.size > maxSize) {
            val oldest = ids.iterator()
            if (!oldest.hasNext()) break
            oldest.next()
            oldest.remove()
        }
        return true
    }

    fun remove(id: String): Boolean = ids.remove(id)

    fun seed(existingIds: Iterable<String>) {
        for (id in existingIds) {
            add(id)
        }
    }

    fun clear() {
        ids.clear()
    }

    internal companion object {
        const val MAX_CAPACITY = 4096
    }
}

/**
 * Appends [incoming] messages whose IDs are not already in [existing], keeping
 * at most the newest [maxVisible] entries. This prevents duplicate Compose lazy
 * list keys even if a pathological replay burst churned past the dedup window.
 */
internal fun <T> appendUniqueChatMessages(
    existing: List<T>,
    incoming: List<T>,
    maxVisible: Int = MAX_LIVE_CHAT_VISIBLE_MESSAGES,
    idOf: (T) -> String,
): List<T> {
    if (incoming.isEmpty()) return existing
    val existingIds = HashSet<String>(existing.size + incoming.size)
    existing.forEach { existingIds.add(idOf(it)) }
    val uniqueIncoming = incoming.filter { existingIds.add(idOf(it)) }
    if (uniqueIncoming.isEmpty()) return existing
    return (existing + uniqueIncoming).takeLast(maxVisible)
}
