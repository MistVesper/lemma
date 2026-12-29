package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.OPENAI_ENDPOINT
import io.github.mistvesper.lemma.core.ContentBlock
import io.github.mistvesper.lemma.core.Message
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.MessageStatus
import io.github.mistvesper.lemma.core.ThinkingBlock
import io.github.mistvesper.lemma.core.ToolCallBlock
import io.github.mistvesper.lemma.core.Usage
import io.github.mistvesper.lemma.surface.ReplyView
import io.github.mistvesper.lemma.surface.StepLabel
import io.github.mistvesper.lemma.surface.StepState
import io.github.mistvesper.lemma.surface.StepSummary
import io.github.mistvesper.lemma.surface.StepView
import io.github.mistvesper.lemma.surface.TurnState
import io.github.mistvesper.lemma.surface.TurnView

/** A text block of [text]. */
fun textOf(text: String): ContentBlock = ContentBlock.Text(text)

/** A thinking block of [text] between [startedAt] and [finishedAt], in epoch milliseconds. */
fun thinkingOf(text: String, startedAt: Long? = null, finishedAt: Long? = null): ContentBlock =
    ContentBlock.Thinking(
        ThinkingBlock(thinking = text, startedAt = startedAt, finishedAt = finishedAt)
    )

/** A call [id] of tool [name] with [arguments]. */
fun callOf(id: String, name: String = "shell", arguments: String = "{}"): ContentBlock =
    ContentBlock.ToolCall(ToolCallBlock(id = id, name = name, arguments = arguments))

/** A user message [id] under [parentId] asking [text]. */
fun askOf(id: String, parentId: String? = null, text: String = id): Message =
    Message(
        id = id,
        parentId = parentId,
        role = MessageRole.USER,
        blocks = listOf(textOf(text)),
        endpointId = null,
        model = null,
        usage = null,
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
        endpointId = OPENAI_ENDPOINT,
        model = "gpt-4o",
        usage = null,
        status = status,
        createdAt = 0L,
        failure = null,
        toolResult = null,
        label = null,
        contentFiltered = false,
    )

/** The tokens of a reply, with the details its provider reported. */
fun usageOf(
    input: Long,
    output: Long,
    cacheRead: Long? = null,
    cacheWrite: Long? = null,
    reasoning: Long? = null,
): Usage =
    Usage(
        input = input,
        output = output,
        cacheRead = cacheRead,
        cacheWrite = cacheWrite,
        reasoning = reasoning,
    )

/** The turn [key] asking its key, in [state] with [reply] and no steps. */
fun turnViewOf(key: String, state: TurnState, reply: ReplyView? = null): TurnView =
    TurnView(
        key = key,
        questionId = key,
        question = key,
        askedAt = 0L,
        state = state,
        pending = false,
        reply = reply,
        usage = null,
        steps = emptyList(),
        summary = StepSummary(thinking = null, actions = emptyList()),
    )

/** The reply [messageId] saying [text], from the model [model] of the endpoint [endpointId]. */
fun replyViewOf(
    messageId: String,
    text: String = "",
    endpointId: String? = null,
    model: String? = null,
    elapsedMs: Long? = null,
): ReplyView =
    ReplyView(
        messageId = messageId,
        text = text,
        endpointId = endpointId,
        model = model,
        elapsedMs = elapsedMs,
        contentFiltered = false,
    )

/** A finished step doing what [label] says with [argument]. */
fun stepViewOf(label: StepLabel, argument: String = ""): StepView =
    StepView(
        id = "a1:0",
        label = label,
        argument = argument,
        plainArgument = false,
        state = StepState.DONE,
        startedAt = null,
        finishedAt = null,
        via = null,
        isError = false,
        selfHealed = false,
    )
