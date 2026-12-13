package io.github.mistvesper.lemma.client

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flowOf

/** A [LemmaClient] for tests that records calls and delegates answers to replaceable handlers. */
class FakeLemmaClient : LemmaClient {

    /** One received call: the method name and its arguments in order. */
    data class Call(val name: String, val args: List<Any?>) {
        constructor(name: String, vararg args: Any?) : this(name, args.toList())
    }

    val calls = mutableListOf<Call>()

    var onListSessions: suspend () -> List<ClientSession> = { emptyList() }
    var onRenameSession: suspend (id: String, title: String) -> ClientSession = { id, title ->
        ClientSession(id, title, updatedAt = 0)
    }
    var onDeleteSession: suspend (id: String) -> Unit = {}
    var onListProviders: suspend () -> List<ClientProvider> = { emptyList() }
    var onCreateCustomProvider: suspend (ClientCustomProviderInput) -> ClientProvider = {
        sampleProvider("provider-1")
    }
    var onUpdateCustomProvider:
        suspend (id: String, patch: ClientCustomProviderPatch) -> ClientProvider =
        { id, _ ->
            sampleProvider(id)
        }
    var onUpdatePredefinedProvider:
        suspend (id: String, patch: ClientPredefinedProviderPatch) -> ClientProvider =
        { id, _ ->
            samplePredefinedProvider(id)
        }
    var onListWebProviders: suspend () -> List<ClientWebProvider> = { emptyList() }
    var onUpdateWebProvider:
        suspend (id: String, patch: ClientWebProviderPatch) -> ClientWebProvider =
        { id, _ ->
            ClientWebProvider(id, ClientWebProviderKind.Native, "Native", false, "", 0, 0)
        }
    var onSetWebProviderOrder:
        suspend (function: ClientWebFunction, ids: List<String>) -> List<ClientWebProvider> =
        { _, _ ->
            emptyList()
        }
    var onDeleteCustomProvider: suspend (id: String) -> Unit = {}
    var onFetchModels: suspend (id: String) -> List<String> = { emptyList() }
    var onCheckProvider: suspend (id: String, model: String) -> String = { _, _ -> "" }
    var onCreateSession: suspend () -> ClientSession = {
        ClientSession("session-${calls.count { it.name == "createSession" }}", "", updatedAt = 0)
    }
    var onListMessages: suspend (sessionId: String) -> ClientMessageTree = {
        ClientMessageTree(emptyList())
    }
    var onSetSessionLeaf: suspend (sessionId: String, leafId: String?) -> Unit = { _, _ -> }
    var onSetMessageLabel:
        suspend (sessionId: String, messageId: String, label: String?) -> ClientMessage =
        { _, messageId, label ->
            ClientMessage(messageId, "user", label = label)
        }
    var onSendInput:
        suspend (
            sessionId: String,
            content: String,
            providerId: String,
            model: String,
            delivery: ClientInputDelivery,
            parentId: String?,
        ) -> ClientSendInputResult =
        { _, _, _, _, delivery, _ ->
            val disposition =
                when (delivery) {
                    ClientInputDelivery.Start -> ClientInputDisposition.Started
                    ClientInputDelivery.Steer -> ClientInputDisposition.QueuedSteer
                    ClientInputDelivery.FollowUp -> ClientInputDisposition.QueuedFollowUp
                }
            ClientSendInputResult("message-1", disposition)
        }
    var onWatchSession: (sessionId: String, afterSeq: Long) -> Flow<AgentStreamEvent> = { _, _ ->
        flowOf(
            AgentStreamEvent.TurnStarted(1, "message-1", null, "", "openai", "gpt-4o"),
            AgentStreamEvent.TurnDone(2),
        )
    }
    var onAbortSession: suspend (sessionId: String) -> Unit = {}

    override suspend fun listSessions(): List<ClientSession> {
        calls += Call("listSessions")
        return onListSessions()
    }

    override suspend fun renameSession(id: String, title: String): ClientSession {
        calls += Call("renameSession", id, title)
        return onRenameSession(id, title)
    }

    override suspend fun deleteSession(id: String) {
        calls += Call("deleteSession", id)
        onDeleteSession(id)
    }

    override suspend fun listProviders(): List<ClientProvider> {
        calls += Call("listProviders")
        return onListProviders()
    }

    override suspend fun createCustomProvider(input: ClientCustomProviderInput): ClientProvider {
        calls += Call("createCustomProvider", input)
        return onCreateCustomProvider(input)
    }

    override suspend fun updateCustomProvider(
        id: String,
        patch: ClientCustomProviderPatch,
    ): ClientProvider {
        calls += Call("updateCustomProvider", id, patch)
        return onUpdateCustomProvider(id, patch)
    }

    override suspend fun updatePredefinedProvider(
        id: String,
        patch: ClientPredefinedProviderPatch,
    ): ClientProvider {
        calls += Call("updatePredefinedProvider", id, patch)
        return onUpdatePredefinedProvider(id, patch)
    }

    override suspend fun listWebProviders(): List<ClientWebProvider> {
        calls += Call("listWebProviders")
        return onListWebProviders()
    }

    override suspend fun updateWebProvider(
        id: String,
        patch: ClientWebProviderPatch,
    ): ClientWebProvider {
        calls += Call("updateWebProvider", id, patch)
        return onUpdateWebProvider(id, patch)
    }

    override suspend fun setWebProviderOrder(
        function: ClientWebFunction,
        ids: List<String>,
    ): List<ClientWebProvider> {
        calls += Call("setWebProviderOrder", function, ids)
        return onSetWebProviderOrder(function, ids)
    }

    override suspend fun deleteCustomProvider(id: String) {
        calls += Call("deleteCustomProvider", id)
        onDeleteCustomProvider(id)
    }

    override suspend fun fetchModels(id: String): List<String> {
        calls += Call("fetchModels", id)
        return onFetchModels(id)
    }

    override suspend fun checkProvider(id: String, model: String): String {
        calls += Call("checkProvider", id, model)
        return onCheckProvider(id, model)
    }

    override suspend fun createSession(): ClientSession {
        calls += Call("createSession")
        return onCreateSession()
    }

    override suspend fun listMessages(sessionId: String): ClientMessageTree {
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
        label: String?,
    ): ClientMessage {
        calls += Call("setMessageLabel", sessionId, messageId, label)
        return onSetMessageLabel(sessionId, messageId, label)
    }

    override suspend fun sendInput(
        sessionId: String,
        content: String,
        providerId: String,
        model: String,
        delivery: ClientInputDelivery,
        parentId: String?,
    ): ClientSendInputResult {
        calls += Call("sendInput", sessionId, content, providerId, model, delivery, parentId)
        return onSendInput(sessionId, content, providerId, model, delivery, parentId)
    }

    override fun watchSession(sessionId: String, afterSeq: Long): Flow<AgentStreamEvent> {
        calls += Call("watchSession", sessionId, afterSeq)
        return onWatchSession(sessionId, afterSeq)
    }

    override suspend fun abortSession(sessionId: String) {
        calls += Call("abortSession", sessionId)
        onAbortSession(sessionId)
    }
}
