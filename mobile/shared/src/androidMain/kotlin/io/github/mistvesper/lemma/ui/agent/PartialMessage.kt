package io.github.mistvesper.lemma.ui.agent

import com.google.protobuf.Timestamp
import io.github.mistvesper.gen.lemma.v1.BlockDelta
import io.github.mistvesper.gen.lemma.v1.ContentBlock
import io.github.mistvesper.gen.lemma.v1.Failure
import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.gen.lemma.v1.MessageRole
import io.github.mistvesper.gen.lemma.v1.MessageStatus
import io.github.mistvesper.gen.lemma.v1.StepStarted
import io.github.mistvesper.gen.lemma.v1.ToolCallStarted
import io.github.mistvesper.gen.lemma.v1.contentBlock
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.message
import io.github.mistvesper.gen.lemma.v1.textBlock
import io.github.mistvesper.gen.lemma.v1.thinkingBlock
import io.github.mistvesper.gen.lemma.v1.toolResult

/** A user message under [parentId] whose only block is the text [content]. */
internal fun userMessage(
    id: String,
    parentId: String?,
    content: String,
    createdAt: Timestamp?,
): Message = message {
    this.id = id
    if (parentId != null) this.parentId = parentId
    role = MessageRole.MESSAGE_ROLE_USER
    blocks += textContent(content)
    if (createdAt != null) this.createdAt = createdAt
}

/** The empty assistant step that [step] opens. */
internal fun assistantStep(step: StepStarted, createdAt: Timestamp?): Message = message {
    id = step.messageId
    if (step.parentId.isNotEmpty()) parentId = step.parentId
    role = MessageRole.MESSAGE_ROLE_ASSISTANT
    providerId = step.providerId
    model = step.model
    if (createdAt != null) this.createdAt = createdAt
}

/**
 * The tool result of running [call] under [parentId], keyed `tool-call:<callId>` until the engine
 * settles it under its own ID.
 */
internal fun runningToolResult(
    call: ToolCallStarted,
    parentId: String?,
    startedAt: Timestamp?,
): Message = message {
    id = "tool-call:${call.callId}"
    if (parentId != null) this.parentId = parentId
    role = MessageRole.MESSAGE_ROLE_TOOL
    if (startedAt != null) createdAt = startedAt
    toolResult = toolResult {
        toolCallId = call.callId
        toolName = call.name
        if (startedAt != null) this.startedAt = startedAt
    }
}

/**
 * The assistant message that records how a turn ended after [parentId] when the turn holds no
 * assistant step to carry the outcome.
 */
internal fun outcomeMessage(
    parentId: String,
    status: MessageStatus,
    failure: Failure?,
    createdAt: Timestamp?,
): Message = message {
    id = "$parentId:outcome"
    this.parentId = parentId
    role = MessageRole.MESSAGE_ROLE_ASSISTANT
    this.status = status
    if (failure != null) this.failure = failure
    if (createdAt != null) this.createdAt = createdAt
}

/**
 * This message with the streamed text or thinking [delta] appended to the block at its visible
 * index, or to a new block when that index holds another kind; the delta closes the other open
 * thinking blocks at [at].
 */
internal fun Message.withBlockDelta(delta: BlockDelta, at: Timestamp?): Message {
    val index = delta.blockIndex
    val part: BlockDelta.PartCase = delta.partCase
    return when (part) {
        BlockDelta.PartCase.TEXT -> {
            val blocks = blocksList.closingThinking(at, keepIndex = -1)
            val existing = blocks.getOrNull(index)?.takeIf { it.hasText() }
            if (existing == null) {
                blocks += textContent(delta.text.content)
            } else {
                blocks[index] = textContent(existing.text.text + delta.text.content)
            }
            withBlocks(blocks)
        }
        BlockDelta.PartCase.THINKING -> {
            val blocks = blocksList.closingThinking(at, keepIndex = index)
            val existing = blocks.getOrNull(index)?.takeIf { it.hasThinking() }
            if (existing == null) {
                blocks += contentBlock {
                    thinking = thinkingBlock {
                        thinking = delta.thinking.content
                        if (at != null) startedAt = at
                    }
                }
            } else {
                val value = existing.thinking
                blocks[index] = contentBlock {
                    thinking = value.copy { thinking = value.thinking + delta.thinking.content }
                }
            }
            withBlocks(blocks)
        }
        BlockDelta.PartCase.PART_NOT_SET -> this
    }
}

/** This running tool result with [delta] appended to its output. */
internal fun Message.withToolOutput(delta: String): Message =
    withBlocks(
        listOf(textContent(blocksList.firstOrNull()?.let { it.text.text }.orEmpty() + delta))
    )

/**
 * This message settled locally with [status] and [failure], its open thinking blocks closed at
 * [at]; an unchanged message keeps its identity.
 */
internal fun Message.withStatus(status: MessageStatus, failure: Failure?, at: Timestamp?): Message {
    val blocks = blocksList.closingThinking(at, keepIndex = -1)
    val unchanged = blocks.indices.all { blocks[it] === blocksList[it] }
    val sameFailure = if (failure == null) !hasFailure() else failure == this.failure
    if (this.status == status && sameFailure && unchanged) return this
    return copy {
        this.status = status
        if (failure == null) clearFailure() else this.failure = failure
        this.blocks.clear()
        this.blocks.addAll(blocks)
    }
}

private fun Message.withBlocks(blocks: List<ContentBlock>): Message = copy {
    this.blocks.clear()
    this.blocks.addAll(blocks)
}

private fun List<ContentBlock>.closingThinking(
    at: Timestamp?,
    keepIndex: Int,
): MutableList<ContentBlock> =
    mapIndexedTo(ArrayList(size + 1)) { index, block ->
        val open = block.hasThinking() && !block.thinking.hasFinishedAt()
        if (at == null || index == keepIndex || !open) {
            block
        } else {
            contentBlock { thinking = block.thinking.copy { finishedAt = at } }
        }
    }

private fun textContent(text: String): ContentBlock = contentBlock {
    this.text = textBlock { this.text = text }
}
