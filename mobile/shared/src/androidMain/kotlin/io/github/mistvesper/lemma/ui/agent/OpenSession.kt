package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.mistvesper.lemma.client.ClientFailure
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.InputDelivery
import io.github.mistvesper.lemma.core.InputDisposition
import io.github.mistvesper.lemma.core.Message
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.data.ModelSelection
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.failureNotice
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/**
 * The open session [id]: its settled messages, the active leaf, and the [live] run it watches. The
 * [conversation] along the active path keeps the entries of closed turns while a run streams, so
 * streamed frames recompose only the running turn.
 */
@Suppress("LongParameterList")
internal class OpenSession(
    val id: String,
    private val api: LemmaApi,
    parent: CoroutineScope,
    private val defaultDispatcher: CoroutineDispatcher,
    private val onTurn: (TurnState) -> Unit,
    private val onError: (FailureNotice) -> Unit,
    private val resumeBackoffMillis: Long,
    private val commitIntervalMillis: Long,
) {
    private val scope = CoroutineScope(parent.coroutineContext + Job(parent.coroutineContext[Job]))
    private val builder = ConversationBuilder()
    private var loadJob: Job? = null
    private var watchJob: Job = Job().apply { complete() }
    private var runner: LiveTurnRunner? = null
    private var localIds = 0

    /** The failure only the client knows for each message a failed turn docked it on. */
    private val clientFailures = mutableMapOf<String, ClientFailure>()
    private var messages by mutableStateOf(emptyList<Message>())
    private var leafId by mutableStateOf<String?>(null)
    private var rewind by mutableStateOf<Rewind?>(null)

    var live by mutableStateOf<LiveState?>(null)
        private set

    val conversation: Conversation by derivedStateOf { builder.build(messages, leafId, live) }

    val rewinding: Boolean
        get() = rewind != null

    val turnRunning: Boolean
        get() = live != null

    /** The session's message tree with the settled message nearest the active leaf marked. */
    fun buildTree(): SessionTree =
        buildSessionTree(messages, settledLeafId(leafId, live?.unsettled.orEmpty()))

    /** The failed reply that ended the last closed turn, or null when that turn did not fail. */
    fun turnFailure(): TurnFailure? {
        val failed = conversation.failedStep ?: return null
        val failure =
            failed.failure?.let { ClientFailure.Answered(it) }
                ?: clientFailures[failed.id]
                ?: return null
        return TurnFailure(failed.id, failure, failed.providerId.orEmpty(), failed.model.orEmpty())
    }

    /** Loads the session, passing its active path newest first to [onLoaded], then any run. */
    fun load(onLoaded: (List<Message>) -> Unit) {
        loadJob = scope.launch {
            try {
                val loaded = api.listMessages(id)
                messages = loaded.messages
                leafId = loaded.leafIdOrNull
                onLoaded(conversation.path.asReversed())
                if (loaded.activeMessageId != null) watch()
            } catch (e: ServiceException) {
                onError(failureNotice(e.failure))
            }
        }
    }

    /**
     * Sends [text] as a new turn under [parentId], an empty string for the root, or else under the
     * pending rewind's parent or the active leaf; queues it as a follow-up when the load finds a
     * run.
     */
    fun send(text: String, selection: ModelSelection?, parentId: String?) {
        val requestParentId = parentId ?: rewind?.let { it.parentId.orEmpty() }
        rewind = null
        val pendingLoad = loadJob?.takeIf { it.isActive }
        if (pendingLoad == null) {
            startTurn(text, selection, requestParentId)
            return
        }
        scope.launch {
            pendingLoad.join()
            if (turnRunning) enqueueInput(text, selection, InputDelivery.FOLLOW_UP)
            else startTurn(text, selection, requestParentId)
        }
    }

    /** Sends the question of the turn holding [messageId] again as a sibling of that question. */
    fun regenerate(messageId: String, selection: ModelSelection?) {
        val question =
            conversation.path
                .takeWhile { it.id != messageId }
                .lastOrNull { it.role == MessageRole.USER } ?: return
        send(question.content, selection, question.parentIdOrNull.orEmpty())
    }

    fun enqueue(text: String, selection: ModelSelection?, delivery: InputDelivery) {
        scope.launch { enqueueInput(text, selection, delivery) }
    }

    fun stop() {
        if (!turnRunning) return
        call { api.abortSession(id) }
    }

    fun switchLeaf(messageId: String) {
        call {
            api.setSessionLeaf(id, messageId)
            leafId = messageId
            rewind = null
        }
    }

    /** Moves the active leaf above [questionId], keeping [draft] to restore; its text, or null. */
    fun rewind(questionId: String, draft: String): String? {
        val question = messages.firstOrNull { it.id == questionId } ?: return null
        val parentId = question.parentIdOrNull
        rewind = (rewind ?: Rewind(leafId, parentId, draft)).copy(parentId = parentId)
        leafId = parentId
        return question.content
    }

    /** Restores the leaf before the pending rewind; the draft it kept, or null without one. */
    fun cancelRewind(): String? {
        val current = rewind ?: return null
        rewind = null
        leafId = current.backupLeafId
        return current.previousDraft
    }

    fun label(messageId: String, label: String) {
        call {
            val saved = api.setMessageLabel(id, messageId, label)
            val relabel = { list: List<Message> -> list.withLabel(messageId, saved) }
            messages = relabel(messages)
            runner?.update { it.copy(messages = relabel(it.messages)) }
        }
    }

    fun close() = scope.cancel()

    private fun startTurn(text: String, selection: ModelSelection?, requestParentId: String?) {
        val parentId = if (requestParentId == null) leafId else requestParentId.ifEmpty { null }
        val user = userMessage("local-${localIds++}", parentId, text, nowMillis())
        val request =
            buildSendInputRequest(
                id,
                text,
                selection,
                InputDelivery.START,
                requestParentId,
            )
        runFrom(WatchState(messages, user.id, openLive(listOf(user))), PendingSend(user, request))
    }

    private suspend fun enqueueInput(
        text: String,
        selection: ModelSelection?,
        delivery: InputDelivery,
    ) {
        val sent =
            try {
                api.sendInput(buildSendInputRequest(id, text, selection, delivery, null))
            } catch (e: ServiceException) {
                onError(failureNotice(e.failure))
                return
            }
        if (sent.disposition == InputDisposition.STARTED) {
            watchJob.join()
            watch()
        }
    }

    private fun watch() = runFrom(WatchState(messages, leafId, openLive(emptyList())), null)

    private fun runFrom(initial: WatchState, pending: PendingSend?) {
        commit(initial)
        val next =
            LiveTurnRunner(
                LiveTurnHost(
                    api = api,
                    sessionId = id,
                    scope = scope,
                    defaultDispatcher = defaultDispatcher,
                    resumeBackoffMillis = resumeBackoffMillis,
                    commitIntervalMillis = commitIntervalMillis,
                    onTurn = onTurn,
                    onCommit = ::commit,
                    onFinish = ::finish,
                    onClientFailure = { messageId, failure -> clientFailures[messageId] = failure },
                ),
                initial,
            )
        runner = next
        watchJob = scope.launch { next.run(pending) }
    }

    private fun commit(state: WatchState) {
        messages = state.messages
        leafId = state.leafId
        live = state.live
    }

    private fun finish(state: WatchState) {
        runner = null
        messages = state.messages
        leafId = state.leafId
        live = null
    }

    private fun call(block: suspend () -> Unit) {
        scope.launch {
            try {
                block()
            } catch (e: ServiceException) {
                onError(failureNotice(e.failure))
            }
        }
    }

    private data class Rewind(
        val backupLeafId: String?,
        val parentId: String?,
        val previousDraft: String,
    )
}

private fun List<Message>.withLabel(messageId: String, saved: Message): List<Message> = map {
    if (it.id != messageId) {
        it
    } else {
        it.copy(label = saved.label)
    }
}
