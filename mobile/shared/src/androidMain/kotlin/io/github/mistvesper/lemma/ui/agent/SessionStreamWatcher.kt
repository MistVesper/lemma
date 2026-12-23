package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.ClientFailure
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.reconnectDelayMillis
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.SessionEvent
import io.github.mistvesper.lemma.core.SessionFrame
import io.github.mistvesper.lemma.core.TurnOutcome
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.transformWhile

internal const val DEFAULT_RESUME_BACKOFF_MILLIS = 500L

/** How watching a session run ended. */
internal sealed interface WatchOutcome {
    /** The run drained; [lastOutcome] is the latest outcome a frame carried. */
    data class Completed(val lastOutcome: TurnOutcome?) : WatchOutcome

    /** The stream failed for [failure], which reconnecting cannot recover from. */
    data class Failed(val failure: ClientFailure) : WatchOutcome
}

/**
 * What [watchSessionStream] calls: [open] streams the frames after `(afterSeq, epoch)`, and
 * [onRestart] reloads the session and resolves true when a turn still runs.
 */
internal class WatchHandlers(
    val open: (afterSeq: Long, epoch: Long) -> Flow<SessionFrame>,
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
 * Whether a stream that failed for [failure] recovers by reconnecting: a failure the engine never
 * answered, or one a provider or an interrupted reply caused. Every other failure ends the watch.
 */
internal fun reconnectsAfter(failure: ClientFailure): Boolean =
    when (failure) {
        ClientFailure.EngineDisconnected,
        ClientFailure.RequestTimeout -> true
        is ClientFailure.Answered ->
            when (failure.failure.reason) {
                FailureReason.ProviderUnreachable,
                FailureReason.ProviderFailure,
                FailureReason.ProviderTimeout,
                FailureReason.ReplyInterrupted,
                FailureReason.Internal -> true
                else -> false
            }
    }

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

    private fun accept(frame: SessionFrame) {
        failures = 0
        setReconnecting(false)
        if (frame.epoch != 0L) epoch = frame.epoch
        frame.lastOutcome?.let { lastOutcome = it }
        if (frame.reset) {
            restart = true
        } else if (frame.events.isNotEmpty()) {
            afterSeq = frame.events.last().seq
            handlers.onBatch(frame.events)
        }
    }

    private fun setReconnecting(value: Boolean) {
        if (reconnecting == value) return
        reconnecting = value
        handlers.onReconnecting(value)
    }
}
