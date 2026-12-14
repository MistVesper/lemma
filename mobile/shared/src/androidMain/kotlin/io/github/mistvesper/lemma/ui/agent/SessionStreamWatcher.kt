package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.SessionEvent
import io.github.mistvesper.gen.lemma.v1.TurnOutcome
import io.github.mistvesper.gen.lemma.v1.WatchSessionResponse
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.ServiceFailure
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow

private const val MAX_RESUMES = 3
internal const val DEFAULT_RESUME_BACKOFF_MILLIS = 500L

/** Outcome of watching a session run until its stream drains or exhausts reconnect attempts. */
internal sealed interface WatchOutcome {
    data class Completed(val state: TurnState) : WatchOutcome

    data class Failed(val failure: ServiceFailure) : WatchOutcome
}

/**
 * Collects [initialStream] for [sessionId], tracking `(afterSeq, epoch)` across reconnects,
 * reloading snapshots on `reset`, and settling from `lastOutcome` if the stream closes without an
 * explicit terminal event.
 */
@Suppress("LongParameterList", "CyclomaticComplexMethod")
internal suspend fun watchSessionStream(
    api: LemmaApi,
    sessionId: String,
    initialStream: Flow<WatchSessionResponse>,
    resumeBackoffMillis: Long,
    onReconnecting: suspend (Boolean) -> Unit,
    onReset: suspend () -> Unit,
    onBatch: suspend (List<SessionEvent>) -> Unit,
    onTerminalOutcome: suspend (TurnOutcome) -> Unit,
    onEmptyEnd: suspend () -> Unit,
): WatchOutcome {
    var stream: Flow<WatchSessionResponse>? = initialStream
    var afterSeq = 0L
    var epoch = 0L
    var resumes = 0
    var sawFrame = false
    var sawTerminal = false
    var latestOutcome: TurnOutcome? = null
    var state = TurnState.Done

    while (stream != null) {
        stream =
            try {
                stream.collect { frame ->
                    sawFrame = true
                    resumes = 0
                    onReconnecting(false)
                    if (frame.epoch != 0L) epoch = frame.epoch
                    if (frame.hasLastOutcome()) latestOutcome = frame.lastOutcome
                    if (frame.reset) {
                        afterSeq = 0L
                        onReset()
                    }
                    if (frame.eventsList.isNotEmpty()) {
                        val lastSeq = frame.eventsList.last().seq
                        if (lastSeq > afterSeq) afterSeq = lastSeq
                        for (event in frame.eventsList) {
                            val kind: SessionEvent.KindCase = event.kindCase
                            kind.toTerminalTurnState()?.let {
                                sawTerminal = true
                                state = it
                            }
                        }
                        onBatch(frame.eventsList)
                    }
                }
                onReconnecting(false)
                if (!sawTerminal) {
                    val outcome = latestOutcome
                    if (outcome != null) {
                        state = outcome.toTurnState()
                        onTerminalOutcome(outcome)
                    } else if (!sawFrame) {
                        onEmptyEnd()
                    }
                }
                null
            } catch (e: ServiceException) {
                resumes++
                if (resumes > MAX_RESUMES) {
                    onReconnecting(false)
                    return WatchOutcome.Failed(e.failure)
                }
                onReconnecting(true)
                delay(resumeBackoffMillis * resumes)
                api.watchSession(sessionId, afterSeq = afterSeq, epoch = epoch)
            }
    }
    return WatchOutcome.Completed(state)
}

internal fun SessionEvent.KindCase.toTerminalTurnState(): TurnState? =
    when (this) {
        SessionEvent.KindCase.TURN_DONE -> TurnState.Done
        SessionEvent.KindCase.TURN_ABORTED -> TurnState.Aborted
        SessionEvent.KindCase.TURN_ERROR -> TurnState.Failed
        else -> null
    }

internal fun TurnOutcome.toTurnState(): TurnState {
    val kind: TurnOutcome.KindCase = kindCase
    return when (kind) {
        TurnOutcome.KindCase.ABORTED -> TurnState.Aborted
        TurnOutcome.KindCase.ERROR -> TurnState.Failed
        else -> TurnState.Done
    }
}
