package io.github.mistvesper.lemma.client

import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.CreateProviderRequest
import io.github.mistvesper.lemma.core.ListProvidersReply
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.Reply
import io.github.mistvesper.lemma.core.Request
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.core.SessionFrame
import io.github.mistvesper.lemma.core.SessionStatus
import io.github.mistvesper.lemma.core.UpdateProviderRequest
import io.github.mistvesper.lemma.core.UpdateWebProviderRequest
import io.github.mistvesper.lemma.core.WatchSessionRequest
import io.github.mistvesper.lemma.core.WebFunction
import io.github.mistvesper.lemma.core.WebProvider
import kotlinx.coroutines.flow.Flow

/**
 * The Lemma services directly over the engine's contracts; every call throws [ServiceException] on
 * failure.
 */
interface LemmaApi {

    /** Answers [request] with the [Reply] variant of the same name. */
    suspend fun call(request: Request): Reply

    /** Lists sessions, most recently updated first. */
    suspend fun listSessions(): List<Session>

    suspend fun createSession(): Session

    suspend fun renameSession(id: String, title: String): Session

    /** Deletes a session and all of its messages and its draft. */
    suspend fun deleteSession(id: String)

    /**
     * Reads the unsent composer text of [sessionId], or of the session not created yet when null.
     */
    suspend fun getDraft(sessionId: String?): String

    /**
     * Stores [text] as the draft of [sessionId], or of the session not created yet when null; empty
     * text deletes it.
     */
    suspend fun setDraft(sessionId: String?, text: String)

    /** Lists every provider together with the canonical capability and parameter catalogs. */
    suspend fun listProviders(): ListProvidersReply

    suspend fun createProvider(request: CreateProviderRequest): Provider

    suspend fun updateProvider(request: UpdateProviderRequest): Provider

    suspend fun deleteProvider(id: String)

    /**
     * Builds enabled models for [ids] with the default capabilities and parameters of [apiFormat]
     * and the context window the models.dev provider [baseUrl] selects, one per ID in order.
     */
    suspend fun newModels(apiFormat: ApiFormat, baseUrl: String, ids: List<String>): List<Model>

    /** Fetches the live model list with a stored custom provider's credentials. */
    suspend fun fetchModels(id: String): List<String>

    /** Sends a test request for [model] through the stored provider [id]. */
    suspend fun checkProvider(id: String, model: String)

    suspend fun listWebProviders(): List<WebProvider>

    suspend fun updateWebProvider(request: UpdateWebProviderRequest): WebProvider

    suspend fun setWebProviderOrder(function: WebFunction, ids: List<String>): List<WebProvider>

    /**
     * Streams batched events of the session [request] names, from the cursor it carries, closing
     * once the session drains back to idle.
     */
    fun watchSession(request: WatchSessionRequest): Flow<SessionFrame>

    /** Streams real-time status changes across all sessions. */
    fun watchSessionStatuses(): Flow<List<SessionStatus>>
}
