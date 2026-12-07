package io.github.mistvesper.lemma.network

import com.connectrpc.ConnectException
import com.connectrpc.ResponseMessage
import io.github.mistvesper.gen.lemma.v1.SessionEvent
import io.github.mistvesper.gen.lemma.v1.abortSessionRequest
import io.github.mistvesper.gen.lemma.v1.createSessionRequest
import io.github.mistvesper.gen.lemma.v1.deleteCustomProviderRequest
import io.github.mistvesper.gen.lemma.v1.deleteSessionRequest
import io.github.mistvesper.gen.lemma.v1.fetchModelsRequest
import io.github.mistvesper.gen.lemma.v1.listMessagesRequest
import io.github.mistvesper.gen.lemma.v1.listProvidersRequest
import io.github.mistvesper.gen.lemma.v1.listSessionsRequest
import io.github.mistvesper.gen.lemma.v1.listWebProvidersRequest
import io.github.mistvesper.gen.lemma.v1.renameSessionRequest
import io.github.mistvesper.gen.lemma.v1.sendInputRequest
import io.github.mistvesper.gen.lemma.v1.setMessageLabelRequest
import io.github.mistvesper.gen.lemma.v1.setSessionLeafRequest
import io.github.mistvesper.gen.lemma.v1.watchSessionRequest
import io.github.mistvesper.lemma.client.AgentStreamEvent
import io.github.mistvesper.lemma.client.ClientCustomProviderInput
import io.github.mistvesper.lemma.client.ClientCustomProviderPatch
import io.github.mistvesper.lemma.client.ClientInputDelivery
import io.github.mistvesper.lemma.client.ClientMessage
import io.github.mistvesper.lemma.client.ClientMessageTree
import io.github.mistvesper.lemma.client.ClientPredefinedProviderPatch
import io.github.mistvesper.lemma.client.ClientProvider
import io.github.mistvesper.lemma.client.ClientSendInputResult
import io.github.mistvesper.lemma.client.ClientSession
import io.github.mistvesper.lemma.client.ClientWebFunction
import io.github.mistvesper.lemma.client.ClientWebProvider
import io.github.mistvesper.lemma.client.ClientWebProviderPatch
import io.github.mistvesper.lemma.client.LemmaClient
import kotlinx.coroutines.channels.ReceiveChannel
import kotlinx.coroutines.channels.consumeEach
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.FlowCollector
import kotlinx.coroutines.flow.flow

/** [LemmaClient] over the Connect clients of [rpc]. */
class ConnectLemmaClient(private val rpc: LemmaRpcClient) : LemmaClient {

    override suspend fun listSessions(): List<ClientSession> = call {
        rpc.session.listSessions(listSessionsRequest {}, emptyMap())
    }
        .sessionsList
        .map { it.toClient() }

    override suspend fun renameSession(id: String, title: String): ClientSession = call {
        rpc.session.renameSession(
            renameSessionRequest {
                this.id = id
                this.title = title
            },
            emptyMap(),
        )
    }
        .session
        .toClient()

    override suspend fun deleteSession(id: String) {
        call { rpc.session.deleteSession(deleteSessionRequest { this.id = id }, emptyMap()) }
    }

    override suspend fun listProviders(): List<ClientProvider> = call {
        rpc.provider.listProviders(listProvidersRequest {}, emptyMap())
    }
        .providersList
        .map { it.toClient() }

    override suspend fun createCustomProvider(input: ClientCustomProviderInput): ClientProvider {
        val request = customProviderCreateRequest(input)
        return call { rpc.provider.createCustomProvider(request, emptyMap()) }.provider.toClient()
    }

    override suspend fun updateCustomProvider(
        id: String,
        patch: ClientCustomProviderPatch,
    ): ClientProvider {
        val request = customProviderUpdateRequest(id, patch)
        return call { rpc.provider.updateCustomProvider(request, emptyMap()) }.provider.toClient()
    }

    override suspend fun updatePredefinedProvider(
        id: String,
        patch: ClientPredefinedProviderPatch,
    ): ClientProvider {
        val request = predefinedProviderUpdateRequest(id, patch)
        return call { rpc.provider.updatePredefinedProvider(request, emptyMap()) }
            .provider
            .toClient()
    }

    override suspend fun listWebProviders(): List<ClientWebProvider> = call {
        rpc.provider.listWebProviders(listWebProvidersRequest {}, emptyMap())
    }
        .providersList
        .map { it.toClient() }

    override suspend fun updateWebProvider(
        id: String,
        patch: ClientWebProviderPatch,
    ): ClientWebProvider {
        val request = webProviderUpdateRequest(id, patch)
        return call { rpc.provider.updateWebProvider(request, emptyMap()) }.provider.toClient()
    }

    override suspend fun setWebProviderOrder(
        function: ClientWebFunction,
        ids: List<String>,
    ): List<ClientWebProvider> {
        val request = webProviderOrderRequest(function, ids)
        return call { rpc.provider.setWebProviderOrder(request, emptyMap()) }
            .providersList
            .map { it.toClient() }
    }

    override suspend fun deleteCustomProvider(id: String) {
        call {
            rpc.provider.deleteCustomProvider(
                deleteCustomProviderRequest { this.id = id },
                emptyMap(),
            )
        }
    }

    override suspend fun fetchModels(id: String): List<String> = call {
        rpc.provider.fetchModels(fetchModelsRequest { this.id = id }, emptyMap())
    }
        .modelsList

    override suspend fun checkProvider(id: String, model: String): String {
        val request = storedProviderCheckRequest(id, model)
        return call { rpc.provider.checkProvider(request, emptyMap()) }.error
    }

    override suspend fun createSession(): ClientSession = call {
        rpc.session.createSession(createSessionRequest {}, emptyMap())
    }
        .session
        .toClient()

    override suspend fun listMessages(sessionId: String): ClientMessageTree {
        val response = call {
            rpc.session.listMessages(listMessagesRequest { this.sessionId = sessionId }, emptyMap())
        }
        return ClientMessageTree(
            messages = response.messagesList.map { it.toClient() },
            leafId = if (response.hasLeafId()) response.leafId else null,
            activeMessageId = if (response.hasActiveMessageId()) response.activeMessageId else null,
        )
    }

    override suspend fun setSessionLeaf(sessionId: String, leafId: String?) {
        call {
            rpc.session.setSessionLeaf(
                setSessionLeafRequest {
                    this.sessionId = sessionId
                    leafId?.let { this.leafId = it }
                },
                emptyMap(),
            )
        }
    }

    override suspend fun setMessageLabel(
        sessionId: String,
        messageId: String,
        label: String?,
    ): ClientMessage = call {
        rpc.session.setMessageLabel(
            setMessageLabelRequest {
                this.sessionId = sessionId
                this.messageId = messageId
                this.label = label.orEmpty()
            },
            emptyMap(),
        )
    }
        .message
        .toClient()

    override suspend fun sendInput(
        sessionId: String,
        content: String,
        providerId: String,
        model: String,
        delivery: ClientInputDelivery,
        parentId: String?,
    ): ClientSendInputResult = call {
        rpc.agent.sendInput(
            sendInputRequest {
                this.sessionId = sessionId
                this.content = content
                this.providerId = providerId
                this.model = model
                this.delivery = delivery.toProto()
                parentId?.let { this.parentId = it }
            },
            emptyMap(),
        )
    }
        .toClient()

    override fun watchSession(sessionId: String, afterSeq: Long): Flow<AgentStreamEvent> = flow {
        val stream = rpc.agent.watchSession(emptyMap())
        stream.sendAndClose(
            watchSessionRequest {
                this.sessionId = sessionId
                this.afterSeq = afterSeq
            }
        )
        emitEvents(stream.responseChannel()) { it.event }
    }

    override suspend fun abortSession(sessionId: String) {
        call {
            rpc.agent.abortSession(abortSessionRequest { this.sessionId = sessionId }, emptyMap())
        }
    }
}

private suspend fun <T> FlowCollector<AgentStreamEvent>.emitEvents(
    responses: ReceiveChannel<T>,
    event: (T) -> SessionEvent,
) {
    try {
        responses.consumeEach { emit(event(it).toStreamEvent()) }
    } catch (e: ConnectException) {
        throw e.toServiceException()
    }
}

private suspend fun <T> call(request: suspend () -> ResponseMessage<T>): T =
    when (val response = request()) {
        is ResponseMessage.Success -> response.message
        is ResponseMessage.Failure -> throw response.cause.toServiceException()
    }
