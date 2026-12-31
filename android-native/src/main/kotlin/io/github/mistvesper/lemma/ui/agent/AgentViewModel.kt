package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.core.SessionSettings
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
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job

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
    private val stageState = mutableStateOf<StageState>(StageState.NewSession)
    private val draft =
        ComposerDraft(api, viewModelScope, openSession = { openSession }) { error = it }
    private val models =
        ModelSelection(api, viewModelScope, settings, lastModel = { openSession?.lastModel }) {
            error = failureNotice(it)
        }
    val directories =
        SessionDirectories(api, viewModelScope, savedState, openSession = { openSession }) {
            error = failureNotice(it)
        }
    private val creation =
        SessionCreation(api, draft, directories, stageState, openCreated = ::openCreated) {
            error = failureNotice(it)
        }

    /** The closings of the sessions left here, which reopening one of them waits for. */
    private val closings = mutableMapOf<String, Job>()

    var stage by stageState
        private set

    val openSession: OpenSession?
        get() = (stage as? StageState.Open)?.session

    val input: String
        get() = draft.text

    val providersState: ProvidersState
        get() = models.providersState

    /** Every provider; empty until they are loaded. */
    val providers: List<Provider>
        get() = models.providers

    var error by mutableStateOf<FailureNotice?>(null)
        private set

    /** The model of the next turn; null when no endpoint offers any. */
    val selection: ModelChoice?
        get() = models.current

    /** The tokens the selected model accepts; null while none is selected. */
    val contextWindow: Long?
        get() = selection?.let(providers::modelOf)?.contextWindow

    /** Whether a turn runs, or the session it starts is being created. */
    val turnRunning: Boolean
        get() =
            when (val current = stage) {
                StageState.NewSession -> false
                is StageState.Creating -> true
                is StageState.Open -> current.session.status.run != null
            }

    /** Whether the user can write in the composer and change the open session. */
    val control: ComposerControl
        get() = openSession?.status?.control ?: ComposerControl.ACTIVE

    /**
     * Whether the user can retry, branch, or change directories: the open session takes edits, or
     * none is open and the directories are those of the session to create.
     */
    val canEditSession: Boolean
        get() =
            when (val current = stage) {
                StageState.NewSession -> true
                is StageState.Creating -> false
                is StageState.Open -> current.session.status.edit == EditAvailability.Available
            }

    init {
        val restoredId = savedState.get<String>(KEY_OPEN_SESSION) ?: settings.getOpenSessionId()
        if (restoredId == null) draft.open(null) else restore(restoredId)
    }

    fun loadProviders() {
        models.load()
    }

    /** Loads the providers again after they could not be loaded. */
    fun retryProviders() {
        models.retry()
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
        models.pick(choice)
    }

    /**
     * Sends the input to the open session, or to the one [createSession] returns for the
     * directories picked for it; does nothing while that one is being created.
     */
    fun send(
        createSession: suspend (directories: List<String>, settings: SessionSettings?) -> Session
    ) {
        when (val current = stage) {
            StageState.NewSession ->
                submitInput()?.let { creation.start(viewModelScope, it, createSession) }
            is StageState.Creating -> Unit
            is StageState.Open ->
                submitInput()?.let { submit ->
                    changeInput("")
                    current.session.apply(SurfaceInput.Submit(submit))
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

    /** Stops the running turn, or keeps the session being created from asking its question. */
    fun stop() {
        when (val current = stage) {
            StageState.NewSession -> Unit
            is StageState.Creating -> creation.cancel(current)
            is StageState.Open -> current.session.apply(SurfaceInput.Stop)
        }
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
        val target = selection?.let(providers::turnTargetOf) ?: return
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

    private fun openCreated(created: Session, submit: SubmitInput) {
        val session = open(created.id)
        session.directories = BoundDirectories.Known(created.directories)
        session.apply(SurfaceInput.Submit(submit))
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
        stage = StageState.Open(session)
        draft.open(sessionId)
        session.apply(SurfaceInput.Load)
        return session
    }

    /**
     * Saves the input and empties the stage: the open session closes, which returns its unsent text
     * to its draft, and a session being created goes on in the background.
     */
    private fun leave() {
        draft.flush()
        val left = openSession
        stage = StageState.NewSession
        models.resetPick()
        left?.let { closings[it.id] = it.close() }
    }

    private fun submitInput(): SubmitInput? = providers.submitInputOf(input, selection)
}

/** Whether the engine has no session with the requested ID. */
private val ClientFailure.isSessionNotFound: Boolean
    get() = this is ClientFailure.Answered && v1.reason == FailureReason.SessionNotFound
