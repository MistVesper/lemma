package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.InputDelivery
import io.github.mistvesper.gen.lemma.v1.ListMessagesResponse
import io.github.mistvesper.gen.lemma.v1.SendInputRequest
import io.github.mistvesper.gen.lemma.v1.SessionEvent
import io.github.mistvesper.gen.lemma.v1.TurnOutcome
import io.github.mistvesper.gen.lemma.v1.WatchSessionResponse
import io.github.mistvesper.gen.lemma.v1.sendInputRequest
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.data.ModelSelection
import io.github.mistvesper.lemma.i18n.errorText
import kotlin.time.Clock
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

internal const val STREAM_COMMIT_INTERVAL_MS = 16L

/** Explicit execution state of an [OpenSession]'s active turn. */
internal sealed interface TurnExecutionState {
    data object Idle : TurnExecutionState

    data class Running(
        val startedAt: Long,
        val reconnecting: Boolean = false,
        val queuedCount: Int = 0,
    ) : TurnExecutionState
}

/** One immutable snapshot produced off the main thread for Compose UI commit. */
internal data class LiveSnapshot(
    val completedMessages: List<UiMessage>,
    val liveMessages: List<UiMessage>,
    val leafId: String?,
    val queuedCount: Int?,
    val immediate: Boolean,
)

/** Callbacks bridging background stream reduction onto main-thread [OpenSession] state. */
internal data class StreamRunHost(
    val api: LemmaApi,
    val sessionId: String,
    val scope: CoroutineScope,
    val defaultDispatcher: CoroutineDispatcher,
    val resumeBackoffMillis: Long,
    val commitIntervalMillis: Long,
    val onTurn: (TurnState) -> Unit,
    val onReconnecting: (Boolean) -> Unit,
    val onApplySnapshot: (LiveSnapshot) -> Unit,
    val onApplyReset: (ListMessagesResponse) -> Pair<TurnEventReducer, List<UiMessage>>?,
    val onShowSettledTree: (ListMessagesResponse) -> Unit,
    val onFinalizeLive: (List<UiMessage>, String) -> Unit,
    val onIdle: () -> Unit,
)

/**
 * Collects [initialStream] on [StreamRunHost.defaultDispatcher], coalescing delta snapshots via
 * `Channel.CONFLATED` on a 16 ms commit window while flushing structural and terminal events
 * immediately.
 */
internal suspend fun runTurnStream(
    host: StreamRunHost,
    initialReducer: TurnEventReducer,
    initialLive: List<UiMessage>,
    initialStream: Flow<WatchSessionResponse>,
) {
    LiveStreamSession(host, initialReducer, initialLive).run(initialStream)
}

private class LiveStreamSession(
    private val host: StreamRunHost,
    private var reducer: TurnEventReducer,
    private var workingLive: List<UiMessage>,
) {
    private var promotedCompleted = emptyList<UiMessage>()
    private var latestQueuedCount: Int? = null
    private var appliedCompleted = emptyList<UiMessage>()
    private var snapshotSettled = false
    private var terminalTurnState: TurnState? = null
    private val snapshots = Channel<LiveSnapshot>(Channel.CONFLATED)

    suspend fun run(initialStream: Flow<WatchSessionResponse>) {
        host.onTurn(TurnState.Running)
        val emitter = launchEmitter()
        try {
            val outcome = collectStream(initialStream)
            snapshots.close()
            emitter.join()
            finish(outcome)
        } catch (e: CancellationException) {
            terminalTurnState?.let(host.onTurn)
            throw e
        } finally {
            snapshots.close()
            emitter.cancel()
            host.onIdle()
        }
    }

    private fun launchEmitter() =
        host.scope.launch {
            for (snapshot in snapshots) {
                val newlyCompleted =
                    if (snapshot.completedMessages !== appliedCompleted) {
                        appliedCompleted = snapshot.completedMessages
                        snapshot.completedMessages
                    } else {
                        emptyList()
                    }
                host.onApplySnapshot(snapshot.copy(completedMessages = newlyCompleted))
                if (!snapshot.immediate) delay(host.commitIntervalMillis)
            }
        }

    private suspend fun collectStream(initialStream: Flow<WatchSessionResponse>): WatchOutcome =
        withContext(host.defaultDispatcher) {
            watchSessionStream(
                api = host.api,
                sessionId = host.sessionId,
                initialStream = initialStream,
                resumeBackoffMillis = host.resumeBackoffMillis,
                onReconnecting = { reconnecting ->
                    withContext(host.scope.coroutineContext) { host.onReconnecting(reconnecting) }
                },
                onReset = ::handleReset,
                onBatch = ::handleBatch,
                onTerminalOutcome = ::handleTerminalOutcome,
                onEmptyEnd = ::handleEmptyEnd,
            )
        }

    private suspend fun handleReset() {
        val loaded = host.api.listMessages(host.sessionId)
        withContext(host.scope.coroutineContext) {
            promotedCompleted = emptyList()
            latestQueuedCount = null
            appliedCompleted = emptyList()
            val next = host.onApplyReset(loaded)
            if (next == null) {
                snapshotSettled = true
            } else {
                reducer = next.first
                workingLive = next.second
            }
        }
    }

    private fun handleBatch(events: List<SessionEvent>) {
        if (snapshotSettled) return
        for (event in events) {
            val kind: SessionEvent.KindCase = event.kindCase
            kind.toTerminalTurnState()?.let { terminalTurnState = it }
        }
        val reduced = reducer.applyBatch(workingLive, events)
        workingLive = reduced.liveMessages
        if (reduced.completedMessages.isNotEmpty()) {
            promotedCompleted = promotedCompleted.mergeById(reduced.completedMessages)
        }
        if (reduced.queuedCount != null) latestQueuedCount = reduced.queuedCount
        emitSnapshot(immediate = reduced.structural)
    }

    private fun handleTerminalOutcome(terminal: TurnOutcome) {
        if (snapshotSettled) return
        terminalTurnState = terminal.toTurnState()
        workingLive = reducer.applyOutcome(workingLive, terminal)
        emitSnapshot(immediate = true)
    }

    private suspend fun handleEmptyEnd() {
        val loaded =
            try {
                host.api.listMessages(host.sessionId)
            } catch (_: ServiceException) {
                return
            }
        withContext(host.scope.coroutineContext) {
            host.onShowSettledTree(loaded)
            snapshotSettled = true
        }
    }

    private fun emitSnapshot(immediate: Boolean) {
        snapshots.trySend(
            LiveSnapshot(
                completedMessages = promotedCompleted,
                liveMessages = workingLive,
                leafId = reducer.replyId,
                queuedCount = latestQueuedCount,
                immediate = immediate,
            )
        )
    }

    private fun finish(outcome: WatchOutcome) {
        when (outcome) {
            is WatchOutcome.Completed -> {
                if (!snapshotSettled) host.onFinalizeLive(workingLive, reducer.replyId)
                host.onTurn(outcome.state)
            }
            is WatchOutcome.Failed -> {
                host.onFinalizeLive(
                    reducer.fail(workingLive, errorText(outcome.failure)),
                    reducer.replyId,
                )
                host.onTurn(TurnState.Failed)
            }
        }
    }
}

/** Sends [request] and streams its session events, failing [replyId] if starting fails. */
internal suspend fun sendAndFollow(
    host: StreamRunHost,
    request: SendInputRequest,
    reducer: TurnEventReducer,
    initialLive: List<UiMessage>,
    replyId: String,
) {
    val stream =
        try {
            host.api.sendInput(request)
            host.api.watchSession(host.sessionId)
        } catch (e: ServiceException) {
            host.onTurn(TurnState.Running)
            host.onFinalizeLive(reducer.fail(initialLive, errorText(e.failure)), replyId)
            host.onIdle()
            host.onTurn(TurnState.Failed)
            return
        }
    runTurnStream(host, reducer, initialLive, stream)
}

internal fun buildSendInputRequest(
    sessionId: String,
    content: String,
    selection: ModelSelection,
    delivery: InputDelivery,
    requestParentId: String? = null,
): SendInputRequest = sendInputRequest {
    this.sessionId = sessionId
    this.content = content
    providerId = selection.providerId
    model = selection.model
    this.delivery = delivery
    if (requestParentId != null) {
        if (requestParentId.isEmpty()) fromRoot = true else parentMessageId = requestParentId
    }
}

internal fun finalizeLiveMessages(finalized: List<UiMessage>): List<UiMessage> =
    finalized
        .map { msg ->
            if (msg.status == UiMessageStatus.Streaming) msg.copy(status = UiMessageStatus.Done)
            else msg
        }
        .withToolResults()

internal fun localUserMessage(id: String, text: String, parentId: String?) =
    UiMessage(id, MessageRole.User, listOf(UiBlock.Text(text)), parentId = parentId)

internal fun localReplyMessage(id: String, selection: ModelSelection, parentId: String) =
    UiMessage(
        id = id,
        role = MessageRole.Assistant,
        status = UiMessageStatus.Streaming,
        providerId = selection.providerId,
        model = selection.model,
        parentId = parentId,
    )

internal fun nowMillis(): Long = Clock.System.now().toEpochMilliseconds()
