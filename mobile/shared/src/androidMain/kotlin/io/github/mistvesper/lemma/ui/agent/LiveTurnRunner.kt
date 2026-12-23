package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.ClientFailure
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.BranchTarget
import io.github.mistvesper.lemma.core.Failure
import io.github.mistvesper.lemma.core.InputDelivery
import io.github.mistvesper.lemma.core.ListMessagesReply
import io.github.mistvesper.lemma.core.Message
import io.github.mistvesper.lemma.core.MessageStatus
import io.github.mistvesper.lemma.core.SendInputRequest
import io.github.mistvesper.lemma.core.SessionEvent
import io.github.mistvesper.lemma.core.SessionEventKind
import io.github.mistvesper.lemma.core.TurnOutcome
import io.github.mistvesper.lemma.core.TurnParams
import io.github.mistvesper.lemma.core.WebSearchMode
import io.github.mistvesper.lemma.data.ModelSelection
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
 * [onFinish] hands back the final state once the watch ends, and [onClientFailure] names the
 * message that carries a failure only the client knows. Every callback runs on [scope].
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
    val onFinish: (WatchState) -> Unit,
    val onClientFailure: (String, ClientFailure) -> Unit,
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
                fail(e.failure)
                return false
            }
        val user = pending.user.copy(id = sent.messageId)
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
            is WatchOutcome.Failed -> fail(watched.failure)
        }
    }

    private fun applyBatch(events: List<SessionEvent>) {
        var structural = false
        val next =
            synchronized(lock) {
                for (event in events) {
                    state = applySessionEvent(state, event)
                    val kind = event.kind
                    kind.endedTurn()?.let(::endWith)
                    structural =
                        structural ||
                            (kind !is SessionEventKind.TextDelta &&
                                kind !is SessionEventKind.ThinkingDelta &&
                                kind !is SessionEventKind.ToolCallUpdated)
                }
                state
            }
        commits.trySend(Commit(next, structural))
    }

    private suspend fun restart(): Boolean {
        val loaded = host.api.listMessages(host.sessionId)
        update { WatchState(loaded.messages, loaded.leafIdOrNull, openLive(emptyList())) }
        return loaded.activeMessageId != null
    }

    private fun end(lastOutcome: TurnOutcome?) {
        if (lastOutcome == null) {
            close(TurnState.Done, MessageStatus.DONE, null)
            return
        }
        when (lastOutcome) {
            is TurnOutcome.Error -> close(TurnState.Failed, MessageStatus.ERROR, lastOutcome.v1)
            TurnOutcome.Aborted -> close(TurnState.Aborted, MessageStatus.ABORTED, null)
            TurnOutcome.Done -> close(TurnState.Done, MessageStatus.DONE, null)
        }
    }

    private fun fail(failure: ClientFailure) {
        val answered = failure as? ClientFailure.Answered
        val closed = close(TurnState.Failed, MessageStatus.ERROR, answered?.failure)
        val docked = closed?.leafId
        if (answered == null && docked != null) host.onClientFailure(docked, failure)
    }

    /** Ends the open turn with [status] and, when it failed, [failure]; the state it closed. */
    private fun close(
        turnState: TurnState,
        status: MessageStatus,
        failure: Failure?,
    ): WatchState? {
        val closed =
            synchronized(lock) {
                if (!state.live.turnOpen) return null
                closeTurn(state, status, failure, nowMillis()).also { state = it }
            }
        endWith(turnState)
        commits.trySend(Commit(closed, immediate = true))
        return closed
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
): SendInputRequest =
    SendInputRequest(
        sessionId = sessionId,
        content = content,
        providerId = selection?.providerId.orEmpty(),
        model = selection?.model.orEmpty(),
        delivery = delivery,
        branch =
            when (requestParentId) {
                null -> BranchTarget.ActiveLeaf
                "" -> BranchTarget.Root
                else -> BranchTarget.Message(requestParentId)
            },
        webSearchMode = WebSearchMode.OFF,
        params = TurnParams.ModelDefaults,
    )

/** The active leaf of this snapshot, or null when the session has none. */
internal val ListMessagesReply.leafIdOrNull: String?
    get() = leafId

internal fun nowMillis(): Long = Clock.System.now().toEpochMilliseconds()

private fun SessionEventKind.endedTurn(): TurnState? =
    when (this) {
        SessionEventKind.TurnDone -> TurnState.Done
        SessionEventKind.TurnAborted -> TurnState.Aborted
        is SessionEventKind.TurnError -> TurnState.Failed
        else -> null
    }
