package io.github.mistvesper.lemma.client

import io.github.mistvesper.gen.lemma.v1.ApiFormat
import io.github.mistvesper.gen.lemma.v1.CreateProviderRequest
import io.github.mistvesper.gen.lemma.v1.InputDelivery
import io.github.mistvesper.gen.lemma.v1.InputDisposition
import io.github.mistvesper.gen.lemma.v1.ListMessagesResponse
import io.github.mistvesper.gen.lemma.v1.ListProvidersResponse
import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.gen.lemma.v1.MessageRole
import io.github.mistvesper.gen.lemma.v1.Model
import io.github.mistvesper.gen.lemma.v1.Provider
import io.github.mistvesper.gen.lemma.v1.SendInputRequest
import io.github.mistvesper.gen.lemma.v1.SendInputResponse
import io.github.mistvesper.gen.lemma.v1.Session
import io.github.mistvesper.gen.lemma.v1.SetWebProviderOrderRequest
import io.github.mistvesper.gen.lemma.v1.UpdateProviderRequest
import io.github.mistvesper.gen.lemma.v1.UpdateWebProviderRequest
import io.github.mistvesper.gen.lemma.v1.WatchSessionResponse
import io.github.mistvesper.gen.lemma.v1.WatchSessionStatusesResponse
import io.github.mistvesper.gen.lemma.v1.WebProvider
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.listMessagesResponse
import io.github.mistvesper.gen.lemma.v1.listProvidersResponse
import io.github.mistvesper.gen.lemma.v1.sendInputResponse
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.flow.flowOf

/** A [LemmaApi] for tests that records calls and delegates answers to replaceable handlers. */
class FakeLemmaApi : LemmaApi {

    /** One received call: the method name and its arguments in order. */
    data class Call(val name: String, val args: List<Any?>) {
        constructor(name: String, vararg args: Any?) : this(name, args.toList())
    }

    val calls = mutableListOf<Call>()

    var onListSessions: suspend () -> List<Session> = { emptyList() }
    var onCreateSession: suspend () -> Session = {
        sampleSession("session-${calls.count { it.name == "createSession" }}", "")
    }
    var onRenameSession: suspend (id: String, title: String) -> Session = { id, title ->
        sampleSession(id, title)
    }
    var onDeleteSession: suspend (id: String) -> Unit = {}
    var onListMessages: suspend (sessionId: String) -> ListMessagesResponse = {
        listMessagesResponse {}
    }
    var onSetSessionLeaf: suspend (sessionId: String, leafId: String?) -> Unit = { _, _ -> }
    var onSetMessageLabel:
        suspend (sessionId: String, messageId: String, label: String) -> Message =
        { _, messageId, label ->
            sampleMessage(messageId, MessageRole.MESSAGE_ROLE_USER).copy {
                if (label.isNotEmpty()) this.label = label
            }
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
    var onCheckProvider: suspend (id: String, model: String) -> String = { _, _ -> "" }
    var onListWebProviders: suspend () -> List<WebProvider> = { emptyList() }
    var onUpdateWebProvider: suspend (UpdateWebProviderRequest) -> WebProvider = { req ->
        sampleWebProvider(req.id, WebProvider.Kind.KIND_NATIVE, "Native")
    }
    var onSetWebProviderOrder:
        suspend (SetWebProviderOrderRequest.Function, List<String>) -> List<WebProvider> =
        { _, _ ->
            emptyList()
        }
    var onSendInput: suspend (SendInputRequest) -> SendInputResponse = { req ->
        sendInputResponse {
            messageId = "message-1"
            disposition =
                when (req.delivery) {
                    InputDelivery.INPUT_DELIVERY_STEER ->
                        InputDisposition.INPUT_DISPOSITION_QUEUED_STEER
                    InputDelivery.INPUT_DELIVERY_FOLLOW_UP ->
                        InputDisposition.INPUT_DISPOSITION_QUEUED_FOLLOW_UP
                    else -> InputDisposition.INPUT_DISPOSITION_STARTED
                }
        }
    }
    var onWatchSession:
        (sessionId: String, afterSeq: Long, epoch: Long) -> Flow<WatchSessionResponse> =
        { _, _, _ ->
            flowOf(defaultDoneFrame())
        }
    var onWatchSessionStatuses: () -> Flow<WatchSessionStatusesResponse> = { emptyFlow() }
    var onAbortSession: suspend (sessionId: String) -> Unit = {}

    /** Stored drafts by session ID, null for the session not created yet. */
    val drafts = mutableMapOf<String?, String>()

    /** Every [setDraft] call in order, kept apart from [calls]. */
    val draftWrites = mutableListOf<Pair<String?, String>>()
    var onGetDraft: suspend (sessionId: String?) -> String = { drafts[it].orEmpty() }
    var onSetDraft: suspend (sessionId: String?, text: String) -> Unit = { _, _ -> }

    override suspend fun listSessions(): List<Session> {
        calls += Call("listSessions")
        return onListSessions()
    }

    override suspend fun createSession(): Session {
        calls += Call("createSession")
        return onCreateSession()
    }

    override suspend fun renameSession(id: String, title: String): Session {
        calls += Call("renameSession", id, title)
        return onRenameSession(id, title)
    }

    override suspend fun deleteSession(id: String) {
        calls += Call("deleteSession", id)
        onDeleteSession(id)
    }

    override suspend fun listMessages(sessionId: String): ListMessagesResponse {
        calls += Call("listMessages", sessionId)
        return onListMessages(sessionId)
    }

    override suspend fun setSessionLeaf(sessionId: String, leafId: String?) {
        calls += Call("setSessionLeaf", sessionId, leafId)
        onSetSessionLeaf(sessionId, leafId)
    }

    override suspend fun setMessageLabel(
        sessionId: String,
        messageId: String,
        label: String,
    ): Message {
        calls += Call("setMessageLabel", sessionId, messageId, label)
        return onSetMessageLabel(sessionId, messageId, label)
    }

    override suspend fun getDraft(sessionId: String?): String = onGetDraft(sessionId)

    override suspend fun setDraft(sessionId: String?, text: String) {
        draftWrites += sessionId to text
        onSetDraft(sessionId, text)
        if (text.isEmpty()) drafts.remove(sessionId) else drafts[sessionId] = text
    }

    override suspend fun listProviders(): ListProvidersResponse {
        calls += Call("listProviders")
        return listProvidersResponse { providers.addAll(onListProviders()) }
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

    override suspend fun checkProvider(id: String, model: String): String {
        calls += Call("checkProvider", id, model)
        return onCheckProvider(id, model)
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
        function: SetWebProviderOrderRequest.Function,
        ids: List<String>,
    ): List<WebProvider> {
        calls += Call("setWebProviderOrder", function, ids)
        return onSetWebProviderOrder(function, ids)
    }

    override suspend fun sendInput(request: SendInputRequest): SendInputResponse {
        calls += Call("sendInput", request)
        return onSendInput(request)
    }

    override fun watchSession(
        sessionId: String,
        afterSeq: Long,
        epoch: Long,
    ): Flow<WatchSessionResponse> {
        calls += Call("watchSession", sessionId, afterSeq, epoch)
        return onWatchSession(sessionId, afterSeq, epoch)
    }

    override fun watchSessionStatuses(): Flow<WatchSessionStatusesResponse> =
        onWatchSessionStatuses()

    override suspend fun abortSession(sessionId: String) {
        calls += Call("abortSession", sessionId)
        onAbortSession(sessionId)
    }
}
