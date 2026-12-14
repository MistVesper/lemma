package io.github.mistvesper.lemma.ui.agent

/**
 * Walks these tree messages upward from [leafId] to the root and returns the path oldest first;
 * empty for a null or unknown leaf.
 */
internal fun List<UiMessage>.activePath(leafId: String?): List<UiMessage> {
    val byId = associateBy { it.id }
    val path = mutableListOf<UiMessage>()
    val seen = HashSet<String>()
    var cursor = leafId
    while (cursor != null && seen.add(cursor)) {
        val message = byId[cursor] ?: break
        path += message
        cursor = message.parentId
    }
    return path.asReversed()
}

/** These tree messages without the messages below [id]; parents come before their children. */
internal fun List<UiMessage>.withoutDescendantsOf(id: String): List<UiMessage> {
    val dropped = hashSetOf(id)
    return filterNot { message ->
        (message.parentId in dropped).also { below -> if (below) dropped += message.id }
    }
}

/** Idempotently replaces an existing message with the same ID as [incoming], or appends it. */
internal fun List<UiMessage>.upsertById(incoming: UiMessage): List<UiMessage> =
    if (any { it.id == incoming.id }) {
        map { if (it.id == incoming.id) incoming else it }
    } else {
        this + incoming
    }

/** Idempotently merges [incoming] onto this tree, keeping each message ID unique. */
internal fun List<UiMessage>.mergeById(incoming: List<UiMessage>): List<UiMessage> {
    if (incoming.isEmpty()) return this
    val incomingIds = incoming.mapTo(HashSet()) { it.id }
    return filterNot { it.id in incomingIds } + incoming
}

/** Snapshot prepared to watch an already-running turn [activeMessageId] on this message tree. */
internal data class RunningTurnSnapshot(
    val settledTree: List<UiMessage>,
    val settledLeafId: String?,
    val liveMessages: List<UiMessage>,
    val replyId: String,
    val startedAt: Long?,
)

/**
 * Separates the settled prefix before [activeMessageId] from the live streaming turn messages,
 * keeping the model of its latest assistant step.
 */
internal fun List<UiMessage>.prepareRunningTurn(
    leafId: String?,
    activeMessageId: String,
    placeholderId: String,
): RunningTurnSnapshot {
    val activeUser = firstOrNull { it.id == activeMessageId }
    val path = activePath(leafId)
    val userIndex = path.indexOfFirst { it.id == activeMessageId }
    val running =
        if (userIndex >= 0) path.drop(userIndex + 1).lastOrNull { it.role == MessageRole.Assistant }
        else null
    val settledTree = withoutDescendantsOf(activeMessageId).filterNot { it.id == activeMessageId }
    val parentId = if (activeUser != null) activeUser.parentId else leafId
    val userMessage =
        activeUser ?: UiMessage(activeMessageId, MessageRole.User, parentId = parentId)
    val reply =
        UiMessage(
            id = placeholderId,
            role = MessageRole.Assistant,
            status = UiMessageStatus.Streaming,
            providerId = running?.providerId.orEmpty(),
            model = running?.model.orEmpty(),
            parentId = activeMessageId,
        )
    return RunningTurnSnapshot(
        settledTree = settledTree,
        settledLeafId = parentId,
        liveMessages = listOf(userMessage, reply),
        replyId = reply.id,
        startedAt = activeUser?.createdAt,
    )
}
