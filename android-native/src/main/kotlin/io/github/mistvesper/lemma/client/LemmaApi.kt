package io.github.mistvesper.lemma.client

import io.github.mistvesper.lemma.core.AddProviderEndpointRequest
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.CreateProviderRequest
import io.github.mistvesper.lemma.core.EnvVar
import io.github.mistvesper.lemma.core.Environment
import io.github.mistvesper.lemma.core.ListDirectoriesReply
import io.github.mistvesper.lemma.core.ListProvidersReply
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.Reply
import io.github.mistvesper.lemma.core.Request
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
import io.github.mistvesper.lemma.core.Workspace
import kotlinx.coroutines.flow.Flow

/**
 * The Lemma services directly over the engine's contracts; every call throws [ServiceException] on
 * failure.
 */
interface LemmaApi {

    /** Answers [request] with the [Reply] variant of the same name. */
    suspend fun call(request: Request): Reply

    /**
     * Creates a session, which this client controls, whose tools work in [directories], or in a
     * scratch directory of its own when empty, adopting [settings] when non-null.
     */
    suspend fun createSession(directories: List<String>, settings: SessionSettings?): Session

    /**
     * Replaces the directories the tools of the idle session [sessionId] work in; empty returns
     * them to the scratch directory of the session.
     */
    suspend fun setSessionDirectories(sessionId: String, directories: List<String>): Session

    /** Lists the directories in [path], or in the start place of the engine's host when null. */
    suspend fun listDirectories(path: String?): ListDirectoriesReply

    /** Lists the workspaces a session can be bound to, sorted by name. */
    suspend fun listWorkspaces(): List<Workspace>

    /** Creates the empty workspace [name]. */
    suspend fun createWorkspace(name: String): Workspace

    /** Deletes the workspace [name] and every file in it, unless a session is bound to it. */
    suspend fun deleteWorkspace(name: String)

    /** Reads the environment of the commands the tools run. */
    suspend fun getEnvironment(): Environment

    /**
     * Replaces the settings of the environment of the commands the tools run, from the next turn
     * on, and returns it as stored. A null [shell] lets the engine pick one.
     */
    suspend fun updateEnvironment(
        shell: String?,
        extraPath: List<String>,
        variables: List<EnvVar>,
    ): Environment

    suspend fun renameSession(id: String, title: String): Session

    /** Deletes a session and all of its messages and its draft. */
    suspend fun deleteSession(id: String)

    /** Takes control of session [id] from whichever client has it. */
    suspend fun takeControl(id: String): Session

    /** Lets any client change session [id]; does nothing unless this client controls it. */
    suspend fun releaseControl(id: String)

    /**
     * Reads the unsent composer text of [sessionId], or of the session not created yet when null.
     */
    suspend fun getDraft(sessionId: String?): String

    /**
     * Stores [text] as the draft of [sessionId], or of the session not created yet when null; empty
     * text deletes it.
     */
    suspend fun setDraft(sessionId: String?, text: String)

    /** Reads the request settings of [sessionId], or of the session not created yet when null. */
    suspend fun getSessionSettings(sessionId: String?): SessionSettings

    /** Stores [settings] for [sessionId], or for the session not created yet when null. */
    suspend fun setSessionSettings(sessionId: String?, settings: SessionSettings)

    /** Lists every provider, the stored default model, and the canonical catalogs. */
    suspend fun listProviders(): ListProvidersReply

    /** Stores [model] as the default for new sessions; null restores automatic selection. */
    suspend fun setDefaultModel(model: ModelChoice?)

    suspend fun createProvider(request: CreateProviderRequest): Provider

    /** Renames a provider; a blank name restores the preset name, or the ID of a custom one. */
    suspend fun updateProvider(request: UpdateProviderRequest): Provider

    /** Changes one endpoint and returns its provider. */
    suspend fun updateProviderEndpoint(request: UpdateProviderEndpointRequest): Provider

    /** Adds a disabled endpoint without models to a custom provider and returns the provider. */
    suspend fun addProviderEndpoint(request: AddProviderEndpointRequest): Provider

    /**
     * Removes the endpoint [endpointId] of a custom provider that has others, with its API key and
     * models, and returns the provider.
     */
    suspend fun removeProviderEndpoint(endpointId: String): Provider

    /**
     * Restores the preset settings of the built-in provider [id] and deletes the API keys of all
     * its endpoints.
     */
    suspend fun resetProvider(id: String): Provider

    /** Deletes the custom provider [id] with the API keys and models of all its endpoints. */
    suspend fun deleteProvider(id: String)

    /**
     * Builds enabled models for [ids] with the default capabilities and parameters of [apiFormat]
     * and the context window the models.dev provider [baseUrl] selects, one per ID in order.
     */
    suspend fun newModels(apiFormat: ApiFormat, baseUrl: String, ids: List<String>): List<Model>

    /** Fetches the live model list with the stored credentials of the endpoint [endpointId]. */
    suspend fun fetchModels(endpointId: String): List<String>

    /** Sends a test request for [model] through the stored endpoint [endpointId]. */
    suspend fun checkProvider(endpointId: String, model: String)

    suspend fun listWebProviders(): List<WebProvider>

    suspend fun updateWebProvider(request: UpdateWebProviderRequest): WebProvider

    suspend fun setWebProviderOrder(function: WebFunction, ids: List<String>): List<WebProvider>

    /**
     * Streams batched events of the session [request] names, from the cursor it carries, closing
     * once the session drains back to idle.
     */
    fun watchSession(request: WatchSessionRequest): Flow<SessionFrame>

    /** Streams the session list: first all of it, then the sessions that changed or are gone. */
    fun watchSessions(): Flow<SessionListFrame>
}
