package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.gen.lemma.v1.MessageRole
import io.github.mistvesper.gen.lemma.v1.MessageStatus

/**
 * A session's active [path], oldest first, and its list entries split at the turn that still runs:
 * the [settled] entries of closed turns and the [live] question and reply of the open one.
 */
internal class Conversation(
    val path: List<Message>,
    val settled: List<MessageEntry>,
    val live: List<MessageEntry>,
) {
    /** The entries of the closed turns, then those of the running one. */
    val entries: List<MessageEntry>
        get() = if (live.isEmpty()) settled else settled + live

    /** The reply of the running turn, or null while no turn runs. */
    val liveReply: MessageEntry.Reply?
        get() = live.lastOrNull() as? MessageEntry.Reply

    /** When the running turn's question was sent, in epoch milliseconds, or null when unknown. */
    val startedAt: Long?
        get() {
            val question = live.firstOrNull() as? MessageEntry.Question ?: return null
            return question.message.createdAtMillis
        }

    /** The final step of the last closed reply when that reply failed, else null. */
    val failedStep: Message?
        get() {
            val reply = settled.lastOrNull() as? MessageEntry.Reply ?: return null
            return reply.finalReply?.takeIf { it.status == MessageStatus.MESSAGE_STATUS_ERROR }
        }
}

/**
 * Builds the [Conversation] of successive session states. A closed turn keeps its entries while its
 * messages stay the same objects, and the settled entries keep their list, so streamed frames
 * rebuild only the running turn.
 */
internal class ConversationBuilder {
    private var indexed: List<Message>? = null
    private var byId: Map<String, Message> = emptyMap()
    private var closedTurns: Map<String, ClosedTurn> = emptyMap()
    private var settled: List<MessageEntry> = emptyList()

    /** The conversation along the path from [leafId], looking messages up in [live] first. */
    fun build(messages: List<Message>, leafId: String?, live: LiveState?): Conversation {
        if (messages !== indexed) {
            indexed = messages
            byId = messages.associateBy { it.id }
        }
        val path = activePath(byId, live?.unsettled.orEmpty(), leafId)
        val segments = splitTurns(path)
        val open = if (live?.turnOpen == true) segments.removeLastOrNull() else null
        val turns = segments.map(::closedTurn)
        closedTurns = turns.associateBy { it.segment.key }
        val entries = turns.flatMap { it.entries }
        if (!sameElements(entries, settled)) settled = entries
        return Conversation(path, settled, open?.entries(open = true).orEmpty())
    }

    private fun closedTurn(segment: Segment): ClosedTurn {
        val cached = closedTurns[segment.key]
        if (
            cached != null &&
                cached.segment.question === segment.question &&
                sameElements(cached.segment.items, segment.items)
        ) {
            return cached
        }
        return ClosedTurn(segment, segment.entries(open = false))
    }
}

/**
 * The messages from the root to [leafId], oldest first, looking each one up among [unsettled]
 * before [byId].
 */
internal fun activePath(
    byId: Map<String, Message>,
    unsettled: List<Message>,
    leafId: String?,
): List<Message> {
    val path = mutableListOf<Message>()
    val seen = HashSet<String>()
    var cursor = leafId
    while (cursor != null && seen.add(cursor)) {
        val id = cursor
        val message = unsettled.firstOrNull { it.id == id } ?: byId[id] ?: break
        path += message
        cursor = message.parentIdOrNull
    }
    path.reverse()
    return path
}

/**
 * The settled message nearest [leafId] along its path, which the session tree marks as the active
 * leaf while the run's [unsettled] messages stay off the tree.
 */
internal tailrec fun settledLeafId(leafId: String?, unsettled: List<Message>): String? {
    val partial = unsettled.firstOrNull { it.id == leafId } ?: return leafId
    return settledLeafId(partial.parentIdOrNull, unsettled)
}

/** A user [question], or none before the first one, with the messages that follow it. */
private class Segment(val question: Message?, val items: List<Message>) {
    val key: String
        get() = if (question == null) items.first().id else question.id

    fun entries(open: Boolean): List<MessageEntry> = buildList {
        if (question != null) add(MessageEntry.Question(question))
        if (open || items.isNotEmpty()) add(MessageEntry.Reply(question?.id, items, open))
    }
}

private class ClosedTurn(val segment: Segment, val entries: List<MessageEntry>)

private fun splitTurns(path: List<Message>): MutableList<Segment> {
    val segments = mutableListOf<Segment>()
    var question: Message? = null
    var start = 0
    for (index in path.indices) {
        val message = path[index]
        if (message.role != MessageRole.MESSAGE_ROLE_USER) continue
        if (question != null || index > start) {
            segments += Segment(question, path.subList(start, index))
        }
        question = message
        start = index + 1
    }
    if (question != null || path.size > start) {
        segments += Segment(question, path.subList(start, path.size))
    }
    return segments
}

private fun <T> sameElements(a: List<T>, b: List<T>): Boolean =
    a.size == b.size && a.indices.all { a[it] === b[it] }
