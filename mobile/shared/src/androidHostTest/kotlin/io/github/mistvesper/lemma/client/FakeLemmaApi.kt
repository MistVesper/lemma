package io.github.mistvesper.lemma.client

import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.CreateProviderRequest
import io.github.mistvesper.lemma.core.InputDelivery
import io.github.mistvesper.lemma.core.InputDisposition
import io.github.mistvesper.lemma.core.ListDirectoriesReply
import io.github.mistvesper.lemma.core.ListMessagesReply
import io.github.mistvesper.lemma.core.ListProvidersReply
import io.github.mistvesper.lemma.core.Message
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.Reply
import io.github.mistvesper.lemma.core.Request
import io.github.mistvesper.lemma.core.SendInputReply
import io.github.mistvesper.lemma.core.SendInputRequest
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.core.SessionFrame
import io.github.mistvesper.lemma.core.SessionListFrame
import io.github.mistvesper.lemma.core.UpdateProviderRequest
import io.github.mistvesper.lemma.core.UpdateWebProviderRequest
import io.github.mistvesper.lemma.core.WatchSessionRequest
import io.github.mistvesper.lemma.core.WebFunction
import io.github.mistvesper.lemma.core.WebProvider
import io.github.mistvesper.lemma.core.WebProviderKind
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.receiveAsFlow

/** A [LemmaApi] for tests that records calls and delegates answers to replaceable handlers. */
class FakeLemmaApi : LemmaApi {

    /** One received call: the method name and its arguments in order. */
    data class Call(val name: String, val args: List<Any?>) {
        constructor(name: String, vararg args: Any?) : this(name, args.toList())
    }

    val calls = mutableListOf<Call>()

    var onCreateSession: suspend (directories: List<String>) -> Session = { directories ->
        sampleSession(
            "session-${calls.count { it.name == "createSession" }}",
            "",
            directories = directories,
        )
    }
    var onSetSessionDirectories: suspend (sessionId: String, directories: List<String>) -> Session =
        { sessionId, directories ->
            sampleSession(sessionId, directories = directories)
        }
    var onListDirectories: suspend (path: String?) -> ListDirectoriesReply = {
        ListDirectoriesReply(current = it, parent = null, entries = emptyList())
    }
    var onRenameSession: suspend (id: String, title: String) -> Session = { id, title ->
        sampleSession(id, title)
    }
    var onDeleteSession: suspend (id: String) -> Unit = {}
    var onTakeControl: suspend (id: String) -> Session = { sampleSession(it) }
    var onReleaseControl: suspend (id: String) -> Unit = {}
    var onListMessages: suspend (sessionId: String) -> ListMessagesReply = {
        sampleMessageTree(emptyList())
    }
    var onSetSessionLeaf: suspend (sessionId: String, leafId: String?) -> Unit = { _, _ -> }
    var onSetMessageLabel:
        suspend (sessionId: String, messageId: String, label: String) -> Message =
        { _, messageId, label ->
            sampleMessage(messageId, MessageRole.USER)
                .copy(label = label.takeIf { it.isNotEmpty() })
        }
    var onListProviders: suspend () -> List<Provider> = { emptyList() }
    var onCreateProvider: suspend (CreateProviderRequest) -> Provider = {
        sampleProvider("provider-1")
    }
    var onUpdateProvider: suspend (UpdateProviderRequest) -> Provider = { req ->
        sampleProvider(req.id)
    }
    var onDeleteProvider: suspend (id: String) -> Unit = {}
    var onNewModels: suspend (ApiFormat, String, List<String>) -> List<Model> = { _, _, ids ->
        ids.map { sampleModel(it) }
    }
    var onFetchModels: suspend (id: String) -> List<String> = { emptyList() }
    var onCheckProvider: suspend (id: String, model: String) -> Unit = { _, _ -> }
    var onListWebProviders: suspend () -> List<WebProvider> = { emptyList() }
    var onUpdateWebProvider: suspend (UpdateWebProviderRequest) -> WebProvider = { req ->
        sampleWebProvider(req.id, WebProviderKind.NATIVE, "Native")
    }
    var onSetWebProviderOrder: suspend (WebFunction, List<String>) -> List<WebProvider> = { _, _ ->
        emptyList()
    }
    var onSendInput: suspend (SendInputRequest) -> SendInputReply = { req ->
        SendInputReply(
            messageId = "message-1",
            disposition =
                when (req.delivery) {
                    InputDelivery.STEER -> InputDisposition.QUEUED_STEER
                    InputDelivery.FOLLOW_UP -> InputDisposition.QUEUED_FOLLOW_UP
                    InputDelivery.START -> InputDisposition.STARTED
                },
        )
    }
    var onWatchSession: (sessionId: String, afterSeq: Long, epoch: Long) -> Flow<SessionFrame> =
        { _, _, _ ->
            flowOf(defaultDoneFrame())
        }

    /** The frames of the session list, unless [onWatchSessions] delivers others. */
    val sessionFrames = Channel<SessionListFrame>(Channel.UNLIMITED)
    var onWatchSessions: () -> Flow<SessionListFrame> = { sessionFrames.receiveAsFlow() }
    var onAbortSession: suspend (sessionId: String) -> Unit = {}

    /** Stored drafts by session ID, null for the session not created yet. */
    val drafts = mutableMapOf<String?, String>()

    /** Every [setDraft] call in order, kept apart from [calls]. */
    val draftWrites = mutableListOf<Pair<String?, String>>()
    var onGetDraft: suspend (sessionId: String?) -> String = { drafts[it].orEmpty() }
    var onSetDraft: suspend (sessionId: String?, text: String) -> Unit = { _, _ -> }

    /** Answers the requests of an open session, recorded under the name of their request. */
    override suspend fun call(request: Request): Reply =
        when (request) {
            is Request.ListMessages -> {
                val sessionId = request.v1.sessionId
                calls += Call("listMessages", sessionId)
                Reply.ListMessages(onListMessages(sessionId))
            }
            is Request.SetSessionLeaf -> {
                val (sessionId, leafId) = request.v1
                calls += Call("setSessionLeaf", sessionId, leafId)
                onSetSessionLeaf(sessionId, leafId)
                Reply.SetSessionLeaf(sampleSession(sessionId).copy(leafId = leafId))
            }
            is Request.SetMessageLabel -> {
                val (sessionId, messageId, label) = request.v1
                calls += Call("setMessageLabel", sessionId, messageId, label)
                Reply.SetMessageLabel(onSetMessageLabel(sessionId, messageId, label))
            }
            is Request.SendInput -> {
                calls += Call("sendInput", request.v1)
                Reply.SendInput(onSendInput(request.v1))
            }
            is Request.AbortSession -> {
                calls += Call("abortSession", request.v1.sessionId)
                onAbortSession(request.v1.sessionId)
                Reply.AbortSession
            }
            is Request.TakeControl -> Reply.TakeControl(takeControl(request.v1.sessionId))
            is Request.ReleaseControl -> {
                releaseControl(request.v1.sessionId)
                Reply.ReleaseControl
            }
            else -> error("an open session never sends $request")
        }

    /** Creates a session and lists it, as the engine does. */
    override suspend fun createSession(directories: List<String>): Session {
        calls += Call("createSession", directories)
        return onCreateSession(directories).also {
            sessionFrames.send(sampleSessionListFrame(it))
        }
    }

    override suspend fun setSessionDirectories(
        sessionId: String,
        directories: List<String>,
    ): Session {
        calls += Call("setSessionDirectories", sessionId, directories)
        return onSetSessionDirectories(sessionId, directories)
    }

    override suspend fun listDirectories(path: String?): ListDirectoriesReply {
        calls += Call("listDirectories", path)
        return onListDirectories(path)
    }

    override suspend fun renameSession(id: String, title: String): Session {
        calls += Call("renameSession", id, title)
        return onRenameSession(id, title)
    }

    override suspend fun deleteSession(id: String) {
        calls += Call("deleteSession", id)
        onDeleteSession(id)
    }

    override suspend fun takeControl(id: String): Session {
        calls += Call("takeControl", id)
        return onTakeControl(id)
    }

    override suspend fun releaseControl(id: String) {
        calls += Call("releaseControl", id)
        onReleaseControl(id)
    }

    override suspend fun getDraft(sessionId: String?): String = onGetDraft(sessionId)

    override suspend fun setDraft(sessionId: String?, text: String) {
        draftWrites += sessionId to text
        onSetDraft(sessionId, text)
        if (text.isEmpty()) drafts.remove(sessionId) else drafts[sessionId] = text
    }

    override suspend fun listProviders(): ListProvidersReply {
        calls += Call("listProviders")
        return ListProvidersReply(
            providers = onListProviders(),
            capabilityCatalog = emptyList(),
            paramCatalog = emptyList(),
        )
    }

    override suspend fun createProvider(request: CreateProviderRequest): Provider {
        calls += Call("createProvider", request)
        return onCreateProvider(request)
    }

    override suspend fun updateProvider(request: UpdateProviderRequest): Provider {
        calls += Call("updateProvider", request)
        return onUpdateProvider(request)
    }

    override suspend fun deleteProvider(id: String) {
        calls += Call("deleteProvider", id)
        onDeleteProvider(id)
    }

    override suspend fun newModels(
        apiFormat: ApiFormat,
        baseUrl: String,
        ids: List<String>,
    ): List<Model> {
        calls += Call("newModels", apiFormat, baseUrl, ids)
        return onNewModels(apiFormat, baseUrl, ids)
    }

    override suspend fun fetchModels(id: String): List<String> {
        calls += Call("fetchModels", id)
        return onFetchModels(id)
    }

    override suspend fun checkProvider(id: String, model: String) {
        calls += Call("checkProvider", id, model)
        onCheckProvider(id, model)
    }

    override suspend fun listWebProviders(): List<WebProvider> {
        calls += Call("listWebProviders")
        return onListWebProviders()
    }

    override suspend fun updateWebProvider(request: UpdateWebProviderRequest): WebProvider {
        calls += Call("updateWebProvider", request)
        return onUpdateWebProvider(request)
    }

    override suspend fun setWebProviderOrder(
        function: WebFunction,
        ids: List<String>,
    ): List<WebProvider> {
        calls += Call("setWebProviderOrder", function, ids)
        return onSetWebProviderOrder(function, ids)
    }

    override fun watchSession(request: WatchSessionRequest): Flow<SessionFrame> {
        val (sessionId, afterSeq, epoch) = request
        calls += Call("watchSession", sessionId, afterSeq, epoch)
        return onWatchSession(sessionId, afterSeq, epoch)
    }

    override fun watchSessions(): Flow<SessionListFrame> = onWatchSessions()
}
