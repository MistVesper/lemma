package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.AgentStreamEvent
import io.github.mistvesper.lemma.client.LemmaClient
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.ServiceFailure
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow

private const val MAX_RESUMES = 3
private const val RESUME_BACKOFF_MILLIS = 500L

/** Outcome of watching a session run until its stream drains or exhausts reconnect attempts. */
internal sealed interface WatchOutcome {
    data class Completed(val state: TurnState) : WatchOutcome

    data class Failed(val failure: ServiceFailure) : WatchOutcome
}

/**
 * Collects [initialStream] for [sessionId], reconnecting via [LemmaClient.watchSession] after the
 * last received sequence number up to three times when a [ServiceException] interrupts the stream.
 */
internal suspend fun watchSessionStream(
    client: LemmaClient,
    sessionId: String,
    initialStream: Flow<AgentStreamEvent>,
    onReconnect: (Long?) -> Unit,
    onEvent: (AgentStreamEvent) -> Unit,
): WatchOutcome {
    var events: Flow<AgentStreamEvent>? = initialStream
    var lastSeq = 0L
    var resumes = 0
    var state = TurnState.Done
    while (events != null) {
        events =
            try {
                events.collect { event ->
                    lastSeq = event.seq
                    onReconnect(null)
                    when (event) {
                        is AgentStreamEvent.TurnDone -> state = TurnState.Done
                        is AgentStreamEvent.TurnAborted -> state = TurnState.Aborted
                        is AgentStreamEvent.TurnError -> state = TurnState.Failed
                        else -> Unit
                    }
                    onEvent(event)
                }
                null
            } catch (e: ServiceException) {
                resumes++
                if (resumes > MAX_RESUMES) {
                    return WatchOutcome.Failed(e.failure)
                }
                onReconnect(lastSeq)
                delay(RESUME_BACKOFF_MILLIS * resumes)
                client.watchSession(sessionId, afterSeq = lastSeq)
            }
    }
    return WatchOutcome.Completed(state)
}
