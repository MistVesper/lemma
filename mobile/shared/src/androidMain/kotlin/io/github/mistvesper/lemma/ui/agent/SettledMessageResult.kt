package io.github.mistvesper.lemma.ui.agent

/** Result of applying one committed `MessageSettled` message onto live turn messages. */
internal data class SettledMessageResult(
    val messages: List<UiMessage>,
    val nextReplyId: String,
    val clearedPlaceholder: Boolean,
    val blocks: List<UiBlock>? = null,
)

/**
 * Upserts a committed [settled] message into [messages], binding an optimistic user placeholder
 * when [pendingQuestionId] is set and folding tool result metadata onto the calling assistant block
 * when [settled] has role [MessageRole.Tool].
 */
internal fun applySettledMessage(
    messages: List<UiMessage>,
    replyId: String,
    pendingQuestionId: String?,
    settled: UiMessage,
    at: Long?,
): SettledMessageResult =
    when (settled.role) {
        MessageRole.User -> settleUserMessage(messages, replyId, pendingQuestionId, settled)
        MessageRole.Assistant -> settleAssistantMessage(messages, replyId, settled)
        MessageRole.Tool -> settleToolMessage(messages, replyId, settled, at)
    }

private fun settleUserMessage(
    messages: List<UiMessage>,
    replyId: String,
    pendingQuestionId: String?,
    settled: UiMessage,
): SettledMessageResult {
    if (pendingQuestionId != null) {
        val updated = messages.map { message ->
            when (pendingQuestionId) {
                message.id -> settled
                message.parentId -> message.copy(parentId = settled.id)
                else -> message
            }
        }
        return SettledMessageResult(updated, replyId, clearedPlaceholder = true)
    }
    return SettledMessageResult(
        messages = messages.upsertById(settled),
        nextReplyId = replyId,
        clearedPlaceholder = false,
    )
}

private fun settleAssistantMessage(
    messages: List<UiMessage>,
    replyId: String,
    settled: UiMessage,
): SettledMessageResult {
    val targetId = if (messages.any { it.id == settled.id }) settled.id else replyId
    val existing = messages.firstOrNull { it.id == targetId }
    val existingCalls =
        if (existing == null) emptyMap() else existing.toolCalls.associateBy { it.id }
    val mergedBlocks =
        settled.blocks.map { block ->
            if (block is UiToolCall) {
                existingCalls[block.id] ?: block.copy(running = true)
            } else {
                block
            }
        }
    val merged =
        settled.copy(
            status =
                if (settled.status == UiMessageStatus.Done) UiMessageStatus.Streaming
                else settled.status,
            blocks = mergedBlocks,
        )
    val next =
        if (messages.any { it.id == targetId }) {
            messages.map { if (it.id == targetId) merged else it }
        } else {
            messages + merged
        }
    return SettledMessageResult(
        messages = next,
        nextReplyId = merged.id,
        clearedPlaceholder = false,
        blocks = mergedBlocks,
    )
}

private fun settleToolMessage(
    messages: List<UiMessage>,
    replyId: String,
    settled: UiMessage,
    at: Long?,
): SettledMessageResult {
    val result = settled.toolResult
    val output = settled.blocks.filterIsInstance<UiBlock.Text>().joinToString("\n") { it.text }
    val folded =
        if (result == null) {
            messages
        } else {
            messages.map { message -> foldToolResult(message, result, output, at) }
        }
    return SettledMessageResult(
        messages = folded.upsertById(settled),
        nextReplyId = replyId,
        clearedPlaceholder = false,
    )
}

internal fun foldToolResult(
    message: UiMessage,
    result: UiToolResult,
    output: String,
    at: Long?,
): UiMessage {
    if (
        message.role != MessageRole.Assistant ||
            message.toolCalls.none { it.id == result.toolCallId }
    ) {
        return message
    }
    return message.copy(
        blocks =
            message.blocks.map { block ->
                if (block is UiToolCall && block.id == result.toolCallId) {
                    block.copy(
                        output = output,
                        details = result.details,
                        isError = result.isError,
                        running = false,
                        startedAt = result.startedAt ?: block.startedAt,
                        finishedAt = result.finishedAt ?: at,
                    )
                } else {
                    block
                }
            }
    )
}
