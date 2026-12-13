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

/** Snapshot prepared to watch an already-running turn [activeMessageId] on this message tree. */
internal data class RunningTurnSnapshot(
    val tree: List<UiMessage>,
    val leafId: String?,
    val replyId: String,
    val startedAt: Long?,
)

/**
 * Replaces descendants of [activeMessageId] with a streaming placeholder reply when it lies on the
 * path to [leafId], keeping the model of its latest assistant step.
 */
internal fun List<UiMessage>.prepareRunningTurn(
    leafId: String?,
    activeMessageId: String,
    placeholderId: String,
): RunningTurnSnapshot {
    val path = activePath(leafId)
    val userIndex = path.indexOfFirst { it.id == activeMessageId }
    if (userIndex < 0) {
        return RunningTurnSnapshot(this, leafId, leafId.orEmpty(), startedAt = null)
    }
    val running = path.drop(userIndex + 1).lastOrNull { it.role == MessageRole.Assistant }
    val reply =
        UiMessage(
            id = placeholderId,
            role = MessageRole.Assistant,
            status = io.github.mistvesper.lemma.client.MessageStatus.Streaming,
            providerId = running?.providerId.orEmpty(),
            model = running?.model.orEmpty(),
            parentId = activeMessageId,
        )
    return RunningTurnSnapshot(
        tree = withoutDescendantsOf(activeMessageId) + reply,
        leafId = reply.id,
        replyId = reply.id,
        startedAt = path[userIndex].createdAt,
    )
}
