package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.core.ContentBlock
import io.github.mistvesper.lemma.core.Message
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.MessageStatus
import io.github.mistvesper.lemma.core.ThinkingBlock
import io.github.mistvesper.lemma.core.ToolCallBlock
import io.github.mistvesper.lemma.core.ToolResult

/** A text block of [text]. */
fun textOf(text: String): ContentBlock = ContentBlock.Text(text)

/** A thinking block of [text] between [startedAt] and [finishedAt], in epoch milliseconds. */
fun thinkingOf(text: String, startedAt: Long? = null, finishedAt: Long? = null): ContentBlock =
    ContentBlock.Thinking(
        ThinkingBlock(thinking = text, startedAt = startedAt, finishedAt = finishedAt)
    )

/** A call [id] of tool [name] with [arguments]. */
fun callOf(id: String, name: String = "bash", arguments: String = "{}"): ContentBlock =
    ContentBlock.ToolCall(ToolCallBlock(id = id, name = name, arguments = arguments))

/** A user message [id] under [parentId] asking [text]. */
fun askOf(id: String, parentId: String? = null, text: String = id): Message =
    Message(
        id = id,
        parentId = parentId,
        role = MessageRole.USER,
        blocks = listOf(textOf(text)),
        providerId = null,
        model = null,
        status = MessageStatus.DONE,
        createdAt = 0L,
        failure = null,
        toolResult = null,
        label = null,
        contentFiltered = false,
    )

/** An assistant step [id] under [parentId] with [blocks] and [status]. */
fun stepOf(
    id: String,
    parentId: String?,
    vararg blocks: ContentBlock,
    status: MessageStatus = MessageStatus.DONE,
): Message =
    Message(
        id = id,
        parentId = parentId,
        role = MessageRole.ASSISTANT,
        blocks = blocks.toList(),
        providerId = "openai",
        model = "gpt-4o",
        status = status,
        createdAt = 0L,
        failure = null,
        toolResult = null,
        label = null,
        contentFiltered = false,
    )

/** The settled result [id] of call [callId] under [parentId] with [output]. */
fun resultOf(
    id: String,
    parentId: String?,
    callId: String,
    output: String = "out",
    isError: Boolean = false,
): Message =
    Message(
        id = id,
        parentId = parentId,
        role = MessageRole.TOOL,
        blocks = listOf(textOf(output)),
        providerId = null,
        model = null,
        status = MessageStatus.DONE,
        createdAt = 0L,
        failure = null,
        toolResult =
            ToolResult(
                toolCallId = callId,
                toolName = "bash",
                isError = isError,
                details = null,
                startedAt = null,
                finishedAt = null,
            ),
        label = null,
        contentFiltered = false,
    )
