package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.core.ParamControl
import io.github.mistvesper.lemma.core.ParamState
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.SessionSettings
import io.github.mistvesper.lemma.core.WebSearchMode
import io.github.mistvesper.lemma.surface.ClientFailure
import kotlinx.coroutines.CoroutineScope

/**
 * Coordinates the active session's request parameters and web search mode over [SessionRequestSync]
 * for [AgentViewModel] and [SessionCreation].
 */
internal class SessionRequestController(
    api: LemmaApi,
    scope: CoroutineScope,
    private val openSessionId: () -> String?,
    private val providers: () -> List<Provider>,
    private val selection: () -> ModelChoice?,
    onFailure: (ClientFailure) -> Unit,
) {
    private val sync =
        SessionRequestSync(
            api = api,
            scope = scope,
            onLoadFailed = onFailure,
            onSaveFailed = onFailure,
        )

    val current: SessionSettings
        get() = sync.current

    /** The model stored for the active session; null when none was selected. */
    val currentModel: ModelChoice?
        get() = current.model

    private val resolved: ResolvedTurnControls
        get() = providers().turnControlsOf(selection(), current)

    val webSearchMode: WebSearchMode
        get() = resolved.webSearchMode

    val builtinWebSearch: Boolean
        get() = resolved.builtinWebSearch

    val pillControls: List<ParamControl>
        get() = pillParams(resolved.controls)

    val pillLevel: String?
        get() = pillLevel(pillControls)

    val paneControls: List<ParamControl>
        get() = paneParams(resolved.controls, webSearchMode)

    fun open(sessionId: String?) {
        sync.open(sessionId)
    }

    fun forget(sessionId: String) {
        sync.forget(sessionId)
    }

    suspend fun awaitQueued(sessionId: String) {
        sync.awaitQueued(sessionId)
    }

    /** Stores [choice] as the model of the active session, leaving the engine default as it is. */
    fun setModel(choice: ModelChoice) {
        sync.change(openSessionId(), withSessionModel(current, choice))
    }

    fun setWebSearchMode(mode: WebSearchMode) {
        sync.change(openSessionId(), withWebSearchMode(current, mode))
    }

    fun setParamState(name: String, state: ParamState) {
        val choice = selection() ?: return
        sync.change(
            openSessionId(),
            withModelParamState(current, requestModelKey(choice), name, state),
        )
    }

    /** Prepares [choice] with active settings, returning its turn target and pinned settings. */
    fun prepareTurn(choice: ModelChoice?): PreparedTurn? = choice?.let {
        providers().prepareTurn(it, current)
    }

    /** Persists [pinned] on the currently open session. */
    fun pinOpenSession(sessionId: String, pinned: SessionSettings) {
        sync.change(sessionId, pinned)
    }

    /** Snapshot of the new-session settings before creation. */
    fun snapshotNewSession(): SessionSettings = sync.settingsOf(null)

    /**
     * Clears new-session settings after creation unless changed since [snapshot]; returns whether
     * they were unchanged.
     */
    fun clearNewSessionIfUnchanged(
        snapshot: SessionSettings,
        isNewSessionActive: Boolean,
    ): Boolean = sync.clearNewSessionIfUnchanged(snapshot, isNewSessionActive)
}
