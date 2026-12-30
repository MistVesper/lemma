package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.ProviderEndpoint
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.core.TurnParams
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.surface.ClientFailure
import io.github.mistvesper.lemma.surface.ComposerControl
import io.github.mistvesper.lemma.surface.EditAvailability
import io.github.mistvesper.lemma.surface.LabelInput
import io.github.mistvesper.lemma.surface.ModelChoice
import io.github.mistvesper.lemma.surface.RegenerateInput
import io.github.mistvesper.lemma.surface.RewindInput
import io.github.mistvesper.lemma.surface.SubmitInput
import io.github.mistvesper.lemma.surface.SurfaceInput
import io.github.mistvesper.lemma.surface.TurnTarget
import io.github.mistvesper.lemma.uniffi.pickModel
import io.github.mistvesper.lemma.uniffi.webSearchModeFor
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

private const val KEY_OPEN_SESSION = "open_session"

/**
 * Runs the open session and its selected model, persisting session identity across process death
 * via [savedState], across app launches via [settings], and each session's composer draft in the
 * engine.
 */
@Suppress("InjectDispatcher")
internal class AgentViewModel(
    private val api: LemmaApi,
    private val settings: SettingsRepository,
    private val savedState: SavedStateHandle,
    defaultDispatcher: CoroutineDispatcher = Dispatchers.Default,
) : ViewModel() {
    private val surfaceLane = defaultDispatcher.limitedParallelism(1)
    private var startingTurn by mutableStateOf(false)
    private val draft =
        ComposerDraft(api, viewModelScope, openSession = { openSession }) { error = it }
    val directories =
        SessionDirectories(api, viewModelScope, savedState, openSession = { openSession }) {
            error = failureNotice(it)
        }

    /** The closings of the sessions left here, which reopening one of them waits for. */
    private val closings = mutableMapOf<String, Job>()

    /** The model picked for the open session, until another one opens. */
    private var picked by mutableStateOf<ModelChoice?>(null)

    var openSession by mutableStateOf<OpenSession?>(null)
        private set

    val input: String
        get() = draft.text

    /** Every provider; null until they are read. */
    var providers by mutableStateOf<List<Provider>?>(null)
        private set

    var error by mutableStateOf<FailureNotice?>(null)
        private set

    /**
     * The model of the next turn: the picked one, else that of the latest reply, else the saved
     * one, else the first one offered; null when no endpoint offers any.
     */
    val selection: ModelChoice? by derivedStateOf {
        pickModel(providers.orEmpty(), picked ?: openSession?.lastModel, settings.getModelChoice())
    }

    /** The tokens the selected model accepts; null while none is selected. */
    val contextWindow: Long?
        get() = selectedModel()?.second?.contextWindow

    val turnRunning: Boolean
        get() = startingTurn || openSession?.status?.run != null

    /** Whether the user can write in the composer and change the open session. */
    val control: ComposerControl
        get() = openSession?.status?.control ?: ComposerControl.ACTIVE

    /**
     * Whether the user can retry, branch, or change directories: the open session takes edits, or
     * none is open and the directories are those of the session to create.
     */
    val canEditSession: Boolean
        get() {
            val edit = openSession?.status?.edit ?: EditAvailability.Available
            return !startingTurn && edit == EditAvailability.Available
        }

    init {
        val restoredId = savedState.get<String>(KEY_OPEN_SESSION) ?: settings.getOpenSessionId()
        if (restoredId == null) draft.open(null) else restore(restoredId)
    }

    fun loadProviders() {
        viewModelScope.launch {
            try {
                providers = api.listProviders().providers
            } catch (e: ServiceException) {
                error = failureNotice(e.failure)
            }
        }
    }

    fun newSession() {
        leave()
        savedState.remove<String>(KEY_OPEN_SESSION)
        settings.setOpenSessionId(null)
        draft.open(null)
    }

    fun selectSession(session: Session) {
        if (session.id == openSession?.id) return
        open(session.id).directories = BoundDirectories.Known(session.directories)
    }

    /** Passes the new row of the open session on when [rows] of the session list hold one. */
    fun followListed(rows: List<Session>) {
        val session = openSession ?: return
        rows.find { it.id == session.id }?.let(session::follow)
    }

    /** Leaves the deleted session [sessionId] when it is open, and drops its draft. */
    fun closeSession(sessionId: String) {
        draft.forget(sessionId)
        if (openSession?.id == sessionId) newSession()
    }

    fun showError(notice: FailureNotice) {
        error = notice
    }

    fun changeInput(value: String) {
        draft.change(value)
    }

    /** Saves every draft still waiting for its quiet period, such as when the app stops. */
    fun flushDrafts() {
        draft.flush()
    }

    fun selectModel(choice: ModelChoice) {
        settings.setModelChoice(choice)
        picked = choice
    }

    /**
     * Sends the input to the open session, or to the one [createSession] returns for the
     * directories picked for it.
     */
    fun send(createSession: suspend (directories: List<String>) -> Session) {
        if (startingTurn) return
        val submit = submitInput() ?: return
        openSession?.let { session ->
            changeInput("")
            session.apply(SurfaceInput.Submit(submit))
            return
        }
        startingTurn = true
        viewModelScope.launch {
            try {
                val pickedDirectories = directories.ofNewSession
                val created = createSession(pickedDirectories)
                directories.resetNewSessionIfUnchanged(pickedDirectories)
                changeInput("")
                val session = open(created.id)
                session.directories = BoundDirectories.Known(created.directories)
                session.apply(SurfaceInput.Submit(submit))
            } catch (e: ServiceException) {
                error = failureNotice(e.failure)
            } finally {
                startingTurn = false
            }
        }
    }

    /** Sends the input into the running turn; does nothing while none runs. */
    fun steer() {
        val session = openSession?.takeIf { it.status.run != null } ?: return
        val submit = submitInput() ?: return
        changeInput("")
        session.apply(SurfaceInput.Steer(submit))
    }

    fun stop() {
        openSession?.apply(SurfaceInput.Stop)
    }

    /** Asks for control of the open session, in which another client may be writing. */
    fun takeControl() {
        openSession?.apply(SurfaceInput.TakeControl)
    }

    /** Loads the open session again after its messages could not be loaded. */
    fun reload() {
        openSession?.apply(SurfaceInput.Load)
    }

    fun regenerate(questionId: String) {
        val target = turnTarget() ?: return
        openSession?.apply(SurfaceInput.Regenerate(RegenerateInput(questionId, target)))
    }

    fun switchLeaf(messageId: String) {
        openSession?.apply(SurfaceInput.SelectLeaf(messageId))
    }

    fun rewind(questionId: String) {
        openSession?.apply(SurfaceInput.Rewind(RewindInput(questionId, input)))
    }

    fun cancelRewind() {
        openSession?.apply(SurfaceInput.CancelRewind)
    }

    fun labelMessage(messageId: String, label: String) {
        openSession?.apply(SurfaceInput.SetLabel(LabelInput(messageId, label)))
    }

    fun dismissError() {
        error = null
    }

    override fun onCleared() {
        leave()
    }

    /** Opens the session [sessionId] of an earlier launch, or a new one when it is gone. */
    private fun restore(sessionId: String) {
        open(sessionId).onLoadFailed = { if (it.isSessionNotFound) closeSession(sessionId) }
    }

    private fun open(sessionId: String): OpenSession {
        leave()
        savedState[KEY_OPEN_SESSION] = sessionId
        settings.setOpenSessionId(sessionId)
        val session =
            OpenSession(
                id = sessionId,
                api = api,
                parent = viewModelScope,
                lane = surfaceLane,
                host = draft,
                after = closings.remove(sessionId),
            )
        openSession = session
        draft.open(sessionId)
        session.apply(SurfaceInput.Load)
        return session
    }

    /** Saves the input and closes the open session, which returns its unsent text to its draft. */
    private fun leave() {
        draft.flush()
        val left = openSession
        openSession = null
        picked = null
        left?.let { closings[it.id] = it.close() }
    }

    /** The trimmed input with what its turn runs on; null while it is blank or without a model. */
    private fun submitInput(): SubmitInput? {
        val text = input.trim().ifEmpty { null } ?: return null
        return turnTarget()?.let { SubmitInput(text, it) }
    }

    private fun turnTarget(): TurnTarget? {
        val (endpoint, model) = selectedModel() ?: return null
        return TurnTarget(
            choice = ModelChoice(endpoint.id, model.id),
            webSearchMode =
                webSearchModeFor(null, endpoint.apiFormat, model.capabilities, model.params),
            params = TurnParams.ModelDefaults,
        )
    }

    /** The endpoint and the model [selection] names, which it always picks from [providers]. */
    private fun selectedModel(): Pair<ProviderEndpoint, Model>? {
        val choice = selection ?: return null
        val endpoint =
            providers.orEmpty().flatMap { it.endpoints }.first { it.id == choice.endpointId }
        return endpoint to endpoint.models.first { it.id == choice.model }
    }
}

/** Whether the engine has no session with the requested ID. */
private val ClientFailure.isSessionNotFound: Boolean
    get() = this is ClientFailure.Answered && v1.reason == FailureReason.SessionNotFound
