package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.SessionEvent
import io.github.mistvesper.gen.lemma.v1.TurnOutcome
import io.github.mistvesper.gen.lemma.v1.WatchSessionResponse
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.ServiceFailure
import io.github.mistvesper.lemma.client.reconnectDelayMillis
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.transformWhile

internal const val DEFAULT_RESUME_BACKOFF_MILLIS = 500L

/** How watching a session run ended. */
internal sealed interface WatchOutcome {
    /** The run drained; [lastOutcome] is the latest outcome a frame carried. */
    data class Completed(val lastOutcome: TurnOutcome?) : WatchOutcome

    /** The stream failed for [failure], which reconnecting cannot recover from. */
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
 * Consumes batched `WatchSession` frames, tracking `(afterSeq, epoch)` across transport breaks.
 * While the watch is active, a stream that ends without any frame, or that throws a failure
 * [reconnectsAfter], reconnects after a wait that doubles with each consecutive failure and resets
 * once a frame arrives; any other service failure ends the watch. A `reset` frame, or a stream that
 * ended without any frame, reloads the session and watches the run again from its first event while
 * a turn still runs.
 */
internal suspend fun watchSessionStream(
    handlers: WatchHandlers,
    resumeBackoffMillis: Long,
): WatchOutcome = StreamCursor(handlers, resumeBackoffMillis).run()

/**
 * Whether a stream that failed for [failure] recovers by reconnecting; the rest are business
 * failures that end the watch.
 */
internal fun reconnectsAfter(failure: ServiceFailure): Boolean =
    failure == ServiceFailure.Network ||
        failure == ServiceFailure.Timeout ||
        failure == ServiceFailure.Unspecified

/** How one stream attempt ended. */
private enum class Attempt {
    /** The run drained, or no turn runs any more. */
    Drained,

    /** A `reset` frame asked to watch the run again from its first event. */
    Reset,

    /** The stream threw, or ended without any frame. */
    Broken,
}

private class StreamCursor(
    private val handlers: WatchHandlers,
    private val resumeBackoffMillis: Long,
) {
    private var afterSeq = 0L
    private var epoch = 0L
    private var failures = 0
    private var restart = false
    private var reconnecting = false
    private var lastOutcome: TurnOutcome? = null

    suspend fun run(): WatchOutcome {
        while (true) {
            val ended =
                try {
                    attempt()
                } catch (e: ServiceException) {
                    if (reconnectsAfter(e.failure)) {
                        Attempt.Broken
                    } else {
                        setReconnecting(false)
                        return WatchOutcome.Failed(e.failure)
                    }
                }
            when (ended) {
                Attempt.Drained -> {
                    setReconnecting(false)
                    return WatchOutcome.Completed(lastOutcome)
                }
                Attempt.Reset -> Unit
                Attempt.Broken -> {
                    failures++
                    setReconnecting(true)
                    delay(reconnectDelayMillis(resumeBackoffMillis, failures))
                }
            }
        }
    }

    /** Watches one stream and reports how it ended. */
    private suspend fun attempt(): Attempt {
        if (restart && !handlers.onRestart()) return Attempt.Drained
        restart = false
        var sawFrame = false
        handlers
            .open(afterSeq, epoch)
            .transformWhile { frame ->
                emit(frame)
                !frame.reset
            }
            .collect { frame ->
                sawFrame = true
                accept(frame)
            }
        if (sawFrame && !restart) return Attempt.Drained
        val ended = if (restart) Attempt.Reset else Attempt.Broken
        restart = true
        afterSeq = 0L
        epoch = 0L
        return ended
    }

    private fun accept(frame: WatchSessionResponse) {
        failures = 0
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

    private fun setReconnecting(value: Boolean) {
        if (reconnecting == value) return
        reconnecting = value
        handlers.onReconnecting(value)
    }
}
