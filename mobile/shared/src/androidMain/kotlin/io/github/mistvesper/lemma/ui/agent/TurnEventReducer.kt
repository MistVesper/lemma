package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.BlockDelta
import io.github.mistvesper.gen.lemma.v1.SessionEvent
import io.github.mistvesper.gen.lemma.v1.ToolCallStarted
import io.github.mistvesper.gen.lemma.v1.ToolCallUpdated
import io.github.mistvesper.gen.lemma.v1.TurnOutcome
import io.github.mistvesper.lemma.client.epochMillis
import io.github.mistvesper.lemma.i18n.UiText

/**
 * Result of reducing [SessionEvent]s against the active live turn: [liveMessages] stays scoped to
 * the active turn while [completedMessages] holds any prior turn promoted on a queued follow-up.
 */
internal data class ReduceResult(
    val liveMessages: List<UiMessage>,
    val completedMessages: List<UiMessage> = emptyList(),
    val structural: Boolean = false,
    val queuedCount: Int? = null,
)

/**
 * Applies Protobuf [SessionEvent]s directly onto the active turn's messages, preserving unique IDs,
 * ordering blocks by `blockIndex`, and hydrating committed messages from `MessageSettled`.
 */
internal class TurnEventReducer(private var initialQuestionId: String?, replyId: String) {
    var replyId: String = replyId
        private set

    private val blockSlots = mutableMapOf<Int, UiBlock>()

    fun applyBatch(messages: List<UiMessage>, events: List<SessionEvent>): ReduceResult {
        var live = messages
        var completed = emptyList<UiMessage>()
        var structural = false
        var queuedCount: Int? = null
        for (event in events) {
            val step = apply(live, event)
            live = step.liveMessages
            if (step.completedMessages.isNotEmpty()) {
                completed = completed.mergeById(step.completedMessages)
            }
            if (step.structural) structural = true
            if (step.queuedCount != null) queuedCount = step.queuedCount
        }
        return ReduceResult(live, completed, structural, queuedCount)
    }

    fun apply(messages: List<UiMessage>, event: SessionEvent): ReduceResult {
        val at = if (event.hasOccurredAt()) event.occurredAt.epochMillis() else null
        val kind: SessionEvent.KindCase = event.kindCase
        return when (kind) {
            SessionEvent.KindCase.TURN_STARTED -> {
                blockSlots.clear()
                val pending = initialQuestionId
                initialQuestionId = null
                val (result, nextReplyId) =
                    reduceTurnStarted(messages, replyId, pending, event.turnStarted, at)
                replyId = nextReplyId
                result
            }
            SessionEvent.KindCase.STEP_STARTED -> {
                blockSlots.clear()
                val next = reduceStepStarted(messages, replyId, event.stepStarted, at)
                replyId = event.stepStarted.messageId
                ReduceResult(next, structural = true)
            }
            SessionEvent.KindCase.BLOCK_DELTA ->
                ReduceResult(applyDelta(messages, event.blockDelta, at), structural = false)
            SessionEvent.KindCase.TOOL_CALL_STARTED ->
                ReduceResult(startToolCall(messages, event.toolCallStarted, at), structural = true)
            SessionEvent.KindCase.TOOL_CALL_UPDATED ->
                ReduceResult(updateToolCall(messages, event.toolCallUpdated), structural = false)
            SessionEvent.KindCase.MESSAGE_SETTLED ->
                ReduceResult(
                    settleMessage(messages, event.messageSettled.message.toUiMessage(), at),
                    structural = true,
                )
            SessionEvent.KindCase.QUEUE_UPDATED ->
                ReduceResult(
                    messages,
                    structural = true,
                    queuedCount = event.queueUpdated.itemsCount,
                )
            SessionEvent.KindCase.TURN_DONE ->
                ReduceResult(settleReply(messages, UiMessageStatus.Done, at), structural = true)
            SessionEvent.KindCase.TURN_ABORTED ->
                ReduceResult(settleReply(messages, UiMessageStatus.Aborted, at), structural = true)
            SessionEvent.KindCase.TURN_ERROR ->
                ReduceResult(
                    settleReply(
                        messages,
                        UiMessageStatus.Error,
                        at,
                        event.turnError.message.ifEmpty { null }?.let(UiText::Raw),
                    ),
                    structural = true,
                )
            else -> ReduceResult(messages)
        }
    }

    /** Settles the current reply from a trailing [TurnOutcome] when no terminal event arrived. */
    fun applyOutcome(messages: List<UiMessage>, outcome: TurnOutcome): List<UiMessage> {
        val kind: TurnOutcome.KindCase = outcome.kindCase
        return when (kind) {
            TurnOutcome.KindCase.ABORTED -> settleReply(messages, UiMessageStatus.Aborted, null)
            TurnOutcome.KindCase.ERROR ->
                settleReply(
                    messages,
                    UiMessageStatus.Error,
                    null,
                    outcome.error.message.ifEmpty { null }?.let(UiText::Raw),
                )
            else -> settleReply(messages, UiMessageStatus.Done, null)
        }
    }

    /** Marks the current reply failed with [error] when starting or reconnecting fails. */
    fun fail(messages: List<UiMessage>, error: UiText): List<UiMessage> =
        settleReply(messages, UiMessageStatus.Error, at = null, error = error)

    private fun settleMessage(
        messages: List<UiMessage>,
        settled: UiMessage,
        at: Long?,
    ): List<UiMessage> {
        val applied = applySettledMessage(messages, replyId, initialQuestionId, settled, at)
        replyId = applied.nextReplyId
        if (applied.clearedPlaceholder) initialQuestionId = null
        applied.blocks?.let { blocks ->
            blockSlots.clear()
            blocks.forEachIndexed { index, block -> blockSlots[index] = block }
        }
        if (settled.role == MessageRole.Tool) {
            settled.toolResult?.let { result ->
                val output =
                    settled.blocks.filterIsInstance<UiBlock.Text>().joinToString("\n") { it.text }
                updateCallSlot(result.toolCallId) { call ->
                    call.copy(
                        output = output,
                        details = result.details,
                        isError = result.isError,
                        running = false,
                        startedAt = result.startedAt ?: call.startedAt,
                        finishedAt = result.finishedAt ?: at,
                    )
                }
            }
        }
        return applied.messages
    }

    private fun applyDelta(
        messages: List<UiMessage>,
        delta: BlockDelta,
        at: Long?,
    ): List<UiMessage> {
        val part: BlockDelta.PartCase = delta.partCase
        return when (part) {
            BlockDelta.PartCase.TEXT -> {
                closeOpenThinking(at)
                val existing = blockSlots[delta.blockIndex] as? UiBlock.Text
                blockSlots[delta.blockIndex] =
                    UiBlock.Text(
                        if (existing == null) delta.text.content
                        else existing.text + delta.text.content
                    )
                syncBlocks(messages)
            }
            BlockDelta.PartCase.THINKING -> {
                closeOpenThinking(at, exceptIndex = delta.blockIndex)
                val existing = blockSlots[delta.blockIndex] as? UiBlock.Thinking
                blockSlots[delta.blockIndex] =
                    if (existing == null) {
                        UiBlock.Thinking(delta.thinking.content, startedAt = at)
                    } else {
                        existing.copy(
                            thinking = existing.thinking + delta.thinking.content,
                            startedAt = existing.startedAt ?: at,
                        )
                    }
                syncBlocks(messages)
            }
            else -> messages
        }
    }

    private fun startToolCall(
        messages: List<UiMessage>,
        event: ToolCallStarted,
        at: Long?,
    ): List<UiMessage> {
        closeOpenThinking(at)
        val existing =
            blockSlots.entries.firstOrNull { (_, block) ->
                block is UiToolCall && block.id == event.callId
            }
        if (existing != null) {
            val previous = existing.value as UiToolCall
            blockSlots[existing.key] =
                previous.copy(running = true, startedAt = previous.startedAt ?: at)
        } else {
            blockSlots[event.blockIndex] =
                UiToolCall(
                    id = event.callId,
                    name = event.name,
                    arguments = event.arguments,
                    running = true,
                    startedAt = at,
                )
        }
        return syncBlocks(messages)
    }

    private fun updateToolCall(messages: List<UiMessage>, event: ToolCallUpdated): List<UiMessage> {
        updateCallSlot(event.callId) { it.copy(output = it.output + event.outputDelta) }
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
            if (block is UiToolCall && block.id == callId) blockSlots[index] = update(block)
        }
    }

    private fun syncBlocks(messages: List<UiMessage>): List<UiMessage> {
        val ordered = blockSlots.entries.sortedBy { it.key }.map { it.value }
        return messages.withReply { it.copy(blocks = ordered) }
    }

    private fun settleReply(
        messages: List<UiMessage>,
        status: UiMessageStatus,
        at: Long?,
        error: UiText? = null,
    ): List<UiMessage> = messages.withReply { it.settled(status, at, error) }

    private inline fun List<UiMessage>.withReply(
        update: (UiMessage) -> UiMessage
    ): List<UiMessage> = map { if (it.id == replyId) update(it) else it }
}
