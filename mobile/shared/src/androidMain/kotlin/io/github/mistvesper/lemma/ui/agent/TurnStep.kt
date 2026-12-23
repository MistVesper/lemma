package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.Immutable
import io.github.mistvesper.lemma.core.ContentBlock
import io.github.mistvesper.lemma.core.Message
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.MessageStatus
import io.github.mistvesper.lemma.core.ThinkingBlock
import io.github.mistvesper.lemma.core.ToolCallBlock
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
 * without a result, while the turn is [open]. A thinking block runs until its block closes, and
 * only in the final step of an [open] turn.
 */
internal fun buildTurnSteps(items: List<Message>, open: Boolean): List<TurnStep> {
    val finalIndex = items.indexOfLast { it.role == MessageRole.ASSISTANT }
    val finalDone = !open && items.getOrNull(finalIndex)?.status == MessageStatus.DONE
    val steps = mutableListOf<Pair<TurnStep, Boolean>>()
    items.forEachIndexed { index, step ->
        if (step.role != MessageRole.ASSISTANT) return@forEachIndexed
        val laterStepDone = finalDone && index < finalIndex
        val results = resultsAfter(items, index)
        step.blocks.forEachIndexed { blockIndex, block ->
            when (block) {
                is ContentBlock.Thinking ->
                    thinkingStep(step, block.v1, blockIndex, open && index == finalIndex)?.let {
                        steps += it to false
                    }
                is ContentBlock.ToolCall -> {
                    val call = block.v1
                    steps += toolStep(call, results[call.id], open) to laterStepDone
                }
                is ContentBlock.Text,
                is ContentBlock.WebSearch -> Unit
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
        if (message.role == MessageRole.ASSISTANT) break
        val result = message.toolResult
        if (result != null) put(result.toolCallId, message)
    }
}

private fun thinkingStep(
    step: Message,
    block: ThinkingBlock,
    blockIndex: Int,
    streaming: Boolean,
): TurnStep? {
    if (block.thinking.isEmpty() && block.startedAt == null) return null
    return TurnStep(
        id = "${step.id}:thinking:$blockIndex",
        toolName = null,
        argument = block.thinking.lineSequence().firstOrNull { it.isNotBlank() }?.trim().orEmpty(),
        startedAt = block.startedAt,
        finishedAt = block.finishedAt,
        running = streaming && block.finishedAt == null,
        detail = StepDetail.Prose(block.thinking),
    )
}

/**
 * The step of [call] with its [result]; a settled result's step is parsed once per result object,
 * so a running turn rebuilt on every streamed frame reuses its finished calls.
 */
private fun toolStep(call: ToolCallBlock, result: Message?, open: Boolean): TurnStep {
    if (result == null) return describeCall(call, null, running = open)
    if (result.id.startsWith("tool-call:")) return describeCall(call, result, running = true)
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
    val toolResult = result?.toolResult
    val run =
        ToolCallRun(
            name = call.name,
            arguments = call.arguments,
            output =
                if (result == null) {
                    ""
                } else {
                    result.blocks.filterIsInstance<ContentBlock.Text>().joinToString("\n") { it.v1 }
                },
            details = toolResult?.details.orEmpty(),
            isError = toolResult?.isError ?: false,
            running = running,
        )
    val argument = formatToolArgument(call.name, call.arguments)
    val output = parseToolOutput(run, argument)
    return TurnStep(
        id = call.id,
        toolName = call.name,
        argument = argument,
        startedAt = toolResult?.startedAt,
        finishedAt = toolResult?.finishedAt,
        running = running,
        detail = output.detail,
        via = output.via,
        isError = run.isError,
    )
}
