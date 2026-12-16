package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.Immutable
import io.github.mistvesper.gen.lemma.v1.ContentBlock
import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.gen.lemma.v1.MessageRole
import io.github.mistvesper.gen.lemma.v1.MessageStatus
import io.github.mistvesper.gen.lemma.v1.ThinkingBlock
import io.github.mistvesper.gen.lemma.v1.ToolCallBlock
import io.github.mistvesper.gen.lemma.v1.ToolResult
import io.github.mistvesper.lemma.client.epochMillis
import java.util.Collections
import java.util.WeakHashMap

private val ARGUMENT_KEYS =
    mapOf(
        "read_file" to "path",
        "write_file" to "path",
        "bash" to "command",
        "web_search" to "query",
        "web_fetch" to "url",
    )

private val settledCalls: MutableMap<Message, SettledCall> =
    Collections.synchronizedMap(WeakHashMap())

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

/**
 * The steps of a turn's assistant steps and tool results ([items]) in block order. A tool call
 * pairs with the result between its step and the next one; it runs until that result settles or,
 * without a result, while the turn is [open].
 */
internal fun buildTurnSteps(items: List<Message>, open: Boolean): List<TurnStep> {
    val finalIndex = items.indexOfLast { it.role == MessageRole.MESSAGE_ROLE_ASSISTANT }
    val finalDone = items.getOrNull(finalIndex)?.status == MessageStatus.MESSAGE_STATUS_DONE
    val steps = mutableListOf<Pair<TurnStep, Boolean>>()
    items.forEachIndexed { index, step ->
        if (step.role != MessageRole.MESSAGE_ROLE_ASSISTANT) return@forEachIndexed
        val laterStepDone = finalDone && index < finalIndex
        val results = resultsAfter(items, index)
        step.blocksList.forEachIndexed { blockIndex, block ->
            val kind: ContentBlock.KindCase = block.kindCase
            when (kind) {
                ContentBlock.KindCase.THINKING ->
                    thinkingStep(step, block.thinking, blockIndex)?.let { steps += it to false }
                ContentBlock.KindCase.TOOL_CALL -> {
                    val call = block.toolCall
                    steps += toolStep(call, results[call.id], open) to laterStepDone
                }
                ContentBlock.KindCase.TEXT,
                ContentBlock.KindCase.WEB_SEARCH,
                ContentBlock.KindCase.KIND_NOT_SET -> Unit
            }
        }
    }
    val lastSuccess = steps.indexOfLast { (step) -> step.toolName != null && step.succeeded }
    return steps.mapIndexed { index, (step, laterStepDone) ->
        if (step.isError && (laterStepDone || index < lastSuccess)) step.copy(selfHealed = true)
        else step
    }
}

/** The display argument of a call to [name]: its path, command, query, or URL, else [arguments]. */
internal fun formatToolArgument(name: String, arguments: String): String {
    val key = ARGUMENT_KEYS[name] ?: return arguments
    return parseJsonObject(arguments)?.nonEmptyString(key) ?: arguments
}

private class SettledCall(val call: ToolCallBlock, val step: TurnStep)

private val TurnStep.succeeded
    get() = !running && !isError

private fun resultsAfter(items: List<Message>, stepIndex: Int): Map<String, Message> = buildMap {
    for (message in items.subList(stepIndex + 1, items.size)) {
        if (message.role == MessageRole.MESSAGE_ROLE_ASSISTANT) break
        if (message.hasToolResult()) put(message.toolResult.toolCallId, message)
    }
}

private fun thinkingStep(step: Message, block: ThinkingBlock, blockIndex: Int): TurnStep? {
    if (block.thinking.isEmpty() && !block.hasStartedAt()) return null
    return TurnStep(
        id = "${step.id}:thinking:$blockIndex",
        toolName = null,
        argument = block.thinking.lineSequence().firstOrNull { it.isNotBlank() }?.trim().orEmpty(),
        startedAt = if (block.hasStartedAt()) block.startedAt.epochMillis() else null,
        finishedAt = if (block.hasFinishedAt()) block.finishedAt.epochMillis() else null,
        running = !step.isSettled && !block.hasFinishedAt(),
        detail = StepDetail.Prose(block.thinking),
    )
}

/**
 * The step of [call] with its [result]; a settled result's step is parsed once per result object,
 * so a running turn rebuilt on every streamed frame reuses its finished calls.
 */
private fun toolStep(call: ToolCallBlock, result: Message?, open: Boolean): TurnStep {
    if (result == null) return describeCall(call, null, running = open)
    if (!result.isSettled) return describeCall(call, result, running = true)
    settledCalls[result]
        ?.takeIf { it.call === call }
        ?.let {
            return it.step
        }
    return describeCall(call, result, running = false).also {
        settledCalls[result] = SettledCall(call, it)
    }
}

private fun describeCall(call: ToolCallBlock, result: Message?, running: Boolean): TurnStep {
    val toolResult = if (result == null) ToolResult.getDefaultInstance() else result.toolResult
    val run =
        ToolCallRun(
            name = call.name,
            arguments = call.arguments,
            output =
                result
                    ?.blocksList
                    .orEmpty()
                    .filter { it.hasText() }
                    .joinToString("\n") {
                        it.text.text
                    },
            details = toolResult.details,
            isError = toolResult.isError,
            running = running,
        )
    val argument = formatToolArgument(call.name, call.arguments)
    val output = parseToolOutput(run, argument)
    return TurnStep(
        id = call.id,
        toolName = call.name,
        argument = argument,
        startedAt = if (toolResult.hasStartedAt()) toolResult.startedAt.epochMillis() else null,
        finishedAt = if (toolResult.hasFinishedAt()) toolResult.finishedAt.epochMillis() else null,
        running = running,
        detail = output.detail,
        via = output.via,
        isError = run.isError,
    )
}
