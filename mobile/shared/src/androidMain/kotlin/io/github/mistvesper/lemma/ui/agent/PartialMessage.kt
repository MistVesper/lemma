package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.core.BlockDelta
import io.github.mistvesper.lemma.core.ContentBlock
import io.github.mistvesper.lemma.core.Failure
import io.github.mistvesper.lemma.core.Message
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.MessageStatus
import io.github.mistvesper.lemma.core.StepStart
import io.github.mistvesper.lemma.core.ThinkingBlock
import io.github.mistvesper.lemma.core.ToolCallStart
import io.github.mistvesper.lemma.core.ToolResult

/** A user message under [parentId] whose only block is the text [content]. */
internal fun userMessage(
    id: String,
    parentId: String?,
    content: String,
    createdAt: Long?,
): Message =
    Message(
        id = id,
        parentId = parentId,
        role = MessageRole.USER,
        blocks = listOf(textContent(content)),
        providerId = null,
        model = null,
        status = MessageStatus.DONE,
        createdAt = createdAt ?: 0L,
        failure = null,
        toolResult = null,
        label = null,
        contentFiltered = false,
    )

/** The empty assistant step that [step] opens. */
internal fun assistantStep(step: StepStart, createdAt: Long?): Message =
    Message(
        id = step.messageId,
        parentId = step.parentId.takeIf { it.isNotEmpty() },
        role = MessageRole.ASSISTANT,
        blocks = emptyList(),
        providerId = step.providerId,
        model = step.model,
        status = MessageStatus.DONE,
        createdAt = createdAt ?: 0L,
        failure = null,
        toolResult = null,
        label = null,
        contentFiltered = false,
    )

/**
 * The tool result of running [call] under [parentId], keyed `tool-call:<callId>` until the engine
 * settles it under its own ID.
 */
internal fun runningToolResult(
    call: ToolCallStart,
    parentId: String?,
    startedAt: Long?,
): Message =
    Message(
        id = "tool-call:${call.callId}",
        parentId = parentId,
        role = MessageRole.TOOL,
        blocks = emptyList(),
        providerId = null,
        model = null,
        status = MessageStatus.DONE,
        createdAt = startedAt ?: 0L,
        failure = null,
        toolResult =
            ToolResult(
                toolCallId = call.callId,
                toolName = call.name,
                isError = false,
                details = null,
                startedAt = startedAt,
                finishedAt = null,
            ),
        label = null,
        contentFiltered = false,
    )

/**
 * The assistant message that records how a turn ended after [parentId] when the turn holds no
 * assistant step to carry the outcome.
 */
internal fun outcomeMessage(
    parentId: String,
    status: MessageStatus,
    failure: Failure?,
    createdAt: Long?,
): Message =
    Message(
        id = "$parentId:outcome",
        parentId = parentId,
        role = MessageRole.ASSISTANT,
        blocks = emptyList(),
        providerId = null,
        model = null,
        status = status,
        createdAt = createdAt ?: 0L,
        failure = failure,
        toolResult = null,
        label = null,
        contentFiltered = false,
    )

/**
 * This message with the streamed text or thinking [delta] appended to the block at its visible
 * index, or to a new block when that index holds another kind; the delta closes the other open
 * thinking blocks at [at].
 */
internal fun Message.withBlockDelta(delta: BlockDelta, thinking: Boolean, at: Long?): Message {
    val index = delta.blockIndex
    val blocks = blocks.closingThinking(at, keepIndex = if (thinking) index else -1)
    if (!thinking) {
        val existing = blocks.getOrNull(index) as? ContentBlock.Text
        if (existing == null) {
            blocks += textContent(delta.content)
        } else {
            blocks[index] = textContent(existing.v1 + delta.content)
        }
    } else {
        val existing = blocks.getOrNull(index) as? ContentBlock.Thinking
        if (existing == null) {
            blocks +=
                ContentBlock.Thinking(
                    ThinkingBlock(thinking = delta.content, startedAt = at, finishedAt = null)
                )
        } else {
            blocks[index] =
                ContentBlock.Thinking(
                    existing.v1.copy(thinking = existing.v1.thinking + delta.content)
                )
        }
    }
    return withBlocks(blocks)
}

/** This running tool result with [delta] appended to its output. */
internal fun Message.withToolOutput(delta: String): Message =
    withBlocks(
        listOf(textContent((blocks.firstOrNull() as? ContentBlock.Text)?.v1.orEmpty() + delta))
    )

/**
 * This message settled locally with [status] and [failure], its open thinking blocks closed at
 * [at]; an unchanged message keeps its identity.
 */
internal fun Message.withStatus(status: MessageStatus, failure: Failure?, at: Long?): Message {
    val blocks = blocks.closingThinking(at, keepIndex = -1)
    val unchanged = blocks.indices.all { blocks[it] === this.blocks[it] }
    val sameFailure = this.failure == failure
    if (this.status == status && sameFailure && unchanged) return this
    return copy(status = status, failure = failure, blocks = blocks)
}

private fun Message.withBlocks(blocks: List<ContentBlock>): Message = copy(blocks = blocks)

private fun List<ContentBlock>.closingThinking(
    at: Long?,
    keepIndex: Int,
): MutableList<ContentBlock> =
    mapIndexedTo(ArrayList(size + 1)) { index, block ->
        block.closingThinkingAt(at, index, keepIndex)
    }

/**
 * This thinking block closed at [at], and any other block unchanged: the block at [keepIndex] keeps
 * its thinking open, and so does a block whose thinking already closed.
 */
private fun ContentBlock.closingThinkingAt(at: Long?, index: Int, keepIndex: Int): ContentBlock {
    val thinking = this as? ContentBlock.Thinking ?: return this
    if (at == null || index == keepIndex || thinking.v1.finishedAt != null) return this
    return ContentBlock.Thinking(thinking.v1.copy(finishedAt = at))
}

private fun textContent(text: String): ContentBlock = ContentBlock.Text(text)
