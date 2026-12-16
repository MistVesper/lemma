package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.SessionEvent
import io.github.mistvesper.gen.lemma.v1.TurnOutcome
import io.github.mistvesper.gen.lemma.v1.WatchSessionResponse
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.ServiceFailure
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.transformWhile

private const val MAX_RESUMES = 3
internal const val DEFAULT_RESUME_BACKOFF_MILLIS = 500L

/** How watching a session run ended. */
internal sealed interface WatchOutcome {
    /** The run drained; [lastOutcome] is the latest outcome a frame carried. */
    data class Completed(val lastOutcome: TurnOutcome?) : WatchOutcome

    /** The stream kept breaking, the last time for [failure]. */
    data class Failed(val failure: ServiceFailure) : WatchOutcome
}

/**
 * What [watchSessionStream] calls: [open] streams the frames after `(afterSeq, epoch)`, and
 * [onRestart] reloads the session and resolves true when a turn still runs.
 */
internal class WatchHandlers(
    val open: (afterSeq: Long, epoch: Long) -> Flow<WatchSessionResponse>,
    val onReconnecting: (Boolean) -> Unit,
    val onBatch: (List<SessionEvent>) -> Unit,
    val onRestart: suspend () -> Boolean,
)

/**
 * Consumes batched `WatchSession` frames, tracking `(afterSeq, epoch)` across transport breaks with
 * up to three resumes, each waiting [resumeBackoffMillis] times its attempt number. A `reset`
 * frame, or a stream that ends without any frame, reloads the session and watches the run again
 * from its first event while a turn still runs.
 */
internal suspend fun watchSessionStream(
    handlers: WatchHandlers,
    resumeBackoffMillis: Long,
): WatchOutcome = StreamCursor(handlers, resumeBackoffMillis).run()

private class StreamCursor(
    private val handlers: WatchHandlers,
    private val resumeBackoffMillis: Long,
) {
    private var afterSeq = 0L
    private var epoch = 0L
    private var resumes = 0
    private var sawFrame = false
    private var restart = false
    private var reconnecting = false
    private var lastOutcome: TurnOutcome? = null

    suspend fun run(): WatchOutcome {
        var outcome: WatchOutcome? = null
        while (outcome == null) {
            outcome =
                try {
                    attempt()
                } catch (e: ServiceException) {
                    retry(e.failure)
                }
        }
        return outcome
    }

    /** Watches one stream; the outcome once the watch ends, or null to watch again. */
    private suspend fun attempt(): WatchOutcome? {
        if (restart && !handlers.onRestart()) return WatchOutcome.Completed(lastOutcome)
        restart = false
        handlers
            .open(afterSeq, epoch)
            .transformWhile { frame ->
                emit(frame)
                !frame.reset
            }
            .collect { accept(it) }
        setReconnecting(false)
        if (!restart && sawFrame) return WatchOutcome.Completed(lastOutcome)
        restart = true
        afterSeq = 0L
        epoch = 0L
        return null
    }

    private fun accept(frame: WatchSessionResponse) {
        sawFrame = true
        resumes = 0
        setReconnecting(false)
        if (frame.epoch != 0L) epoch = frame.epoch
        if (frame.hasLastOutcome()) lastOutcome = frame.lastOutcome
        if (frame.reset) {
            restart = true
        } else if (frame.eventsCount > 0) {
            afterSeq = frame.eventsList.last().seq
            handlers.onBatch(frame.eventsList)
        }
    }

    private suspend fun retry(failure: ServiceFailure): WatchOutcome? {
        resumes++
        if (resumes > MAX_RESUMES) {
            setReconnecting(false)
            return WatchOutcome.Failed(failure)
        }
        setReconnecting(true)
        delay(resumeBackoffMillis * resumes)
        return null
    }

    private fun setReconnecting(value: Boolean) {
        if (reconnecting == value) return
        reconnecting = value
        handlers.onReconnecting(value)
    }
}
