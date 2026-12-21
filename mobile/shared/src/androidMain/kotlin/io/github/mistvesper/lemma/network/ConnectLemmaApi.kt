package io.github.mistvesper.lemma.network

import com.connectrpc.ConnectException
import com.connectrpc.ResponseMessage
import io.github.mistvesper.gen.lemma.v1.ApiFormat
import io.github.mistvesper.gen.lemma.v1.CreateProviderRequest
import io.github.mistvesper.gen.lemma.v1.ListMessagesResponse
import io.github.mistvesper.gen.lemma.v1.ListProvidersResponse
import io.github.mistvesper.gen.lemma.v1.Message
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
import io.github.mistvesper.gen.lemma.v1.abortSessionRequest
import io.github.mistvesper.gen.lemma.v1.checkProviderRequest
import io.github.mistvesper.gen.lemma.v1.createSessionRequest
import io.github.mistvesper.gen.lemma.v1.deleteProviderRequest
import io.github.mistvesper.gen.lemma.v1.deleteSessionRequest
import io.github.mistvesper.gen.lemma.v1.fetchModelsRequest
import io.github.mistvesper.gen.lemma.v1.getDraftRequest
import io.github.mistvesper.gen.lemma.v1.listMessagesRequest
import io.github.mistvesper.gen.lemma.v1.listProvidersRequest
import io.github.mistvesper.gen.lemma.v1.listSessionsRequest
import io.github.mistvesper.gen.lemma.v1.listWebProvidersRequest
import io.github.mistvesper.gen.lemma.v1.newModelsRequest
import io.github.mistvesper.gen.lemma.v1.renameSessionRequest
import io.github.mistvesper.gen.lemma.v1.setDraftRequest
import io.github.mistvesper.gen.lemma.v1.setMessageLabelRequest
import io.github.mistvesper.gen.lemma.v1.setSessionLeafRequest
import io.github.mistvesper.gen.lemma.v1.setWebProviderOrderRequest
import io.github.mistvesper.gen.lemma.v1.watchSessionRequest
import io.github.mistvesper.gen.lemma.v1.watchSessionStatusesRequest
import io.github.mistvesper.lemma.client.LemmaApi
import kotlinx.coroutines.channels.ReceiveChannel
import kotlinx.coroutines.channels.consumeEach
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.FlowCollector
import kotlinx.coroutines.flow.flow

/** [LemmaApi] directly over the generated ConnectRPC clients of [rpc]. */
class ConnectLemmaApi(private val rpc: LemmaRpcClient) : LemmaApi {

    override suspend fun listSessions(): List<Session> = call {
        rpc.session.listSessions(listSessionsRequest {}, emptyMap())
    }
        .sessionsList

    override suspend fun createSession(): Session = call {
        rpc.session.createSession(createSessionRequest {}, emptyMap())
    }
        .session

    override suspend fun renameSession(id: String, title: String): Session = call {
        rpc.session.renameSession(
            renameSessionRequest {
                this.id = id
                this.title = title
            },
            emptyMap(),
        )
    }
        .session

    override suspend fun deleteSession(id: String) {
        call { rpc.session.deleteSession(deleteSessionRequest { this.id = id }, emptyMap()) }
    }

    override suspend fun listMessages(sessionId: String): ListMessagesResponse = call {
        rpc.session.listMessages(listMessagesRequest { this.sessionId = sessionId }, emptyMap())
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
        label: String,
    ): Message = call {
        rpc.session.setMessageLabel(
            setMessageLabelRequest {
                this.sessionId = sessionId
                this.messageId = messageId
                this.label = label
            },
            emptyMap(),
        )
    }
        .message

    override suspend fun getDraft(sessionId: String?): String = call {
        rpc.session.getDraft(
            getDraftRequest { sessionId?.let { this.sessionId = it } },
            emptyMap(),
        )
    }
        .text

    override suspend fun setDraft(sessionId: String?, text: String) {
        call {
            rpc.session.setDraft(
                setDraftRequest {
                    sessionId?.let { this.sessionId = it }
                    this.text = text
                },
                emptyMap(),
            )
        }
    }

    override suspend fun listProviders(): ListProvidersResponse = call {
        rpc.provider.listProviders(listProvidersRequest {}, emptyMap())
    }

    override suspend fun createProvider(request: CreateProviderRequest): Provider = call {
        rpc.provider.createProvider(request, emptyMap())
    }
        .provider

    override suspend fun updateProvider(request: UpdateProviderRequest): Provider = call {
        rpc.provider.updateProvider(request, emptyMap())
    }
        .provider

    override suspend fun deleteProvider(id: String) {
        call { rpc.provider.deleteProvider(deleteProviderRequest { this.id = id }, emptyMap()) }
    }

    override suspend fun newModels(
        apiFormat: ApiFormat,
        baseUrl: String,
        ids: List<String>,
    ): List<Model> = call {
        rpc.provider.newModels(
            newModelsRequest {
                this.apiFormat = apiFormat
                this.baseUrl = baseUrl
                this.ids.addAll(ids)
            },
            emptyMap(),
        )
    }
        .modelsList

    override suspend fun fetchModels(id: String): List<String> = call {
        rpc.provider.fetchModels(fetchModelsRequest { this.id = id }, emptyMap())
    }
        .modelsList

    override suspend fun checkProvider(id: String, model: String) {
        call {
            rpc.provider.checkProvider(
                checkProviderRequest {
                    this.id = id
                    this.model = model
                },
                emptyMap(),
            )
        }
    }

    override suspend fun listWebProviders(): List<WebProvider> = call {
        rpc.provider.listWebProviders(listWebProvidersRequest {}, emptyMap())
    }
        .providersList

    override suspend fun updateWebProvider(request: UpdateWebProviderRequest): WebProvider = call {
        rpc.provider.updateWebProvider(request, emptyMap())
    }
        .provider

    override suspend fun setWebProviderOrder(
        function: SetWebProviderOrderRequest.Function,
        ids: List<String>,
    ): List<WebProvider> = call {
        rpc.provider.setWebProviderOrder(
            setWebProviderOrderRequest {
                this.function = function
                this.ids.addAll(ids)
            },
            emptyMap(),
        )
    }
        .providersList

    override suspend fun sendInput(request: SendInputRequest): SendInputResponse = call {
        rpc.agent.sendInput(request, emptyMap())
    }

    override fun watchSession(
        sessionId: String,
        afterSeq: Long,
        epoch: Long,
    ): Flow<WatchSessionResponse> = flow {
        val stream = rpc.agent.watchSession(emptyMap())
        stream.sendAndClose(
            watchSessionRequest {
                this.sessionId = sessionId
                this.afterSeq = afterSeq
                this.epoch = epoch
            }
        )
        emitStream(stream.responseChannel())
    }

    override fun watchSessionStatuses(): Flow<WatchSessionStatusesResponse> = flow {
        val stream = rpc.agent.watchSessionStatuses(emptyMap())
        stream.sendAndClose(watchSessionStatusesRequest {})
        emitStream(stream.responseChannel())
    }

    override suspend fun abortSession(sessionId: String) {
        call {
            rpc.agent.abortSession(abortSessionRequest { this.sessionId = sessionId }, emptyMap())
        }
    }
}

private suspend fun <T> FlowCollector<T>.emitStream(responses: ReceiveChannel<T>) {
    try {
        responses.consumeEach { emit(it) }
    } catch (e: ConnectException) {
        throw e.toThrowable()
    }
}

private suspend fun <T> call(request: suspend () -> ResponseMessage<T>): T =
    when (val response = request()) {
        is ResponseMessage.Success -> response.message
        is ResponseMessage.Failure -> throw response.cause.toThrowable()
    }
