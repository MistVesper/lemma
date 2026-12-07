package io.github.mistvesper.lemma.client

import kotlinx.coroutines.flow.Flow

/**
 * The Lemma services, answered by the engine. Every call throws [ServiceException] when it fails.
 */
interface LemmaClient {

    /** Lists the sessions, most recently updated first. */
    suspend fun listSessions(): List<ClientSession>

    suspend fun renameSession(id: String, title: String): ClientSession

    /** Deletes a session and all of its messages. */
    suspend fun deleteSession(id: String)

    suspend fun listProviders(): List<ClientProvider>

    suspend fun createCustomProvider(input: ClientCustomProviderInput): ClientProvider

    suspend fun updateCustomProvider(id: String, patch: ClientCustomProviderPatch): ClientProvider

    suspend fun updatePredefinedProvider(
        id: String,
        patch: ClientPredefinedProviderPatch,
    ): ClientProvider

    suspend fun listWebProviders(): List<ClientWebProvider>

    suspend fun updateWebProvider(id: String, patch: ClientWebProviderPatch): ClientWebProvider

    suspend fun setWebProviderOrder(
        function: ClientWebFunction,
        ids: List<String>,
    ): List<ClientWebProvider>

    suspend fun deleteCustomProvider(id: String)

    /** Fetches the live model list with a stored custom provider's credentials. */
    suspend fun fetchModels(id: String): List<String>

    /** Sends a test request for [model] through the stored provider [id]. */
    suspend fun checkProvider(id: String, model: String): String

    suspend fun createSession(): ClientSession

    /** Lists the session's message tree, oldest first, with its active leaf and running turn. */
    suspend fun listMessages(sessionId: String): ClientMessageTree

    /** Moves the session's active path to end at [leafId]; null rewinds it before the root. */
    suspend fun setSessionLeaf(sessionId: String, leafId: String?)

    /** Sets the bookmark [label] on a session message; null clears it. */
    suspend fun setMessageLabel(sessionId: String, messageId: String, label: String?): ClientMessage

    /**
     * Submits [content] to [sessionId] with [delivery]: starts a new run when idle or queues onto
     * the active run. When starting idle, [parentId] branches under that message, starts a new root
     * branch when empty, or continues from the active leaf when null.
     */
    @Suppress("LongParameterList")
    suspend fun sendInput(
        sessionId: String,
        content: String,
        providerId: String,
        model: String,
        delivery: ClientInputDelivery,
        parentId: String? = null,
    ): ClientSendInputResult

    /**
     * Streams session events on [sessionId] with sequence numbers greater than [afterSeq], closing
     * once the session drains back to idle.
     */
    fun watchSession(sessionId: String, afterSeq: Long = 0L): Flow<AgentStreamEvent>

    /**
     * Clears pending queues and aborts any active run on [sessionId]; idle sessions are a no-op.
     */
    suspend fun abortSession(sessionId: String)
}
