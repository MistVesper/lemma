package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.core.SessionSettings
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.surface.ComposerControl
import io.github.mistvesper.lemma.surface.LabelInput
import io.github.mistvesper.lemma.surface.RegenerateInput
import io.github.mistvesper.lemma.surface.RewindInput
import io.github.mistvesper.lemma.surface.SubmitInput
import io.github.mistvesper.lemma.surface.SurfaceInput
import io.github.mistvesper.lemma.ui.components.modelOf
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
    private val models =
        ModelSelection(
            api,
            viewModelScope,
            isOpenSession = { openSession != null },
            storedModel = { storedModel },
            lastModel = { openSession?.lastModel },
        ) {
            error = failureNotice(it)
        }
    val requestSettings =
        SessionRequestController(
            api,
            viewModelScope,
            openSessionId = { openSession?.id },
            providers = { providers },
            selection = { selection },
        ) {
            error = failureNotice(it)
        }
    private val draft =
        ComposerDraft(api, viewModelScope, { openSession }, requestSettings::awaitQueued) {
            error = it
        }
    val directories =
        SessionDirectories(api, viewModelScope, savedState, openSession = { openSession }) {
            error = failureNotice(it)
        }
    private val creation =
        SessionCreation(
            api,
            NewSessionInputs(draft, directories, requestSettings, models),
            stageState,
            ::openCreated,
        ) {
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
        get() = stage.isTurnRunning

    /** Whether the user can write in the composer and change the open session. */
    val control: ComposerControl
        get() = openSession?.status?.control ?: ComposerControl.ACTIVE

    /** Whether the user can retry, branch, or change directories on the active stage. */
    val canEditSession: Boolean
        get() = stage.isEditable

    init {
        val restoredId = savedState.get<String>(KEY_OPEN_SESSION) ?: settings.getOpenSessionId()
        if (restoredId == null) {
            draft.open(null)
            requestSettings.open(null)
        } else {
            restore(restoredId)
        }
    }

    fun loadProviders() = models.load()

    /** Loads the providers again after they could not be loaded. */
    fun retryProviders() = models.retry()

    fun newSession() {
        val leaving = if (openSession != null) models.current else null
        resetToNewSession()
        leaving?.let(models::carry)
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
        requestSettings.forget(sessionId)
        if (openSession?.id == sessionId) {
            models.clearCarried()
            resetToNewSession()
        }
    }

    fun showError(notice: FailureNotice) {
        error = notice
    }

    fun changeInput(value: String) = draft.change(value)

    /** Saves every draft still waiting for its quiet period, such as when the app stops. */
    fun flushDrafts() = draft.flush()

    /** Stores [choice] for the open session, or for the one not created yet. */
    fun selectModel(choice: ModelChoice) {
        requestSettings.setModel(choice)
        models.clearCarried()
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
                submitInput()?.let { (submit, pinned) ->
                    creation.start(viewModelScope, submit, pinned, createSession)
                }
            is StageState.Creating -> Unit
            is StageState.Open ->
                submitInput()?.let { (submit, pinned) ->
                    requestSettings.pinOpenSession(current.session.id, pinned)
                    changeInput("")
                    current.session.apply(SurfaceInput.Submit(submit))
                }
        }
    }

    /** Sends the input into the running turn; does nothing while none runs. */
    fun steer() {
        val session = openSession?.takeIf { it.status.run != null } ?: return
        val (submit, pinned) = submitInput() ?: return
        requestSettings.pinOpenSession(session.id, pinned)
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

    fun takeControl() {
        openSession?.apply(SurfaceInput.TakeControl)
    }

    fun reload() {
        openSession?.apply(SurfaceInput.Load)
    }

    fun regenerate(questionId: String) {
        val session = openSession ?: return
        val prepared = requestSettings.prepareTurn(selection) ?: return
        requestSettings.pinOpenSession(session.id, prepared.pinnedSettings)
        session.apply(SurfaceInput.Regenerate(RegenerateInput(questionId, prepared.target)))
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

    override fun onCleared() = leave()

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
        models.clearCarried()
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
        requestSettings.open(sessionId)
        session.apply(SurfaceInput.Load)
        return session
    }

    private fun resetToNewSession() {
        leave()
        savedState.remove<String>(KEY_OPEN_SESSION)
        settings.setOpenSessionId(null)
        draft.open(null)
        requestSettings.open(null)
    }

    private fun leave() {
        draft.flush()
        val left = openSession
        stage = StageState.NewSession
        left?.let { closings[it.id] = it.close() }
    }

    private val storedModel: ModelChoice?
        get() = requestSettings.currentModel

    private fun submitInput(): Pair<SubmitInput, SessionSettings>? =
        providers.submitInputOf(input, selection, requestSettings.current)
}
