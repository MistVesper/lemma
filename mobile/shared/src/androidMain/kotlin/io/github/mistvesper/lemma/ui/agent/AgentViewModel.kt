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
import io.github.mistvesper.lemma.client.detail
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.core.TurnParams
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.i18n.failureText
import io.github.mistvesper.lemma.surface.ClientFailure
import io.github.mistvesper.lemma.surface.ComposerControl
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
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.session_draft_save_failed

private const val KEY_OPEN_SESSION = "open_session"

/**
 * Runs the open session and its selected model, persisting session identity across process death
 * via [savedState] and each session's composer draft in the engine.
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
    private val drafts =
        DraftSync(
            api,
            viewModelScope,
            onLoadFailed = { error = failureNotice(it) },
            onSaveFailed = { error = draftSaveNotice(it) },
        )
    private val host =
        object : SessionHost {
            override fun replaceDraft(sessionId: String, text: String) {
                if (openSession?.id != sessionId) {
                    drafts.change(sessionId, text)
                    drafts.flush()
                } else if (control == ComposerControl.ACTIVE) {
                    changeInput(text)
                } else {
                    drafts.adopt(sessionId, text)
                    input = text
                }
            }

            override fun restoreDraft(sessionId: String, text: String) {
                val isOpen = openSession?.id == sessionId
                val typed = if (isOpen) input else drafts.textOf(sessionId)
                if (typed.isNotEmpty()) return
                if (isOpen && control != ComposerControl.ACTIVE) {
                    input = text
                } else {
                    replaceDraft(sessionId, text)
                }
            }

            override fun dropUnsavedDraft(sessionId: String) {
                drafts.cancel(sessionId)
            }

            override suspend fun awaitSavedDraft(sessionId: String) {
                drafts.awaitQueued(sessionId)
            }

            override fun notify(failure: ClientFailure) {
                error = failureNotice(failure)
            }
        }

    /** The closings of the sessions left here, which reopening one of them waits for. */
    private val closings = mutableMapOf<String, Job>()

    /** The model picked for the open session, until another one opens. */
    private var picked by mutableStateOf<ModelChoice?>(null)

    var openSession by mutableStateOf<OpenSession?>(null)
        private set

    var input by mutableStateOf("")
        private set

    var providers by mutableStateOf<List<Provider>>(emptyList())
        private set

    var error by mutableStateOf<FailureNotice?>(null)
        private set

    /**
     * The model of the next turn: the picked one, else that of the latest reply, else the saved
     * one, else the first one offered; null when no provider offers any.
     */
    val selection: ModelChoice? by derivedStateOf {
        pickModel(providers, picked ?: openSession?.lastModel, settings.getModelChoice())
    }

    val turnRunning: Boolean
        get() = startingTurn || openSession?.status?.run != null

    /** Whether the user can write in the composer and change the open session. */
    val control: ComposerControl
        get() = openSession?.status?.control ?: ComposerControl.ACTIVE

    /** Whether the user can ask a question again or move to another branch. */
    val canBranch: Boolean
        get() = !turnRunning && control == ComposerControl.ACTIVE

    init {
        val restored = savedState.get<String>(KEY_OPEN_SESSION)
        if (restored == null) openDraft(null) else open(restored)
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
        openDraft(null)
    }

    fun selectSession(session: Session) {
        if (session.id != openSession?.id) open(session.id)
    }

    /** Passes the new row of the open session on when [rows] of the session list hold one. */
    fun followListed(rows: List<Session>) {
        val session = openSession ?: return
        rows.find { it.id == session.id }?.let { session.apply(SurfaceInput.Listed(it)) }
    }

    /** Leaves the deleted session [sessionId] when it is open, and drops its draft. */
    fun closeSession(sessionId: String) {
        drafts.forget(sessionId)
        if (openSession?.id == sessionId) newSession()
    }

    fun showError(notice: FailureNotice) {
        error = notice
    }

    fun changeInput(value: String) {
        input = value
        drafts.change(openSession?.id, value)
    }

    /** Saves every draft still waiting for its quiet period, such as when the app stops. */
    fun flushDrafts() {
        drafts.flush()
    }

    fun selectModel(choice: ModelChoice) {
        settings.setModelChoice(choice)
        picked = choice
    }

    /** Sends the input to the open session, or to the one [createSession] returns. */
    fun send(createSession: suspend () -> Session) {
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
                val session = createSession()
                changeInput("")
                open(session.id).apply(SurfaceInput.Submit(submit))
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
        openSession?.apply(SurfaceInput.Regenerate(RegenerateInput(questionId, turnTarget())))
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

    private fun open(sessionId: String): OpenSession {
        leave()
        savedState[KEY_OPEN_SESSION] = sessionId
        val session =
            OpenSession(
                id = sessionId,
                api = api,
                parent = viewModelScope,
                lane = surfaceLane,
                host = host,
                after = closings.remove(sessionId),
            )
        openSession = session
        openDraft(sessionId)
        session.apply(SurfaceInput.Load)
        return session
    }

    /** Saves the input and closes the open session, which returns its unsent text to its draft. */
    private fun leave() {
        drafts.flush()
        val left = openSession
        openSession = null
        picked = null
        left?.let { closings[it.id] = it.close() }
    }

    /**
     * Clears the input and shows the stored draft of [sessionId] once it loads; [DraftSync] drops
     * the read when the input changes or another session opens first.
     */
    private fun openDraft(sessionId: String?) {
        input = ""
        drafts.open(sessionId) { input = it }
    }

    /** The trimmed input with what its turn runs on; null while it is blank or without a model. */
    private fun submitInput(): SubmitInput? {
        val text = input.trim().ifEmpty { null } ?: return null
        return turnTarget()?.let { SubmitInput(text, it) }
    }

    private fun turnTarget(): TurnTarget? {
        val choice = selection ?: return null
        val provider = providers.first { it.id == choice.providerId }
        val model = provider.models.first { it.id == choice.model }
        return TurnTarget(
            choice = choice,
            webSearchMode =
                webSearchModeFor(null, provider.apiFormat, model.capabilities, model.params),
            params = TurnParams.ModelDefaults,
        )
    }
}

private fun draftSaveNotice(failure: ClientFailure): FailureNotice =
    FailureNotice(
        UiText.Resource(Res.string.session_draft_save_failed, listOf(failureText(failure))),
        failure.detail,
    )
