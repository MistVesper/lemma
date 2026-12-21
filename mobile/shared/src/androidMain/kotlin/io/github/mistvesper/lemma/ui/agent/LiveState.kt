package io.github.mistvesper.lemma.ui.agent

import com.google.protobuf.Timestamp
import io.github.mistvesper.gen.lemma.v1.Failure
import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.gen.lemma.v1.MessageRole
import io.github.mistvesper.gen.lemma.v1.MessageStatus
import io.github.mistvesper.gen.lemma.v1.QueuedInput

/**
 * What the client tracks while it watches a session run: the optimistic user message, the streaming
 * step, or running tool results it has not seen settle ([unsettled]), the [queued] inputs, and
 * whether the current turn is still open, before its `TurnDone`, `TurnAborted`, or `TurnError`.
 */
internal data class LiveState(
    val unsettled: List<Message>,
    val queued: List<QueuedInput>,
    val reconnecting: Boolean,
    val turnOpen: Boolean,
)

/**
 * The settled [messages], the active leaf, and the [live] run that a session watch updates;
 * [messages] never holds an ID of [LiveState.unsettled].
 */
internal data class WatchState(
    val messages: List<Message>,
    val leafId: String?,
    val live: LiveState,
)

/** The live state of a run whose turn is open with [unsettled] messages. */
internal fun openLive(unsettled: List<Message>): LiveState =
    LiveState(unsettled, queued = emptyList(), reconnecting = false, turnOpen = true)

/**
 * Ends the open turn of [state] with [status]: `DONE`, `ABORTED`, or `ERROR` with its [failure].
 * Its partial messages settle locally; an aborted or failed turn marks its leaf assistant step, or
 * adds an outcome message after a leaf user message or tool result. Messages the outcome leaves
 * unchanged keep their identity.
 */
internal fun closeTurn(
    state: WatchState,
    status: MessageStatus,
    failure: Failure?,
    at: Timestamp?,
): WatchState {
    if (!state.live.turnOpen) return state
    val unsettled = state.live.unsettled
    val messages =
        if (unsettled.isEmpty()) {
            state.messages
        } else {
            state.messages +
                unsettled.map { message ->
                    val settled =
                        if (message.role == MessageRole.MESSAGE_ROLE_USER) {
                            MessageStatus.MESSAGE_STATUS_DONE
                        } else {
                            status
                        }
                    message.withStatus(settled, null, at)
                }
        }
    val live = state.live.copy(unsettled = emptyList(), turnOpen = false)
    val leafIndex = messages.indexOfLast { it.id == state.leafId }
    val leaf = messages.getOrNull(leafIndex)
    return when {
        status == MessageStatus.MESSAGE_STATUS_DONE || leaf == null ->
            WatchState(messages, state.leafId, live)
        leaf.role == MessageRole.MESSAGE_ROLE_ASSISTANT -> {
            val marked = leaf.withStatus(status, failure, at)
            val next =
                if (marked === leaf) messages
                else messages.toMutableList().also { it[leafIndex] = marked }
            WatchState(next, state.leafId, live)
        }
        else -> {
            val closing = outcomeMessage(leaf.id, status, failure, at)
            WatchState(messages + closing, closing.id, live)
        }
    }
}
