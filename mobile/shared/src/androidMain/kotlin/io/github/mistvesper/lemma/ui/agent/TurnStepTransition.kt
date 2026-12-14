package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.StepStarted
import io.github.mistvesper.gen.lemma.v1.TurnStarted
import io.github.mistvesper.lemma.i18n.UiText

/**
 * Applies a `TurnStarted` event onto the live turn, promoting a prior turn on queued follow-ups.
 */
internal fun reduceTurnStarted(
    messages: List<UiMessage>,
    replyId: String,
    pendingQuestionId: String?,
    event: TurnStarted,
    at: Long?,
): Pair<ReduceResult, String> =
    when {
        messages.any { it.id == event.messageId } -> {
            val reply = placeholderReply(event.messageId, event.providerId, event.model)
            val updated =
                messages.withoutDescendantsOf(event.messageId).map { message ->
                    if (
                        message.id == event.messageId &&
                            message.blocks.isEmpty() &&
                            event.content.isNotEmpty()
                    ) {
                        message.copy(blocks = listOf(UiBlock.Text(event.content)))
                    } else {
                        message
                    }
                }
            ReduceResult(liveMessages = updated + reply, structural = true) to reply.id
        }
        pendingQuestionId != null ->
            ReduceResult(
                liveMessages =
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
                    },
                structural = true,
            ) to replyId
        else -> {
            val completed = settleStreamingReply(messages, replyId, at)
            val parentId = event.parentId.ifEmpty { null }
            val question =
                UiMessage(
                    id = event.messageId,
                    role = MessageRole.User,
                    blocks = listOf(UiBlock.Text(event.content)),
                    parentId = parentId,
                    createdAt = at,
                )
            val reply = placeholderReply(event.messageId, event.providerId, event.model)
            ReduceResult(
                liveMessages = listOf(question, reply),
                completedMessages = completed,
                structural = true,
            ) to reply.id
        }
    }

/**
 * Applies a `StepStarted` event, binding an empty placeholder or appending a new assistant step.
 */
internal fun reduceStepStarted(
    messages: List<UiMessage>,
    replyId: String,
    event: StepStarted,
    at: Long?,
): List<UiMessage> {
    val emptyPlaceholder = messages.any { it.id == replyId && it.blocks.isEmpty() }
    return if (emptyPlaceholder) {
        messages.map { message ->
            if (message.id == replyId) {
                message.copy(
                    id = event.messageId,
                    providerId = event.providerId,
                    model = event.model,
                )
            } else {
                message
            }
        }
    } else {
        val settled = settleStreamingReply(messages, replyId, at)
        val parentId = event.parentId.takeIf { id -> settled.any { it.id == id } } ?: replyId
        settled.upsertById(
            UiMessage(
                id = event.messageId,
                role = MessageRole.Assistant,
                status = UiMessageStatus.Streaming,
                providerId = event.providerId,
                model = event.model,
                parentId = parentId,
            )
        )
    }
}

internal fun settleStreamingReply(
    messages: List<UiMessage>,
    replyId: String,
    at: Long?,
): List<UiMessage> = messages.map { reply ->
    if (reply.id == replyId && reply.status == UiMessageStatus.Streaming) {
        reply.settled(UiMessageStatus.Done, at)
    } else {
        reply
    }
}

internal fun placeholderReply(questionId: String, providerId: String, model: String) =
    UiMessage(
        id = "$questionId:reply",
        role = MessageRole.Assistant,
        status = UiMessageStatus.Streaming,
        providerId = providerId,
        model = model,
        parentId = questionId,
    )

internal fun UiBlock.Thinking.isOpen(): Boolean = startedAt != null && finishedAt == null

internal fun UiMessage.settled(
    nextStatus: UiMessageStatus,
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
