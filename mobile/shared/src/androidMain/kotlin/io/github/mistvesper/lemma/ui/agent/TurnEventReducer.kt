package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.AgentStreamEvent
import io.github.mistvesper.lemma.client.MessageStatus
import io.github.mistvesper.lemma.i18n.UiText

/**
 * Applies a session stream's events to the live tree messages. An initial optimistic question
 * [initialQuestionId] takes the committed id of the first [AgentStreamEvent.TurnStarted]; replayed
 * turns replace descendants of their existing question, and steered or follow-up turns append their
 * question and reply placeholder onto the active path. Block deltas and tool calls order blocks by
 * their `blockIndex` within the current assistant step [replyId].
 */
internal class TurnEventReducer(
    private var initialQuestionId: String?,
    replyId: String,
) {
    var replyId: String = replyId
        private set

    private val blockSlots = mutableMapOf<Int, UiBlock>()

    fun apply(messages: List<UiMessage>, event: AgentStreamEvent): List<UiMessage> {
        val at = event.occurredAt
        return when (event) {
            is AgentStreamEvent.TurnStarted -> startTurn(messages, event, at)
            is AgentStreamEvent.StepStarted -> startStep(messages, event, at)
            is AgentStreamEvent.TextDelta -> addText(messages, event, at)
            is AgentStreamEvent.ThinkingDelta -> addThinking(messages, event, at)
            is AgentStreamEvent.ToolCallStarted -> startToolCall(messages, event, at)
            is AgentStreamEvent.ToolCallUpdated -> updateToolCall(messages, event)
            is AgentStreamEvent.ToolCallFinished -> finishToolCall(messages, event, at)
            is AgentStreamEvent.TurnDone -> settleReply(messages, MessageStatus.Done, at)
            is AgentStreamEvent.TurnAborted -> settleReply(messages, MessageStatus.Aborted, at)
            is AgentStreamEvent.TurnError ->
                settleReply(messages, MessageStatus.Error, at, UiText.Raw(event.message))
            is AgentStreamEvent.QueueUpdated,
            is AgentStreamEvent.Unknown -> messages
        }
    }

    /** Marks the current reply failed with [error] when starting or reconnecting fails. */
    fun fail(messages: List<UiMessage>, error: UiText): List<UiMessage> =
        settleReply(messages, MessageStatus.Error, at = null, error = error)

    private fun startTurn(
        messages: List<UiMessage>,
        event: AgentStreamEvent.TurnStarted,
        at: Long?,
    ): List<UiMessage> {
        blockSlots.clear()
        val pendingQuestionId = initialQuestionId
        initialQuestionId = null
        return when {
            messages.any { it.id == event.messageId } -> {
                val reply = placeholderReply(event.messageId, event.providerId, event.model)
                replyId = reply.id
                messages.withoutDescendantsOf(event.messageId) + reply
            }
            pendingQuestionId != null ->
                messages.map { message ->
                    when (pendingQuestionId) {
                        message.id -> message.copy(id = event.messageId)
                        message.parentId ->
                            message.copy(
                                parentId = event.messageId,
                                providerId = event.providerId,
                                model = event.model,
                            )
                        else -> message
                    }
                }
            else -> appendQueuedTurn(messages, event, at)
        }
    }

    private fun appendQueuedTurn(
        messages: List<UiMessage>,
        event: AgentStreamEvent.TurnStarted,
        at: Long?,
    ): List<UiMessage> {
        val settled = settleStreamingReply(messages, at)
        val parentId =
            event.parentId?.let { parent ->
                parent.takeIf { id -> settled.any { it.id == id } } ?: replyId
            }
        val question =
            UiMessage(
                id = event.messageId,
                role = MessageRole.User,
                blocks = listOf(UiBlock.Text(event.content)),
                parentId = parentId,
                createdAt = at,
            )
        val reply = placeholderReply(event.messageId, event.providerId, event.model)
        replyId = reply.id
        return settled + question + reply
    }

    private fun startStep(
        messages: List<UiMessage>,
        event: AgentStreamEvent.StepStarted,
        at: Long?,
    ): List<UiMessage> {
        blockSlots.clear()
        val emptyPlaceholder = messages.any { it.id == replyId && it.blocks.isEmpty() }
        val next =
            if (emptyPlaceholder) {
                messages.withReply {
                    it.copy(
                        id = event.messageId,
                        providerId = event.providerId,
                        model = event.model,
                    )
                }
            } else {
                val settled = settleStreamingReply(messages, at)
                val parentId =
                    event.parentId.takeIf { id -> settled.any { it.id == id } } ?: replyId
                settled +
                    UiMessage(
                        id = event.messageId,
                        role = MessageRole.Assistant,
                        status = MessageStatus.Streaming,
                        providerId = event.providerId,
                        model = event.model,
                        parentId = parentId,
                    )
            }
        replyId = event.messageId
        return next
    }

    private fun addText(
        messages: List<UiMessage>,
        event: AgentStreamEvent.TextDelta,
        at: Long?,
    ): List<UiMessage> {
        closeOpenThinking(at)
        val existing = blockSlots[event.blockIndex] as? UiBlock.Text
        blockSlots[event.blockIndex] =
            UiBlock.Text(if (existing == null) event.content else existing.text + event.content)
        return syncBlocks(messages)
    }

    private fun addThinking(
        messages: List<UiMessage>,
        event: AgentStreamEvent.ThinkingDelta,
        at: Long?,
    ): List<UiMessage> {
        closeOpenThinking(at, exceptIndex = event.blockIndex)
        val existing = blockSlots[event.blockIndex] as? UiBlock.Thinking
        blockSlots[event.blockIndex] =
            if (existing == null) {
                UiBlock.Thinking(event.content, startedAt = at)
            } else {
                existing.copy(
                    thinking = existing.thinking + event.content,
                    startedAt = existing.startedAt ?: at,
                )
            }
        return syncBlocks(messages)
    }

    private fun startToolCall(
        messages: List<UiMessage>,
        event: AgentStreamEvent.ToolCallStarted,
        at: Long?,
    ): List<UiMessage> {
        closeOpenThinking(at)
        blockSlots[event.blockIndex] =
            UiToolCall(
                id = event.callId,
                name = event.name,
                arguments = event.arguments,
                running = true,
                startedAt = at,
            )
        return syncBlocks(messages)
    }

    private fun updateToolCall(
        messages: List<UiMessage>,
        event: AgentStreamEvent.ToolCallUpdated,
    ): List<UiMessage> {
        updateCallSlot(event.callId) { it.copy(output = it.output + event.outputDelta) }
        return syncBlocks(messages)
    }

    private fun finishToolCall(
        messages: List<UiMessage>,
        event: AgentStreamEvent.ToolCallFinished,
        at: Long?,
    ): List<UiMessage> {
        updateCallSlot(event.callId) {
            it.copy(
                output = event.content,
                details = event.details,
                isError = event.isError,
                running = false,
                finishedAt = at,
            )
        }
        return syncBlocks(messages)
    }

    private fun closeOpenThinking(at: Long?, exceptIndex: Int = -1) {
        for ((index, block) in blockSlots.entries) {
            if (index != exceptIndex && block is UiBlock.Thinking && block.isOpen()) {
                blockSlots[index] = block.copy(finishedAt = at)
            }
        }
    }

    private inline fun updateCallSlot(callId: String, update: (UiToolCall) -> UiToolCall) {
        for ((index, block) in blockSlots.entries) {
            if (block is UiToolCall && block.id == callId) {
                blockSlots[index] = update(block)
            }
        }
    }

    private fun syncBlocks(messages: List<UiMessage>): List<UiMessage> {
        val ordered = blockSlots.entries.sortedBy { it.key }.map { it.value }
        return messages.withReply { it.copy(blocks = ordered) }
    }

    private fun settleStreamingReply(messages: List<UiMessage>, at: Long?): List<UiMessage> =
        messages.withReply { reply ->
            if (reply.status == MessageStatus.Streaming) {
                reply.settled(MessageStatus.Done, at)
            } else {
                reply
            }
        }

    private fun settleReply(
        messages: List<UiMessage>,
        status: MessageStatus,
        at: Long?,
        error: UiText? = null,
    ): List<UiMessage> = messages.withReply { it.settled(status, at, error) }

    private inline fun List<UiMessage>.withReply(
        update: (UiMessage) -> UiMessage
    ): List<UiMessage> = map { if (it.id == replyId) update(it) else it }
}

private fun placeholderReply(questionId: String, providerId: String, model: String) =
    UiMessage(
        id = "$questionId:reply",
        role = MessageRole.Assistant,
        status = MessageStatus.Streaming,
        providerId = providerId,
        model = model,
        parentId = questionId,
    )

private fun UiBlock.Thinking.isOpen(): Boolean = startedAt != null && finishedAt == null

private fun UiMessage.settled(
    nextStatus: MessageStatus,
    at: Long?,
    nextError: UiText? = error,
): UiMessage =
    copy(
        status = nextStatus,
        error = nextError,
        blocks =
            blocks.map { block ->
                when (block) {
                    is UiBlock.Thinking ->
                        if (block.isOpen()) block.copy(finishedAt = at) else block
                    is UiToolCall -> if (block.running) block.copy(running = false) else block
                    is UiBlock.Text -> block
                }
            },
    )
