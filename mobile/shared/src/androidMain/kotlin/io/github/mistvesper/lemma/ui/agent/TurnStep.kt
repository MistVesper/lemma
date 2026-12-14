package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.Immutable

private val ARGUMENT_KEYS =
    mapOf(
        "read_file" to "path",
        "write_file" to "path",
        "bash" to "command",
        "web_search" to "query",
        "web_fetch" to "url",
    )

/**
 * One row of a reply's step timeline: a thinking block, or a tool call when [toolName] is set.
 * [argument] is the short text the row shows; [detail] the full content it opens. A failed call is
 * [selfHealed] when a later call succeeded or a later step settled the reply. Instants are epoch
 * milliseconds.
 */
@Immutable
internal data class TurnStep(
    val id: String,
    val toolName: String?,
    val argument: String,
    val startedAt: Long?,
    val finishedAt: Long?,
    val running: Boolean,
    val detail: StepDetail,
    val via: String? = null,
    val isError: Boolean = false,
    val selfHealed: Boolean = false,
) {
    /** Whether [argument] reads as prose rather than code: thinking and web search queries. */
    val plainArgument
        get() = toolName == null || toolName == "web_search"
}

/** The steps of a reply's assistant [messages] in exact block generation order. */
internal fun buildTurnSteps(messages: List<UiMessage>): List<TurnStep> {
    val calls = messages.flatMap { it.toolCalls }
    val lastSuccess = calls.indexOfLast { !it.running && !it.isError }
    val settled = messages.lastOrNull()?.status == UiMessageStatus.Done
    return buildList {
        var callIndex = 0
        messages.forEachIndexed { index, message ->
            val laterStepSettled = settled && index < messages.lastIndex
            var thinkingIndex = 0
            for (block in message.blocks) {
                if (block is UiBlock.Thinking) {
                    if (block.thinking.isNotEmpty() || block.startedAt != null) {
                        add(thinkingStep(message, block, thinkingIndex))
                    }
                    thinkingIndex++
                } else if (block is UiToolCall) {
                    add(
                        toolStep(
                            block,
                            block.isError && (laterStepSettled || callIndex < lastSuccess),
                        )
                    )
                    callIndex++
                }
            }
        }
    }
}

/** The display argument of a call to [name]: its path, command, query, or URL, else [arguments]. */
internal fun formatToolArgument(name: String, arguments: String): String {
    val key = ARGUMENT_KEYS[name] ?: return arguments
    return parseJsonObject(arguments)?.nonEmptyString(key) ?: arguments
}

private fun thinkingStep(message: UiMessage, block: UiBlock.Thinking, index: Int) =
    TurnStep(
        id = "${message.id}:thinking:$index",
        toolName = null,
        argument = block.thinking.lineSequence().firstOrNull { it.isNotBlank() }?.trim().orEmpty(),
        startedAt = block.startedAt,
        finishedAt = block.finishedAt,
        running = message.status == UiMessageStatus.Streaming && block.finishedAt == null,
        detail = StepDetail.Prose(block.thinking),
    )

private fun toolStep(call: UiToolCall, selfHealed: Boolean): TurnStep {
    val argument = formatToolArgument(call.name, call.arguments)
    val output = parseToolOutput(call, argument)
    return TurnStep(
        id = call.id,
        toolName = call.name,
        argument = argument,
        startedAt = call.startedAt,
        finishedAt = call.finishedAt,
        running = call.running,
        detail = output.detail,
        via = output.via,
        isError = call.isError,
        selfHealed = selfHealed,
    )
}
