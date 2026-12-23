package io.github.mistvesper.lemma.network

import io.github.mistvesper.lemma.client.ClientFailure
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.AbortSessionRequest
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.CheckProviderRequest
import io.github.mistvesper.lemma.core.CreateProviderRequest
import io.github.mistvesper.lemma.core.CreateSessionRequest
import io.github.mistvesper.lemma.core.DeleteProviderRequest
import io.github.mistvesper.lemma.core.DeleteSessionRequest
import io.github.mistvesper.lemma.core.Failure
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.FetchModelsRequest
import io.github.mistvesper.lemma.core.GetDraftRequest
import io.github.mistvesper.lemma.core.ListMessagesReply
import io.github.mistvesper.lemma.core.ListMessagesRequest
import io.github.mistvesper.lemma.core.ListProvidersReply
import io.github.mistvesper.lemma.core.Message
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.NewModelsRequest
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.RenameSessionRequest
import io.github.mistvesper.lemma.core.Reply
import io.github.mistvesper.lemma.core.Request
import io.github.mistvesper.lemma.core.SendInputReply
import io.github.mistvesper.lemma.core.SendInputRequest
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.core.SessionFrame
import io.github.mistvesper.lemma.core.SessionStatus
import io.github.mistvesper.lemma.core.SetDraftRequest
import io.github.mistvesper.lemma.core.SetMessageLabelRequest
import io.github.mistvesper.lemma.core.SetSessionLeafRequest
import io.github.mistvesper.lemma.core.SetWebProviderOrderRequest
import io.github.mistvesper.lemma.core.UpdateProviderRequest
import io.github.mistvesper.lemma.core.UpdateWebProviderRequest
import io.github.mistvesper.lemma.core.WatchSessionRequest
import io.github.mistvesper.lemma.core.WebFunction
import io.github.mistvesper.lemma.core.WebProvider
import io.github.mistvesper.lemma.uniffi.EngineException
import io.github.mistvesper.lemma.uniffi.LemmaEngine
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout

/**
 * The client deadline of a call that reaches a model provider, above the engine's own ten seconds.
 */
private const val PROVIDER_CALL_TIMEOUT_MILLIS = 15_000L

/**
 * [LemmaApi] over the in-process [LemmaEngine]: every call and every frame of a watch runs on
 * [Dispatchers.IO] and throws [ServiceException] on failure, and a watch ends with the flow that
 * collected it.
 */
@Suppress("InjectDispatcher")
class UniffiLemmaApi(private val engine: LemmaEngine) : LemmaApi {

    override suspend fun listSessions(): List<Session> =
        call(Request.ListSessions).expect<Reply.ListSessions>().v1

    override suspend fun createSession(): Session =
        call(Request.CreateSession(CreateSessionRequest(null))).expect<Reply.CreateSession>().v1

    override suspend fun renameSession(id: String, title: String): Session =
        call(Request.RenameSession(RenameSessionRequest(id, title)))
            .expect<Reply.RenameSession>()
            .v1

    override suspend fun deleteSession(id: String) {
        call(Request.DeleteSession(DeleteSessionRequest(id)))
    }

    override suspend fun listMessages(sessionId: String): ListMessagesReply =
        call(Request.ListMessages(ListMessagesRequest(sessionId))).expect<Reply.ListMessages>().v1

    override suspend fun setSessionLeaf(sessionId: String, leafId: String?) {
        call(Request.SetSessionLeaf(SetSessionLeafRequest(sessionId, leafId)))
    }

    override suspend fun setMessageLabel(
        sessionId: String,
        messageId: String,
        label: String,
    ): Message =
        call(Request.SetMessageLabel(SetMessageLabelRequest(sessionId, messageId, label)))
            .expect<Reply.SetMessageLabel>()
            .v1

    override suspend fun getDraft(sessionId: String?): String =
        call(Request.GetDraft(GetDraftRequest(sessionId))).expect<Reply.GetDraft>().v1

    override suspend fun setDraft(sessionId: String?, text: String) {
        call(Request.SetDraft(SetDraftRequest(sessionId, text)))
    }

    override suspend fun listProviders(): ListProvidersReply =
        call(Request.ListProviders).expect<Reply.ListProviders>().v1

    override suspend fun createProvider(request: CreateProviderRequest): Provider =
        call(Request.CreateProvider(request)).expect<Reply.CreateProvider>().v1

    override suspend fun updateProvider(request: UpdateProviderRequest): Provider =
        call(Request.UpdateProvider(request)).expect<Reply.UpdateProvider>().v1

    override suspend fun deleteProvider(id: String) {
        call(Request.DeleteProvider(DeleteProviderRequest(id)))
    }

    override suspend fun newModels(
        apiFormat: ApiFormat,
        baseUrl: String,
        ids: List<String>,
    ): List<Model> =
        providerCall(Request.NewModels(NewModelsRequest(apiFormat, baseUrl, ids)))
            .expect<Reply.NewModels>()
            .v1

    override suspend fun fetchModels(id: String): List<String> =
        providerCall(Request.FetchModels(FetchModelsRequest(id))).expect<Reply.FetchModels>().v1

    override suspend fun checkProvider(id: String, model: String) {
        providerCall(Request.CheckProvider(CheckProviderRequest(id, model)))
    }

    override suspend fun listWebProviders(): List<WebProvider> =
        call(Request.ListWebProviders).expect<Reply.ListWebProviders>().v1

    override suspend fun updateWebProvider(request: UpdateWebProviderRequest): WebProvider =
        call(Request.UpdateWebProvider(request)).expect<Reply.UpdateWebProvider>().v1

    override suspend fun setWebProviderOrder(
        function: WebFunction,
        ids: List<String>,
    ): List<WebProvider> =
        call(Request.SetWebProviderOrder(SetWebProviderOrderRequest(function, ids)))
            .expect<Reply.SetWebProviderOrder>()
            .v1

    override suspend fun sendInput(request: SendInputRequest): SendInputReply =
        call(Request.SendInput(request)).expect<Reply.SendInput>().v1

    override fun watchSession(sessionId: String, afterSeq: Long, epoch: Long): Flow<SessionFrame> =
        flow {
            openWatch { engine.watchSession(WatchSessionRequest(sessionId, afterSeq, epoch)) }
                .use { watch ->
                    while (true) {
                        val frame = withContext(Dispatchers.IO) { watch.next() } ?: break
                        emit(frame)
                    }
                }
        }

    override fun watchSessionStatuses(): Flow<List<SessionStatus>> = flow {
        openWatch { engine.watchSessionStatuses() }
            .use { watch ->
                while (true) {
                    val statuses = withContext(Dispatchers.IO) { watch.next() } ?: break
                    emit(statuses)
                }
            }
    }

    override suspend fun abortSession(sessionId: String) {
        call(Request.AbortSession(AbortSessionRequest(sessionId)))
    }

    private suspend fun call(request: Request): Reply =
        try {
            withContext(Dispatchers.IO) { engine.call(request) }
        } catch (e: EngineException) {
            throw e.toServiceException()
        }

    private suspend fun providerCall(request: Request): Reply =
        withContext(Dispatchers.IO) {
            try {
                withTimeout(PROVIDER_CALL_TIMEOUT_MILLIS) { call(request) }
            } catch (e: TimeoutCancellationException) {
                throw ServiceException(ClientFailure.RequestTimeout, e)
            }
        }
}

/** The [Reply] variant the request asked for; the engine answers every call with the same name. */
private inline fun <reified T : Reply> Reply.expect(): T =
    this as? T ?: error("the engine answered $this")

/**
 * The [ServiceException] of this engine exception: what the engine answered, or the client's
 * reason.
 */
internal fun EngineException.toServiceException(): ServiceException =
    ServiceException(
        when (this) {
            is EngineException.Failed -> ClientFailure.Answered(failure)
            is EngineException.Closed -> ClientFailure.EngineDisconnected
            is EngineException.Open ->
                ClientFailure.Answered(Failure(FailureReason.Internal, detail))
        },
        this,
    )

/** The watch [open] starts, as the client failure of an engine that refused to start it. */
private fun <T : AutoCloseable> openWatch(open: () -> T): T =
    try {
        open()
    } catch (e: EngineException) {
        throw e.toServiceException()
    }
