package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.core.Message
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.MessageStatus
import io.github.mistvesper.lemma.core.SessionEvent
import io.github.mistvesper.lemma.core.SessionEventKind
import io.github.mistvesper.lemma.core.StepStart
import io.github.mistvesper.lemma.core.ToolCallOutput
import io.github.mistvesper.lemma.core.ToolCallStart
import io.github.mistvesper.lemma.core.TurnStart

/**
 * [state] after [event]. Events build partial messages only for what the engine has not settled, so
 * replaying a run over a snapshot that already holds its settled messages leaves them in place.
 */
internal fun applySessionEvent(state: WatchState, event: SessionEvent): WatchState {
    val at = event.occurredAt.takeIf { it > 0L }
    return when (val kind = event.kind) {
        is SessionEventKind.TurnStarted -> startTurn(state, kind.v1, at)
        is SessionEventKind.StepStarted -> startStep(state, kind.v1, at)
        is SessionEventKind.TextDelta ->
            updateStep(state) { it.withBlockDelta(kind.v1, thinking = false, at) }
        is SessionEventKind.ThinkingDelta ->
            updateStep(state) { it.withBlockDelta(kind.v1, thinking = true, at) }
        is SessionEventKind.ToolCallStarted -> startToolCall(state, kind.v1, at)
        is SessionEventKind.ToolCallUpdated -> appendToolOutput(state, kind.v1)
        is SessionEventKind.MessageSettled -> settleMessage(state, kind.v1)
        is SessionEventKind.QueueUpdated -> state.copy(live = state.live.copy(queued = kind.v1))
        SessionEventKind.TurnDone -> closeTurn(state, MessageStatus.DONE, null, at)
        SessionEventKind.TurnAborted -> closeTurn(state, MessageStatus.ABORTED, null, at)
        is SessionEventKind.TurnError -> closeTurn(state, MessageStatus.ERROR, kind.v1, at)
        is SessionEventKind.WebSearchStarted,
        is SessionEventKind.WebSearchFinished -> state
    }
}

private fun startTurn(state: WatchState, turn: TurnStart, at: Long?): WatchState {
    val known =
        state.messages.any { it.id == turn.messageId } ||
            state.live.unsettled.any { it.id == turn.messageId }
    val parentId = turn.parentId?.takeIf { it.isNotEmpty() }
    val unsettled =
        if (known) {
            state.live.unsettled
        } else {
            state.live.unsettled + userMessage(turn.messageId, parentId, turn.content, at)
        }
    return WatchState(
        state.messages,
        turn.messageId,
        state.live.copy(unsettled = unsettled, turnOpen = true),
    )
}

private fun startStep(state: WatchState, step: StepStart, at: Long?): WatchState {
    if (state.messages.any { it.id == step.messageId }) return state.copy(leafId = step.messageId)
    return WatchState(
        state.messages,
        step.messageId,
        state.live.copy(unsettled = state.live.unsettled + assistantStep(step, at)),
    )
}

private inline fun updateStep(state: WatchState, update: (Message) -> Message): WatchState {
    val unsettled = state.live.unsettled
    val index = unsettled.indexOfLast { it.role == MessageRole.ASSISTANT }
    if (index < 0) return state
    val next = unsettled.toMutableList().also { it[index] = update(unsettled[index]) }
    return state.copy(live = state.live.copy(unsettled = next))
}

private fun startToolCall(state: WatchState, call: ToolCallStart, at: Long?): WatchState {
    val settled =
        state.messages.any {
            it.parentIdOrNull == state.leafId && it.isResultOf(call.callId)
        }
    if (settled) return state
    val result = runningToolResult(call, state.leafId, at)
    return WatchState(
        state.messages,
        result.id,
        state.live.copy(unsettled = state.live.unsettled + result),
    )
}

private fun appendToolOutput(state: WatchState, update: ToolCallOutput): WatchState {
    val unsettled = state.live.unsettled
    val index = unsettled.indexOfFirst { it.isResultOf(update.callId) }
    if (index < 0) return state
    val next =
        unsettled.toMutableList().also {
            it[index] = unsettled[index].withToolOutput(update.outputDelta)
        }
    return state.copy(live = state.live.copy(unsettled = next))
}

private fun settleMessage(state: WatchState, message: Message): WatchState {
    val callId = message.toolResult?.toolCallId
    val unsettled =
        state.live.unsettled.filterNot {
            it.id == message.id || (callId != null && it.isResultOf(callId))
        }
    val known = state.messages.any { it.id == message.id }
    return WatchState(
        if (known) state.messages else state.messages + message,
        message.id,
        state.live.copy(unsettled = unsettled),
    )
}

private fun Message.isResultOf(callId: String): Boolean = toolResult?.toolCallId == callId
