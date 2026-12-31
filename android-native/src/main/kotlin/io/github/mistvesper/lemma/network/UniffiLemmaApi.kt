package io.github.mistvesper.lemma.network

import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.AddProviderEndpointRequest
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.CheckProviderRequest
import io.github.mistvesper.lemma.core.CreateProviderRequest
import io.github.mistvesper.lemma.core.CreateSessionRequest
import io.github.mistvesper.lemma.core.CreateWorkspaceRequest
import io.github.mistvesper.lemma.core.DeleteProviderRequest
import io.github.mistvesper.lemma.core.DeleteSessionRequest
import io.github.mistvesper.lemma.core.DeleteWorkspaceRequest
import io.github.mistvesper.lemma.core.EnvVar
import io.github.mistvesper.lemma.core.Environment
import io.github.mistvesper.lemma.core.Failure
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.FetchModelsRequest
import io.github.mistvesper.lemma.core.GetDraftRequest
import io.github.mistvesper.lemma.core.GetSessionSettingsRequest
import io.github.mistvesper.lemma.core.ListDirectoriesReply
import io.github.mistvesper.lemma.core.ListDirectoriesRequest
import io.github.mistvesper.lemma.core.ListProvidersReply
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.core.NewModelsRequest
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.ReleaseControlRequest
import io.github.mistvesper.lemma.core.RemoveProviderEndpointRequest
import io.github.mistvesper.lemma.core.RenameSessionRequest
import io.github.mistvesper.lemma.core.Reply
import io.github.mistvesper.lemma.core.Request
import io.github.mistvesper.lemma.core.ResetProviderRequest
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.core.SessionFrame
import io.github.mistvesper.lemma.core.SessionListFrame
import io.github.mistvesper.lemma.core.SessionSettings
import io.github.mistvesper.lemma.core.SetDefaultModelRequest
import io.github.mistvesper.lemma.core.SetDraftRequest
import io.github.mistvesper.lemma.core.SetSessionDirectoriesRequest
import io.github.mistvesper.lemma.core.SetSessionSettingsRequest
import io.github.mistvesper.lemma.core.SetWebProviderOrderRequest
import io.github.mistvesper.lemma.core.TakeControlRequest
import io.github.mistvesper.lemma.core.UpdateEnvironmentRequest
import io.github.mistvesper.lemma.core.UpdateProviderEndpointRequest
import io.github.mistvesper.lemma.core.UpdateProviderRequest
import io.github.mistvesper.lemma.core.UpdateWebProviderRequest
import io.github.mistvesper.lemma.core.WatchSessionRequest
import io.github.mistvesper.lemma.core.WebFunction
import io.github.mistvesper.lemma.core.WebProvider
import io.github.mistvesper.lemma.core.Workspace
import io.github.mistvesper.lemma.surface.ClientFailure
import io.github.mistvesper.lemma.uniffi.EngineException
import io.github.mistvesper.lemma.uniffi.LemmaEngine
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.withContext

/**
 * [LemmaApi] over the in-process [LemmaEngine]: every call and every frame of a watch runs on
 * [Dispatchers.IO] and throws [ServiceException] on failure, and a watch ends with the flow that
 * collected it.
 */
@Suppress("InjectDispatcher")
class UniffiLemmaApi(private val engine: LemmaEngine) : LemmaApi {

    override suspend fun call(request: Request): Reply =
        withContext(Dispatchers.IO) {
            try {
                engine.call(request)
            } catch (e: EngineException) {
                throw e.toServiceException()
            }
        }

    override suspend fun createSession(
        directories: List<String>,
        settings: SessionSettings?,
    ): Session =
        call(Request.CreateSession(CreateSessionRequest(directories, settings)))
            .expect<Reply.CreateSession>()
            .v1

    override suspend fun setSessionDirectories(
        sessionId: String,
        directories: List<String>,
    ): Session =
        call(Request.SetSessionDirectories(SetSessionDirectoriesRequest(sessionId, directories)))
            .expect<Reply.SetSessionDirectories>()
            .v1

    override suspend fun listDirectories(path: String?): ListDirectoriesReply =
        call(Request.ListDirectories(ListDirectoriesRequest(path)))
            .expect<Reply.ListDirectories>()
            .v1

    override suspend fun listWorkspaces(): List<Workspace> =
        call(Request.ListWorkspaces).expect<Reply.ListWorkspaces>().v1

    override suspend fun createWorkspace(name: String): Workspace =
        call(Request.CreateWorkspace(CreateWorkspaceRequest(name)))
            .expect<Reply.CreateWorkspace>()
            .v1

    override suspend fun deleteWorkspace(name: String) {
        call(Request.DeleteWorkspace(DeleteWorkspaceRequest(name)))
    }

    override suspend fun getEnvironment(): Environment =
        call(Request.GetEnvironment).expect<Reply.GetEnvironment>().v1

    override suspend fun updateEnvironment(
        shell: String?,
        extraPath: List<String>,
        variables: List<EnvVar>,
    ): Environment =
        call(Request.UpdateEnvironment(UpdateEnvironmentRequest(shell, extraPath, variables)))
            .expect<Reply.UpdateEnvironment>()
            .v1

    override suspend fun renameSession(id: String, title: String): Session =
        call(Request.RenameSession(RenameSessionRequest(id, title)))
            .expect<Reply.RenameSession>()
            .v1

    override suspend fun deleteSession(id: String) {
        call(Request.DeleteSession(DeleteSessionRequest(id)))
    }

    override suspend fun takeControl(id: String): Session =
        call(Request.TakeControl(TakeControlRequest(id))).expect<Reply.TakeControl>().v1

    override suspend fun releaseControl(id: String) {
        call(Request.ReleaseControl(ReleaseControlRequest(id)))
    }

    override suspend fun getDraft(sessionId: String?): String =
        call(Request.GetDraft(GetDraftRequest(sessionId))).expect<Reply.GetDraft>().v1

    override suspend fun setDraft(sessionId: String?, text: String) {
        call(Request.SetDraft(SetDraftRequest(sessionId, text)))
    }

    override suspend fun getSessionSettings(sessionId: String?): SessionSettings =
        call(Request.GetSessionSettings(GetSessionSettingsRequest(sessionId)))
            .expect<Reply.GetSessionSettings>()
            .v1

    override suspend fun setSessionSettings(sessionId: String?, settings: SessionSettings) {
        call(Request.SetSessionSettings(SetSessionSettingsRequest(sessionId, settings)))
    }

    override suspend fun listProviders(): ListProvidersReply =
        call(Request.ListProviders).expect<Reply.ListProviders>().v1

    override suspend fun setDefaultModel(model: ModelChoice?) {
        call(Request.SetDefaultModel(SetDefaultModelRequest(model)))
    }

    override suspend fun createProvider(request: CreateProviderRequest): Provider =
        call(Request.CreateProvider(request)).expect<Reply.CreateProvider>().v1

    override suspend fun updateProvider(request: UpdateProviderRequest): Provider =
        call(Request.UpdateProvider(request)).expect<Reply.UpdateProvider>().v1

    override suspend fun updateProviderEndpoint(request: UpdateProviderEndpointRequest): Provider =
        call(Request.UpdateProviderEndpoint(request)).expect<Reply.UpdateProviderEndpoint>().v1

    override suspend fun addProviderEndpoint(request: AddProviderEndpointRequest): Provider =
        call(Request.AddProviderEndpoint(request)).expect<Reply.AddProviderEndpoint>().v1

    override suspend fun removeProviderEndpoint(endpointId: String): Provider =
        call(Request.RemoveProviderEndpoint(RemoveProviderEndpointRequest(endpointId)))
            .expect<Reply.RemoveProviderEndpoint>()
            .v1

    override suspend fun resetProvider(id: String): Provider =
        call(Request.ResetProvider(ResetProviderRequest(id))).expect<Reply.ResetProvider>().v1

    override suspend fun deleteProvider(id: String) {
        call(Request.DeleteProvider(DeleteProviderRequest(id)))
    }

    override suspend fun newModels(
        apiFormat: ApiFormat,
        baseUrl: String,
        ids: List<String>,
    ): List<Model> =
        call(Request.NewModels(NewModelsRequest(apiFormat, baseUrl, ids)))
            .expect<Reply.NewModels>()
            .v1

    override suspend fun fetchModels(endpointId: String): List<String> =
        call(Request.FetchModels(FetchModelsRequest(endpointId))).expect<Reply.FetchModels>().v1

    override suspend fun checkProvider(endpointId: String, model: String) {
        call(Request.CheckProvider(CheckProviderRequest(endpointId, model)))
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

    override fun watchSession(request: WatchSessionRequest): Flow<SessionFrame> = flow {
        openWatch { engine.watchSession(request) }
            .use { watch ->
                while (true) {
                    val frame = withContext(Dispatchers.IO) { watch.next() } ?: break
                    emit(frame)
                }
            }
    }

    override fun watchSessions(): Flow<SessionListFrame> = flow {
        openWatch { engine.watchSessions() }
            .use { watch ->
                while (true) {
                    val frame = withContext(Dispatchers.IO) { watch.next() } ?: break
                    emit(frame)
                }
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
