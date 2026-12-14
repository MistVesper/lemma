package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.Immutable
import io.github.mistvesper.gen.lemma.v1.ContentBlock
import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.gen.lemma.v1.MessageRole as ProtoMessageRole
import io.github.mistvesper.gen.lemma.v1.MessageStatus as ProtoMessageStatus
import io.github.mistvesper.gen.lemma.v1.ToolResult
import io.github.mistvesper.lemma.client.epochMillis
import io.github.mistvesper.lemma.i18n.UiText

/** Lifecycle state of a message shown in the session view. */
internal enum class UiMessageStatus {
    Streaming,
    Done,
    Aborted,
    Error,
}

/** Who wrote a message; the session view hides tool messages and shows them in the tool calls. */
internal enum class MessageRole {
    User,
    Assistant,
    Tool,
}

/** Tool execution metadata attached to a tool result message. */
@Immutable
internal data class UiToolResult(
    val toolCallId: String,
    val toolName: String,
    val isError: Boolean,
    val details: String = "",
    val startedAt: Long? = null,
    val finishedAt: Long? = null,
)

/** One ordered content block of a [UiMessage]: text, model thinking, or a [UiToolCall]. */
@Immutable
internal sealed interface UiBlock {

    @Immutable data class Text(val text: String) : UiBlock

    @Immutable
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
@Immutable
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
 * An immutable message node of the session's message tree under [parentId]. [blocks] preserves
 * exact block order; [content] concatenates non-empty text blocks, and [toolCalls] lists tool call
 * blocks in order.
 */
@Immutable
internal data class UiMessage(
    val id: String,
    val role: MessageRole,
    val blocks: List<UiBlock> = emptyList(),
    val status: UiMessageStatus = UiMessageStatus.Done,
    val providerId: String? = null,
    val model: String? = null,
    val toolResult: UiToolResult? = null,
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

/** Converts a Protobuf [Message] directly into an immutable [UiMessage]. */
internal fun Message.toUiMessage(): UiMessage =
    UiMessage(
        id = id,
        role = role.toMessageRole(),
        blocks = blocksList.mapNotNull { it.toUiBlockOrNull() },
        status = status.toUiStatus(),
        providerId = providerId.ifBlank { null },
        model = model.ifBlank { null },
        toolResult = if (hasToolResult()) toolResult.toUiToolResult() else null,
        error = error.takeIf { it.isNotEmpty() }?.let(UiText::Raw),
        parentId = if (hasParentId()) parentId.ifEmpty { null } else null,
        label = if (hasLabel()) label.ifBlank { null } else null,
        createdAt = if (hasCreatedAt()) createdAt.epochMillis() else null,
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

private fun ProtoMessageRole.toMessageRole(): MessageRole =
    when (this) {
        ProtoMessageRole.MESSAGE_ROLE_USER -> MessageRole.User
        ProtoMessageRole.MESSAGE_ROLE_TOOL -> MessageRole.Tool
        else -> MessageRole.Assistant
    }

private fun ProtoMessageStatus.toUiStatus(): UiMessageStatus =
    when (this) {
        ProtoMessageStatus.MESSAGE_STATUS_ABORTED -> UiMessageStatus.Aborted
        ProtoMessageStatus.MESSAGE_STATUS_ERROR -> UiMessageStatus.Error
        else -> UiMessageStatus.Done
    }

private fun ContentBlock.toUiBlockOrNull(): UiBlock? {
    val kind: ContentBlock.KindCase = kindCase
    return when (kind) {
        ContentBlock.KindCase.TEXT -> UiBlock.Text(text.text)
        ContentBlock.KindCase.THINKING ->
            UiBlock.Thinking(
                thinking = thinking.thinking,
                startedAt = if (thinking.hasStartedAt()) thinking.startedAt.epochMillis() else null,
                finishedAt =
                    if (thinking.hasFinishedAt()) thinking.finishedAt.epochMillis() else null,
            )
        ContentBlock.KindCase.TOOL_CALL ->
            UiToolCall(
                id = toolCall.id,
                name = toolCall.name,
                arguments = toolCall.arguments,
                running = false,
            )
        else -> null
    }
}

private fun ToolResult.toUiToolResult(): UiToolResult =
    UiToolResult(
        toolCallId = toolCallId,
        toolName = toolName,
        isError = isError,
        details = details,
        startedAt = if (hasStartedAt()) startedAt.epochMillis() else null,
        finishedAt = if (hasFinishedAt()) finishedAt.epochMillis() else null,
    )
