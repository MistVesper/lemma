package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.ClientContentBlock
import io.github.mistvesper.lemma.client.ClientMessage
import io.github.mistvesper.lemma.client.ClientToolResult
import io.github.mistvesper.lemma.client.MessageStatus
import io.github.mistvesper.lemma.i18n.UiText

/** Who wrote a message; the session view hides tool messages and shows them in the tool calls. */
internal enum class MessageRole {
    User,
    Assistant,
    Tool,
}

/** One ordered content block of a [UiMessage]: text, model thinking, or a [UiToolCall]. */
internal sealed interface UiBlock {

    data class Text(val text: String) : UiBlock

    data class Thinking(
        val thinking: String,
        val startedAt: Long? = null,
        val finishedAt: Long? = null,
    ) : UiBlock
}

/**
 * A tool call block with its live or settled [output] and structured UI [details] JSON; [isError]
 * marks a failed call.
 */
internal data class UiToolCall(
    val id: String,
    val name: String,
    val arguments: String,
    val running: Boolean,
    val output: String = "",
    val details: String = "",
    val isError: Boolean = false,
    val startedAt: Long? = null,
    val finishedAt: Long? = null,
) : UiBlock

/**
 * A message as the session view shows it, a node of the session's message tree under [parentId].
 * [blocks] preserves exact block order; [content] concatenates non-empty text blocks, and
 * [toolCalls] lists tool call blocks in order. [error] describes a failed message, and a tool
 * message carries execution metadata in [toolResult]. Instants are epoch milliseconds.
 */
internal data class UiMessage(
    val id: String,
    val role: MessageRole,
    val blocks: List<UiBlock> = emptyList(),
    val status: MessageStatus = MessageStatus.Done,
    val providerId: String? = null,
    val model: String? = null,
    val toolResult: ClientToolResult? = null,
    val error: UiText? = null,
    val parentId: String? = null,
    val label: String? = null,
    val createdAt: Long? = null,
) {
    val content: String
        get() =
            blocks
                .filterIsInstance<UiBlock.Text>()
                .map { it.text }
                .filter { it.isNotEmpty() }
                .joinToString("\n\n")

    val toolCalls: List<UiToolCall>
        get() = blocks.filterIsInstance<UiToolCall>()
}

internal fun ClientMessage.toUiMessage(): UiMessage =
    UiMessage(
        id = id,
        role =
            when (role) {
                "user" -> MessageRole.User
                "tool" -> MessageRole.Tool
                else -> MessageRole.Assistant
            },
        blocks = blocks.map { it.toUiBlock() },
        status = status,
        providerId = providerId,
        model = model,
        toolResult = toolResult,
        error = error.takeIf { it.isNotEmpty() }?.let(UiText::Raw),
        parentId = parentId,
        label = label,
        createdAt = createdAt,
    )

/** These messages with each tool message's output, details, and instants folded onto its call. */
internal fun List<UiMessage>.withToolResults(): List<UiMessage> {
    val results = mapNotNull { message ->
        val result = message.toolResult ?: return@mapNotNull null
        val output = message.blocks.filterIsInstance<UiBlock.Text>().joinToString("\n") { it.text }
        result.toolCallId to (output to result)
    }
        .toMap()
    if (results.isEmpty()) return this
    return map { message ->
        if (message.role != MessageRole.Assistant || message.toolCalls.isEmpty()) {
            message
        } else {
            message.copy(
                blocks =
                    message.blocks.map { block ->
                        if (block !is UiToolCall) {
                            block
                        } else {
                            val (output, result) = results[block.id] ?: return@map block
                            block.copy(
                                output = output,
                                details = result.details,
                                isError = result.isError,
                                running = false,
                                startedAt = result.startedAt,
                                finishedAt = result.finishedAt,
                            )
                        }
                    }
            )
        }
    }
}

private fun ClientContentBlock.toUiBlock(): UiBlock =
    when (this) {
        is ClientContentBlock.Text -> UiBlock.Text(text)
        is ClientContentBlock.Thinking -> UiBlock.Thinking(thinking, startedAt, finishedAt)
        is ClientContentBlock.ToolCall -> UiToolCall(id, name, arguments, running = false)
    }
