package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.mistvesper.gen.lemma.v1.InputDelivery
import io.github.mistvesper.gen.lemma.v1.InputDisposition
import io.github.mistvesper.gen.lemma.v1.ListMessagesResponse
import io.github.mistvesper.gen.lemma.v1.WatchSessionResponse
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.data.ModelSelection
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.errorText
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.launch

/**
 * The open session [id]: physically splits immutable settled history ([settledEntries]) from the
 * active streaming turn ([liveEntries]) so streaming delta commits never recompose historical
 * turns.
 */
@Suppress("LongParameterList")
internal class OpenSession(
    val id: String,
    private val api: LemmaApi,
    parent: CoroutineScope,
    private val defaultDispatcher: CoroutineDispatcher,
    private val onTurn: (TurnState) -> Unit,
    private val onError: (UiText) -> Unit,
    private val resumeBackoffMillis: Long = DEFAULT_RESUME_BACKOFF_MILLIS,
    private val commitIntervalMillis: Long = STREAM_COMMIT_INTERVAL_MS,
) {
    private val scope = CoroutineScope(parent.coroutineContext + Job(parent.coroutineContext[Job]))
    private var loadJob: Job? = null
    private var watchJob: Job = Job().apply { complete() }
    private var localIds = 0
    private var settledTree by mutableStateOf(emptyList<UiMessage>())
    private var settledLeafId by mutableStateOf<String?>(null)
    private var liveMessages by mutableStateOf(emptyList<UiMessage>())
    private var liveLeafId by mutableStateOf<String?>(null)
    private var rewind by mutableStateOf<Rewind?>(null)

    var executionState by mutableStateOf<TurnExecutionState>(TurnExecutionState.Idle)
        private set

    val settledEntries: List<MessageEntry> by derivedStateOf {
        settledTree.activePath(settledLeafId).filter { it.role != MessageRole.Tool }.toEntries()
    }

    val liveEntries: List<MessageEntry> by derivedStateOf {
        liveMessages.filter { it.role != MessageRole.Tool }.toEntries()
    }

    val entries: List<MessageEntry>
        get() = if (liveEntries.isEmpty()) settledEntries else settledEntries + liveEntries

    val messages: List<UiMessage>
        get() =
            settledTree.activePath(settledLeafId).filter { it.role != MessageRole.Tool } +
                liveMessages.filter { it.role != MessageRole.Tool }

    val rewinding: Boolean
        get() = rewind != null

    val turnRunning: Boolean
        get() = executionState is TurnExecutionState.Running

    fun buildTree(): SessionTree =
        buildSessionTree(settledTree.mergeById(liveMessages), liveLeafId ?: settledLeafId)

    fun load(onLoaded: (List<UiMessage>) -> Unit) {
        loadJob = scope.launch {
            try {
                val loaded = api.listMessages(id)
                showTree(loaded)
                onLoaded(settledTree.activePath(settledLeafId).asReversed())
                if (loaded.hasActiveMessageId()) {
                    followRunningTurn(loaded.activeMessageId)
                }
            } catch (e: ServiceException) {
                onError(errorText(e.failure))
            }
        }
    }

    fun send(text: String, selection: ModelSelection, parentId: String? = null) {
        val requestParentId = parentId ?: rewind?.let { it.parentId.orEmpty() }
        rewind = null
        val pendingLoad = loadJob?.takeIf { it.isActive }
        if (pendingLoad == null) {
            startNewTurn(text, selection, requestParentId)
            return
        }
        scope.launch {
            pendingLoad.join()
            if (turnRunning) enqueueInput(text, selection, InputDelivery.INPUT_DELIVERY_FOLLOW_UP)
            else startNewTurn(text, selection, requestParentId)
        }
    }

    private fun startNewTurn(text: String, selection: ModelSelection, requestParentId: String?) {
        val questionParentId =
            if (requestParentId == null) settledLeafId else requestParentId.ifEmpty { null }
        val question = localUserMessage("local-${localIds++}", text, questionParentId)
        val reply = localReplyMessage("local-${localIds++}", selection, question.id)
        if (requestParentId != null) settledLeafId = questionParentId
        liveMessages = listOf(question, reply)
        liveLeafId = reply.id
        executionState = TurnExecutionState.Running(startedAt = nowMillis())
        val reducer = TurnEventReducer(question.id, reply.id)
        val req =
            buildSendInputRequest(
                id,
                text,
                selection,
                InputDelivery.INPUT_DELIVERY_START,
                requestParentId,
            )
        watchJob = scope.launch {
            sendAndFollow(streamHost(), req, reducer, liveMessages, reply.id)
        }
    }

    fun enqueue(text: String, selection: ModelSelection, delivery: InputDelivery) {
        scope.launch { enqueueInput(text, selection, delivery) }
    }

    fun stop() {
        if (!turnRunning) return
        call { api.abortSession(id) }
    }

    fun switchLeaf(messageId: String) {
        call {
            api.setSessionLeaf(id, messageId)
            settledLeafId = messageId
            rewind = null
        }
    }

    fun rewind(questionId: String, draft: String): String? {
        val question = settledTree.firstOrNull { it.id == questionId } ?: return null
        rewind =
            (rewind ?: Rewind(settledLeafId, question.parentId, draft)).copy(
                parentId = question.parentId
            )
        settledLeafId = question.parentId
        return question.content
    }

    fun cancelRewind(): String? {
        val current = rewind ?: return null
        rewind = null
        settledLeafId = current.backupLeafId
        return current.previousDraft
    }

    fun label(messageId: String, label: String) {
        call {
            val saved = api.setMessageLabel(id, messageId, label)
            val savedLabel = saved.label.ifBlank { null }
            settledTree = settledTree.map {
                if (it.id == messageId) it.copy(label = savedLabel) else it
            }
            liveMessages = liveMessages.map {
                if (it.id == messageId) it.copy(label = savedLabel) else it
            }
        }
    }

    fun close() = scope.cancel()

    private suspend fun enqueueInput(
        text: String,
        selection: ModelSelection,
        delivery: InputDelivery,
    ) {
        val sent =
            try {
                api.sendInput(buildSendInputRequest(id, text, selection, delivery))
            } catch (e: ServiceException) {
                onError(errorText(e.failure))
                return
            }
        if (sent.disposition == InputDisposition.INPUT_DISPOSITION_STARTED) {
            watchJob.join()
            startWatching(sent.messageId, text, selection)
        }
    }

    private fun startWatching(messageId: String, text: String, selection: ModelSelection) {
        val cleaned = settledTree.withoutDescendantsOf(messageId).filterNot { it.id == messageId }
        val parentId = settledLeafId
        settledTree = cleaned
        val reply = localReplyMessage("local-${localIds++}", selection, messageId)
        liveMessages = listOf(localUserMessage(messageId, text, parentId), reply)
        liveLeafId = reply.id
        executionState = TurnExecutionState.Running(startedAt = nowMillis())
        watchJob = scope.launch { follow(TurnEventReducer(null, reply.id), api.watchSession(id)) }
    }

    private fun call(block: suspend () -> Unit) {
        scope.launch {
            try {
                block()
            } catch (e: ServiceException) {
                onError(errorText(e.failure))
            }
        }
    }

    private fun showTree(loaded: ListMessagesResponse) {
        settledTree = loaded.messagesList.map { it.toUiMessage() }.withToolResults()
        settledLeafId = if (loaded.hasLeafId()) loaded.leafId else null
        liveMessages = emptyList()
        liveLeafId = null
    }

    private fun applyRunningSnapshot(activeMessageId: String): RunningTurnSnapshot =
        settledTree.prepareRunningTurn(settledLeafId, activeMessageId, "local-${localIds++}").also {
            settledTree = it.settledTree
            settledLeafId = it.settledLeafId
            liveMessages = it.liveMessages
            liveLeafId = it.replyId
        }

    private fun followRunningTurn(activeMessageId: String) {
        val snap = applyRunningSnapshot(activeMessageId)
        executionState = TurnExecutionState.Running(startedAt = snap.startedAt ?: nowMillis())
        watchJob = scope.launch {
            follow(TurnEventReducer(null, snap.replyId), api.watchSession(id))
        }
    }

    private suspend fun follow(reducer: TurnEventReducer, stream: Flow<WatchSessionResponse>) =
        runTurnStream(streamHost(), reducer, liveMessages, stream)

    private fun streamHost() =
        StreamRunHost(
            api,
            id,
            scope,
            defaultDispatcher,
            resumeBackoffMillis,
            commitIntervalMillis,
            onTurn,
            onReconnecting = { r -> updateRunning { it.copy(reconnecting = r) } },
            onApplySnapshot = ::applyLiveSnapshot,
            onApplyReset = ::applyResetSnapshot,
            onShowSettledTree = ::showTree,
            onFinalizeLive = ::finalizeLive,
            onIdle = { executionState = TurnExecutionState.Idle },
        )

    private fun applyResetSnapshot(
        loaded: ListMessagesResponse
    ): Pair<TurnEventReducer, List<UiMessage>>? {
        showTree(loaded)
        if (!loaded.hasActiveMessageId()) return null
        val snap = applyRunningSnapshot(loaded.activeMessageId)
        return TurnEventReducer(null, snap.replyId) to snap.liveMessages
    }

    private fun applyLiveSnapshot(snapshot: LiveSnapshot) {
        if (snapshot.completedMessages.isNotEmpty()) {
            settledTree = settledTree.mergeById(snapshot.completedMessages).withToolResults()
            settledLeafId = snapshot.completedMessages.last().id
        }
        liveMessages = snapshot.liveMessages
        liveLeafId = snapshot.leafId
        snapshot.queuedCount?.let { count -> updateRunning { it.copy(queuedCount = count) } }
    }

    private fun finalizeLive(finalized: List<UiMessage>, finalLeafId: String) {
        val settled = finalizeLiveMessages(finalized)
        settledTree = settledTree.mergeById(settled).withToolResults()
        settledLeafId = finalLeafId
        liveMessages = emptyList()
        liveLeafId = null
    }

    private fun updateRunning(
        transform: (TurnExecutionState.Running) -> TurnExecutionState.Running
    ) {
        executionState = transform(executionState as TurnExecutionState.Running)
    }

    private data class Rewind(
        val backupLeafId: String?,
        val parentId: String?,
        val previousDraft: String,
    )
}
