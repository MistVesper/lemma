package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.mistvesper.lemma.client.AgentStreamEvent
import io.github.mistvesper.lemma.client.ClientInputDelivery
import io.github.mistvesper.lemma.client.ClientInputDisposition
import io.github.mistvesper.lemma.client.ClientMessage
import io.github.mistvesper.lemma.client.ClientMessageTree
import io.github.mistvesper.lemma.client.LemmaClient
import io.github.mistvesper.lemma.client.MessageStatus
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.activePath
import io.github.mistvesper.lemma.data.ModelSelection
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.errorText
import kotlin.time.Clock
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.launch

/**
 * The open session [id]: its message tree, the path it shows, and its active run, executed in a
 * child of [parent] until [close]. Loading fetches the message tree, shows its active path, and
 * watches any running session run, whose streamed messages join the tree until the stored tree
 * replaces them once the session drains back to idle. A broken watch stream reconnects from its
 * last sequence number up to three times and otherwise fails its reply. [onTurn] receives
 * [TurnState.Running] when a run is watched and its end state unless [close] stopped it first.
 * Failures outside a turn go to [onError].
 */
internal class OpenSession(
    val id: String,
    private val client: LemmaClient,
    parent: CoroutineScope,
    private val onTurn: (TurnState) -> Unit,
    private val onError: (UiText) -> Unit,
) {
    private val scope = CoroutineScope(parent.coroutineContext + Job(parent.coroutineContext[Job]))
    private var loadJob: Job? = null
    private var watchJob: Job = Job().apply { complete() }
    private var localIds = 0
    private var tree by mutableStateOf(emptyList<UiMessage>())
    private var leafId by mutableStateOf<String?>(null)
    private var rewind by mutableStateOf<Rewind?>(null)

    /** The shown path without the tool messages the view hides, oldest first. */
    val messages by derivedStateOf {
        tree.activePath(leafId).filter { it.role != MessageRole.Tool }
    }

    /** The rows of the whole message tree, the shown path first. */
    val sessionTree by derivedStateOf { buildSessionTree(tree, leafId) }

    /** Whether the shown path ends before a question that the next turn asks again. */
    val rewinding: Boolean
        get() = rewind != null

    /** When the running turn started, in epoch milliseconds; null while no turn runs. */
    var turnStartedAt by mutableStateOf<Long?>(null)
        private set

    val turnRunning: Boolean
        get() = turnStartedAt != null

    /** The sequence number the watch stream reconnects after; null while the stream flows. */
    var reconnectOffset by mutableStateOf<Long?>(null)
        private set

    /** Number of pending steer and follow-up inputs queued on the active run. */
    var queuedCount by mutableIntStateOf(0)
        private set

    /** Loads the message tree; [onLoaded] receives the active path, newest first. */
    fun load(onLoaded: (List<ClientMessage>) -> Unit) {
        loadJob = scope.launch {
            try {
                val loaded = client.listMessages(id)
                showTree(loaded)
                onLoaded(activePath(loaded).asReversed())
                val activeId = loaded.activeMessageId
                if (!turnRunning && activeId != null) followRunningTurn(activeId)
            } catch (e: ServiceException) {
                onError(errorText(e.failure))
            }
        }
    }

    /**
     * Sends [text] as a new turn on an idle session with [selection] once the messages have loaded,
     * ending any rewind. [parentId] branches under that message, starts a new root branch when
     * empty, or continues from the shown path when null.
     */
    fun send(text: String, selection: ModelSelection, parentId: String? = null) {
        val requestParentId = parentId ?: rewind?.let { it.parentId.orEmpty() }
        rewind = null
        turnStartedAt = now()
        watchJob = scope.launch {
            loadJob?.join()
            val (providerId, model) = selection
            val questionParentId =
                if (requestParentId == null) leafId else requestParentId.ifEmpty { null }
            val question = localUser("local-${localIds++}", text, questionParentId)
            val reply = localReply(selection, question.id)
            tree = tree + question + reply
            leafId = reply.id
            val reducer = TurnEventReducer(question.id, reply.id)
            val stream =
                try {
                    val delivery = ClientInputDelivery.Start
                    client.sendInput(id, text, providerId, model, delivery, requestParentId)
                    client.watchSession(id)
                } catch (e: ServiceException) {
                    onTurn(TurnState.Running)
                    tree = reducer.fail(tree, errorText(e.failure))
                    turnStartedAt = null
                    onTurn(TurnState.Failed)
                    return@launch
                }
            follow(reducer, stream)
        }
    }

    /**
     * Submits [text] with [selection] and [delivery] (`Steer` or `FollowUp`) while a turn runs;
     * opens a new watch stream when the session had just drained back to idle.
     */
    fun enqueue(text: String, selection: ModelSelection, delivery: ClientInputDelivery) {
        scope.launch {
            val (providerId, model) = selection
            val sent =
                try {
                    client.sendInput(id, text, providerId, model, delivery)
                } catch (e: ServiceException) {
                    onError(errorText(e.failure))
                    return@launch
                }
            if (sent.disposition == ClientInputDisposition.Started) {
                watchJob.join()
                startWatching(sent.messageId, text, selection)
            }
        }
    }

    fun stop() {
        if (!turnRunning) return
        call { client.abortSession(id) }
    }

    /** Shows the path ending at [messageId] once the service has moved its leaf there. */
    fun switchLeaf(messageId: String) {
        call {
            client.setSessionLeaf(id, messageId)
            leafId = messageId
            rewind = null
        }
    }

    /**
     * Shows the path up to the parent of the question [questionId] and returns the question's text,
     * null for an unknown message. [draft] is the composer text that [cancelRewind] restores; a
     * rewind during a rewind keeps the first one's path and draft.
     */
    fun rewind(questionId: String, draft: String): String? {
        val question = tree.firstOrNull { it.id == questionId } ?: return null
        rewind =
            (rewind ?: Rewind(leafId, question.parentId, draft)).copy(parentId = question.parentId)
        leafId = question.parentId
        return question.content
    }

    /** Ends the rewind, shows the path it left, and returns its draft; null without a rewind. */
    fun cancelRewind(): String? {
        val current = rewind ?: return null
        rewind = null
        leafId = current.backupLeafId
        return current.previousDraft
    }

    /** Stores [label] as the bookmark on [messageId]; null clears it. */
    fun label(messageId: String, label: String?) {
        call {
            val saved = client.setMessageLabel(id, messageId, label)
            tree = tree.map { if (it.id == messageId) it.copy(label = saved.label) else it }
        }
    }

    /** Stops loading and watching; a running turn continues on the service. */
    fun close() = scope.cancel()

    private fun startWatching(messageId: String, text: String, selection: ModelSelection) {
        val question = localUser(messageId, text, leafId)
        val reply = localReply(selection, messageId)
        tree = tree + question + reply
        leafId = reply.id
        turnStartedAt = now()
        watchJob = scope.launch {
            follow(TurnEventReducer(null, reply.id), client.watchSession(id))
        }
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

    private fun showTree(loaded: ClientMessageTree) {
        tree = loaded.messages.map { it.toUiMessage() }.withToolResults()
        leafId = loaded.leafId
    }

    private fun followRunningTurn(activeMessageId: String) {
        val snapshot = tree.prepareRunningTurn(leafId, activeMessageId, "local-${localIds++}")
        tree = snapshot.tree
        leafId = snapshot.leafId
        turnStartedAt = snapshot.startedAt ?: now()
        watchJob = scope.launch {
            follow(TurnEventReducer(null, snapshot.replyId), client.watchSession(id))
        }
    }

    private suspend fun follow(reducer: TurnEventReducer, stream: Flow<AgentStreamEvent>) {
        onTurn(TurnState.Running)
        try {
            val outcome =
                watchSessionStream(
                    client = client,
                    sessionId = id,
                    initialStream = stream,
                    onReconnect = { reconnectOffset = it },
                    onEvent = { event ->
                        if (event is AgentStreamEvent.QueueUpdated) {
                            queuedCount = event.items.size
                        }
                        tree = reducer.apply(tree, event)
                        leafId = reducer.replyId
                    },
                )
            when (outcome) {
                is WatchOutcome.Completed -> {
                    onTurn(outcome.state)
                    reloadTree()
                }
                is WatchOutcome.Failed -> {
                    tree = reducer.fail(tree, errorText(outcome.failure))
                    onTurn(TurnState.Failed)
                }
            }
        } finally {
            turnStartedAt = null
            reconnectOffset = null
            queuedCount = 0
        }
    }

    private suspend fun reloadTree() =
        try {
            showTree(client.listMessages(id))
        } catch (e: ServiceException) {
            onError(errorText(e.failure))
        }

    private fun localUser(id: String, text: String, parentId: String?) =
        UiMessage(id, MessageRole.User, listOf(UiBlock.Text(text)), parentId = parentId)

    private fun localReply(selection: ModelSelection, parentId: String) =
        UiMessage(
            id = "local-${localIds++}",
            role = MessageRole.Assistant,
            status = MessageStatus.Streaming,
            providerId = selection.providerId,
            model = selection.model,
            parentId = parentId,
        )

    private data class Rewind(
        val backupLeafId: String?,
        val parentId: String?,
        val previousDraft: String,
    )
}

private fun now() = Clock.System.now().toEpochMilliseconds()
