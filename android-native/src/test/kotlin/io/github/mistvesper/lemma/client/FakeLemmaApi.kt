package io.github.mistvesper.lemma.client

import io.github.mistvesper.lemma.core.AddProviderEndpointRequest
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.CapabilityCatalogItem
import io.github.mistvesper.lemma.core.CreateProviderRequest
import io.github.mistvesper.lemma.core.EnvVar
import io.github.mistvesper.lemma.core.Environment
import io.github.mistvesper.lemma.core.InputDelivery
import io.github.mistvesper.lemma.core.InputDisposition
import io.github.mistvesper.lemma.core.ListDirectoriesReply
import io.github.mistvesper.lemma.core.ListMessagesReply
import io.github.mistvesper.lemma.core.ListProvidersReply
import io.github.mistvesper.lemma.core.Message
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.core.ParamCatalogItem
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.Reply
import io.github.mistvesper.lemma.core.Request
import io.github.mistvesper.lemma.core.SendInputReply
import io.github.mistvesper.lemma.core.SendInputRequest
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.core.SessionFrame
import io.github.mistvesper.lemma.core.SessionListFrame
import io.github.mistvesper.lemma.core.SessionSettings
import io.github.mistvesper.lemma.core.UpdateProviderEndpointRequest
import io.github.mistvesper.lemma.core.UpdateProviderRequest
import io.github.mistvesper.lemma.core.UpdateWebProviderRequest
import io.github.mistvesper.lemma.core.WatchSessionRequest
import io.github.mistvesper.lemma.core.WebFunction
import io.github.mistvesper.lemma.core.WebProvider
import io.github.mistvesper.lemma.core.WebProviderKind
import io.github.mistvesper.lemma.core.Workspace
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

    var onCreateSession:
        suspend (directories: List<String>, settings: SessionSettings?) -> Session =
        { directories, _ ->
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
    var onListWorkspaces: suspend () -> List<Workspace> = { emptyList() }
    var onCreateWorkspace: suspend (name: String) -> Workspace = { sampleWorkspace(it) }
    var onDeleteWorkspace: suspend (name: String) -> Unit = {}
    var onGetEnvironment: suspend () -> Environment = { sampleEnvironment() }
    var onUpdateEnvironment: suspend (String?, List<String>, List<EnvVar>) -> Environment =
        { shell, extraPath, variables ->
            sampleEnvironment(extraPath, variables, shell)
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
    var defaultModel: ModelChoice? = null
    var onDefaultModel: () -> ModelChoice? = { defaultModel }
    var onSetDefaultModel: suspend (ModelChoice?) -> Unit = { defaultModel = it }
    var onCapabilityCatalog: () -> List<CapabilityCatalogItem> = { emptyList() }
    var onParamCatalog: () -> List<ParamCatalogItem> = { emptyList() }
    var onCreateProvider: suspend (CreateProviderRequest) -> Provider = {
        sampleProvider("provider-1")
    }
    var onUpdateProvider: suspend (UpdateProviderRequest) -> Provider = { req ->
        sampleProvider(req.id)
    }
    var onUpdateProviderEndpoint: suspend (UpdateProviderEndpointRequest) -> Provider = { req ->
        sampleProvider(req.endpointId.substringBefore(':'))
    }
    var onAddProviderEndpoint: suspend (AddProviderEndpointRequest) -> Provider = { req ->
        sampleProvider(req.providerId)
    }
    var onRemoveProviderEndpoint: suspend (endpointId: String) -> Provider = {
        sampleProvider(it.substringBefore(':'))
    }
    var onResetProvider: suspend (id: String) -> Provider = { samplePredefinedProvider(it) }
    var onDeleteProvider: suspend (id: String) -> Unit = {}
    var onNewModels: suspend (ApiFormat, String, List<String>) -> List<Model> = { _, _, ids ->
        ids.map { sampleModel(it) }
    }
    var onFetchModels: suspend (endpointId: String) -> List<String> = { emptyList() }
    var onCheckProvider: suspend (endpointId: String, model: String) -> Unit = { _, _ -> }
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

    /** Stored per-session request settings by session ID, null for the session not created yet. */
    val sessionSettings = mutableMapOf<String?, SessionSettings>()

    /** Every [setSessionSettings] call in order, kept apart from [calls]. */
    val sessionSettingsWrites = mutableListOf<Pair<String?, SessionSettings>>()

    /** Initial [SessionSettings] passed to each [createSession] call in order. */
    val createdSessionSettings = mutableListOf<SessionSettings?>()
    var onGetSessionSettings: suspend (sessionId: String?) -> SessionSettings = {
        sessionSettings[it]
            ?: SessionSettings(model = null, webSearchMode = null, params = emptyMap())
    }
    var onSetSessionSettings: suspend (sessionId: String?, settings: SessionSettings) -> Unit =
        { _, _ ->
        }

    override suspend fun call(request: Request): Reply = answerOpenSession(request)

    /** Creates a session and lists it, as the engine does. */
    override suspend fun createSession(
        directories: List<String>,
        settings: SessionSettings?,
    ): Session {
        calls += Call("createSession", directories)
        createdSessionSettings += settings
        return onCreateSession(directories, settings).also { created ->
            if (
                settings != null && (settings.webSearchMode != null || settings.params.isNotEmpty())
            ) {
                sessionSettings[created.id] = settings
            }
            sessionFrames.send(sampleSessionListFrame(created))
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

    override suspend fun listWorkspaces(): List<Workspace> {
        calls += Call("listWorkspaces")
        return onListWorkspaces()
    }

    override suspend fun createWorkspace(name: String): Workspace {
        calls += Call("createWorkspace", name)
        return onCreateWorkspace(name)
    }

    override suspend fun deleteWorkspace(name: String) {
        calls += Call("deleteWorkspace", name)
        onDeleteWorkspace(name)
    }

    override suspend fun getEnvironment(): Environment {
        calls += Call("getEnvironment")
        return onGetEnvironment()
    }

    override suspend fun updateEnvironment(
        shell: String?,
        extraPath: List<String>,
        variables: List<EnvVar>,
    ): Environment {
        calls += Call("updateEnvironment", shell, extraPath, variables)
        return onUpdateEnvironment(shell, extraPath, variables)
    }

    override suspend fun renameSession(id: String, title: String): Session {
        calls += Call("renameSession", id, title)
        return onRenameSession(id, title)
    }

    override suspend fun deleteSession(id: String) {
        calls += Call("deleteSession", id)
        onDeleteSession(id)
        drafts.remove(id)
        sessionSettings.remove(id)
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

    override suspend fun getSessionSettings(sessionId: String?): SessionSettings =
        onGetSessionSettings(sessionId)

    override suspend fun setSessionSettings(sessionId: String?, settings: SessionSettings) {
        sessionSettingsWrites += sessionId to settings
        onSetSessionSettings(sessionId, settings)
        if (settings.model == null && settings.webSearchMode == null && settings.params.isEmpty()) {
            sessionSettings.remove(sessionId)
        } else {
            sessionSettings[sessionId] = settings
        }
    }

    override suspend fun listProviders(): ListProvidersReply {
        calls += Call("listProviders")
        return ListProvidersReply(
            providers = onListProviders(),
            defaultModel = onDefaultModel(),
            capabilityCatalog = onCapabilityCatalog(),
            paramCatalog = onParamCatalog(),
        )
    }

    override suspend fun setDefaultModel(model: ModelChoice?) {
        calls += Call("setDefaultModel", model)
        onSetDefaultModel(model)
    }

    override suspend fun createProvider(request: CreateProviderRequest): Provider {
        calls += Call("createProvider", request)
        return onCreateProvider(request)
    }

    override suspend fun updateProvider(request: UpdateProviderRequest): Provider {
        calls += Call("updateProvider", request)
        return onUpdateProvider(request)
    }

    override suspend fun updateProviderEndpoint(request: UpdateProviderEndpointRequest): Provider {
        calls += Call("updateProviderEndpoint", request)
        return onUpdateProviderEndpoint(request)
    }

    override suspend fun addProviderEndpoint(request: AddProviderEndpointRequest): Provider {
        calls += Call("addProviderEndpoint", request)
        return onAddProviderEndpoint(request)
    }

    override suspend fun removeProviderEndpoint(endpointId: String): Provider {
        calls += Call("removeProviderEndpoint", endpointId)
        return onRemoveProviderEndpoint(endpointId)
    }

    override suspend fun resetProvider(id: String): Provider {
        calls += Call("resetProvider", id)
        return onResetProvider(id)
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

    override suspend fun fetchModels(endpointId: String): List<String> {
        calls += Call("fetchModels", endpointId)
        return onFetchModels(endpointId)
    }

    override suspend fun checkProvider(endpointId: String, model: String) {
        calls += Call("checkProvider", endpointId, model)
        onCheckProvider(endpointId, model)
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
