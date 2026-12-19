package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.InputDelivery
import io.github.mistvesper.gen.lemma.v1.ListMessagesResponse
import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.gen.lemma.v1.MessageStatus
import io.github.mistvesper.gen.lemma.v1.SendInputRequest
import io.github.mistvesper.gen.lemma.v1.SessionEvent
import io.github.mistvesper.gen.lemma.v1.TurnOutcome
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.sendInputRequest
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.epochTimestamp
import io.github.mistvesper.lemma.data.ModelSelection
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.failureNotice
import kotlin.time.Clock
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

internal const val STREAM_COMMIT_INTERVAL_MS = 16L

/**
 * What a [LiveTurnRunner] reads and calls; [onCommit] writes a run's state to the open session,
 * [onFailed] reports the local failure that ended the reply at a message, and [onFinish] hands back
 * the final state once the watch ends. Every callback runs on [scope].
 */
internal data class LiveTurnHost(
    val api: LemmaApi,
    val sessionId: String,
    val scope: CoroutineScope,
    val defaultDispatcher: CoroutineDispatcher,
    val resumeBackoffMillis: Long,
    val commitIntervalMillis: Long,
    val onTurn: (TurnState) -> Unit,
    val onCommit: (WatchState) -> Unit,
    val onFailed: (messageId: String, notice: FailureNotice) -> Unit,
    val onFinish: (WatchState) -> Unit,
)

/** The optimistic [user] message of [request], which starts a run once the engine accepts it. */
internal class PendingSend(val user: Message, val request: SendInputRequest)

/**
 * One watched run of a session from [initial]. Frames reduce off the main thread; events with
 * structure commit at once, while text, thinking, and tool output deltas commit at most once per
 * [LiveTurnHost.commitIntervalMillis].
 */
internal class LiveTurnRunner(private val host: LiveTurnHost, initial: WatchState) {
    private val lock = Any()
    private var state = initial
    private var outcome = TurnState.Done
    private var ended = false
    private val commits = Channel<Commit>(Channel.CONFLATED)

    /** Sends [pending] when set, then watches the run until it drains or the stream fails. */
    suspend fun run(pending: PendingSend?) {
        host.onTurn(TurnState.Running)
        val emitter = host.scope.launch { emitCommits() }
        try {
            if (pending == null || send(pending)) watch()
            commits.close()
            emitter.join()
        } catch (e: CancellationException) {
            if (ended) host.onTurn(outcome)
            throw e
        } finally {
            commits.close()
            emitter.cancel()
            host.onFinish(current())
        }
        host.onTurn(outcome)
    }

    /** Applies [transform] to the run's state, such as a label saved while the run goes on. */
    fun update(transform: (WatchState) -> WatchState) {
        val next = synchronized(lock) { transform(state).also { state = it } }
        commits.trySend(Commit(next, immediate = true))
    }

    private fun current(): WatchState = synchronized(lock) { state }

    private suspend fun emitCommits() {
        for (commit in commits) {
            host.onCommit(commit.state)
            if (!commit.immediate) delay(host.commitIntervalMillis)
        }
    }

    private suspend fun send(pending: PendingSend): Boolean {
        val sent =
            try {
                host.api.sendInput(pending.request)
            } catch (e: ServiceException) {
                fail(failureNotice(e.failure))
                return false
            }
        val user = pending.user.copy { id = sent.messageId }
        update { WatchState(it.messages, user.id, openLive(listOf(user))) }
        return true
    }

    private suspend fun watch() {
        val handlers =
            WatchHandlers(
                open = { afterSeq, epoch ->
                    host.api.watchSession(host.sessionId, afterSeq = afterSeq, epoch = epoch)
                },
                onReconnecting = { reconnecting ->
                    update { it.copy(live = it.live.copy(reconnecting = reconnecting)) }
                },
                onBatch = ::applyBatch,
                onRestart = ::restart,
            )
        val watched =
            withContext(host.defaultDispatcher) {
                watchSessionStream(handlers, host.resumeBackoffMillis)
            }
        when (watched) {
            is WatchOutcome.Completed -> end(watched.lastOutcome)
            is WatchOutcome.Failed -> fail(failureNotice(watched.failure))
        }
    }

    private fun applyBatch(events: List<SessionEvent>) {
        var structural = false
        val next =
            synchronized(lock) {
                for (event in events) {
                    state = applySessionEvent(state, event)
                    val kind: SessionEvent.KindCase = event.kindCase
                    kind.endedTurn()?.let(::endWith)
                    structural =
                        structural ||
                            (kind != SessionEvent.KindCase.BLOCK_DELTA &&
                                kind != SessionEvent.KindCase.TOOL_CALL_UPDATED)
                }
                state
            }
        commits.trySend(Commit(next, structural))
    }

    private suspend fun restart(): Boolean {
        val loaded = host.api.listMessages(host.sessionId)
        update { WatchState(loaded.messagesList, loaded.leafIdOrNull, openLive(emptyList())) }
        return loaded.hasActiveMessageId()
    }

    private fun end(lastOutcome: TurnOutcome?) {
        if (lastOutcome == null) {
            close(TurnState.Done, MessageStatus.MESSAGE_STATUS_DONE, "")
            return
        }
        val kind: TurnOutcome.KindCase = lastOutcome.kindCase
        when (kind) {
            TurnOutcome.KindCase.ERROR ->
                close(
                    TurnState.Failed,
                    MessageStatus.MESSAGE_STATUS_ERROR,
                    lastOutcome.error.message,
                )
            TurnOutcome.KindCase.ABORTED ->
                close(TurnState.Aborted, MessageStatus.MESSAGE_STATUS_ABORTED, "")
            TurnOutcome.KindCase.DONE,
            TurnOutcome.KindCase.KIND_NOT_SET ->
                close(TurnState.Done, MessageStatus.MESSAGE_STATUS_DONE, "")
        }
    }

    private fun fail(notice: FailureNotice) {
        close(TurnState.Failed, MessageStatus.MESSAGE_STATUS_ERROR, "")?.let {
            host.onFailed(it, notice)
        }
    }

    /** Ends the open turn with [status]; the leaf it ends at, or null when no turn is open. */
    private fun close(turnState: TurnState, status: MessageStatus, error: String): String? {
        val closed =
            synchronized(lock) {
                if (!state.live.turnOpen) return null
                closeTurn(state, status, error, epochTimestamp(nowMillis())).also { state = it }
            }
        endWith(turnState)
        commits.trySend(Commit(closed, immediate = true))
        return closed.leafId
    }

    private fun endWith(turnState: TurnState) {
        outcome = turnState
        ended = true
    }

    private class Commit(val state: WatchState, val immediate: Boolean)
}

/** The `SendInput` request that sends [content] to [sessionId] with [delivery]. */
internal fun buildSendInputRequest(
    sessionId: String,
    content: String,
    selection: ModelSelection?,
    delivery: InputDelivery,
    requestParentId: String?,
): SendInputRequest = sendInputRequest {
    this.sessionId = sessionId
    this.content = content
    selection?.let {
        providerId = it.providerId
        model = it.model
    }
    this.delivery = delivery
    if (requestParentId != null) {
        if (requestParentId.isEmpty()) fromRoot = true else parentMessageId = requestParentId
    }
}

/** The active leaf of this snapshot, or null when the session has none. */
internal val ListMessagesResponse.leafIdOrNull: String?
    get() = if (hasLeafId()) leafId else null

internal fun nowMillis(): Long = Clock.System.now().toEpochMilliseconds()

private fun SessionEvent.KindCase.endedTurn(): TurnState? =
    when (this) {
        SessionEvent.KindCase.TURN_DONE -> TurnState.Done
        SessionEvent.KindCase.TURN_ABORTED -> TurnState.Aborted
        SessionEvent.KindCase.TURN_ERROR -> TurnState.Failed
        else -> null
    }
