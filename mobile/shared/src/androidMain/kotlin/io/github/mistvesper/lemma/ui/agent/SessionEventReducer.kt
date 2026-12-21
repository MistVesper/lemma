package io.github.mistvesper.lemma.ui.agent

import com.google.protobuf.Timestamp
import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.gen.lemma.v1.MessageRole
import io.github.mistvesper.gen.lemma.v1.MessageStatus
import io.github.mistvesper.gen.lemma.v1.SessionEvent
import io.github.mistvesper.gen.lemma.v1.StepStarted
import io.github.mistvesper.gen.lemma.v1.ToolCallStarted
import io.github.mistvesper.gen.lemma.v1.ToolCallUpdated
import io.github.mistvesper.gen.lemma.v1.TurnStarted

/**
 * [state] after [event]. Events build partial messages only for what the engine has not settled, so
 * replaying a run over a snapshot that already holds its settled messages leaves them in place.
 */
internal fun applySessionEvent(state: WatchState, event: SessionEvent): WatchState {
    val at = if (event.hasOccurredAt()) event.occurredAt else null
    val kind: SessionEvent.KindCase = event.kindCase
    return when (kind) {
        SessionEvent.KindCase.TURN_STARTED -> startTurn(state, event.turnStarted, at)
        SessionEvent.KindCase.STEP_STARTED -> startStep(state, event.stepStarted, at)
        SessionEvent.KindCase.BLOCK_DELTA ->
            updateStep(state) { it.withBlockDelta(event.blockDelta, at) }
        SessionEvent.KindCase.TOOL_CALL_STARTED -> startToolCall(state, event.toolCallStarted, at)
        SessionEvent.KindCase.TOOL_CALL_UPDATED -> appendToolOutput(state, event.toolCallUpdated)
        SessionEvent.KindCase.MESSAGE_SETTLED ->
            if (event.messageSettled.hasMessage()) {
                settleMessage(state, event.messageSettled.message)
            } else {
                state
            }
        SessionEvent.KindCase.QUEUE_UPDATED ->
            state.copy(live = state.live.copy(queued = event.queueUpdated.itemsList))
        SessionEvent.KindCase.TURN_DONE ->
            closeTurn(state, MessageStatus.MESSAGE_STATUS_DONE, null, at)
        SessionEvent.KindCase.TURN_ABORTED ->
            closeTurn(state, MessageStatus.MESSAGE_STATUS_ABORTED, null, at)
        SessionEvent.KindCase.TURN_ERROR ->
            closeTurn(state, MessageStatus.MESSAGE_STATUS_ERROR, event.turnError.failure, at)
        SessionEvent.KindCase.WEB_SEARCH_STARTED,
        SessionEvent.KindCase.WEB_SEARCH_FINISHED,
        SessionEvent.KindCase.KIND_NOT_SET -> state
    }
}

private fun startTurn(state: WatchState, turn: TurnStarted, at: Timestamp?): WatchState {
    val known =
        state.messages.any { it.id == turn.messageId } ||
            state.live.unsettled.any { it.id == turn.messageId }
    val parentId = turn.parentId.takeIf { turn.hasParentId() && it.isNotEmpty() }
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

private fun startStep(state: WatchState, step: StepStarted, at: Timestamp?): WatchState {
    if (state.messages.any { it.id == step.messageId }) return state.copy(leafId = step.messageId)
    return WatchState(
        state.messages,
        step.messageId,
        state.live.copy(unsettled = state.live.unsettled + assistantStep(step, at)),
    )
}

private inline fun updateStep(state: WatchState, update: (Message) -> Message): WatchState {
    val unsettled = state.live.unsettled
    val index = unsettled.indexOfLast { it.role == MessageRole.MESSAGE_ROLE_ASSISTANT }
    if (index < 0) return state
    val next = unsettled.toMutableList().also { it[index] = update(unsettled[index]) }
    return state.copy(live = state.live.copy(unsettled = next))
}

private fun startToolCall(state: WatchState, call: ToolCallStarted, at: Timestamp?): WatchState {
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

private fun appendToolOutput(state: WatchState, update: ToolCallUpdated): WatchState {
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
    val callId = message.toolResult.toolCallId.takeIf { message.hasToolResult() }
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

private fun Message.isResultOf(callId: String): Boolean =
    hasToolResult() && toolResult.toolCallId == callId
