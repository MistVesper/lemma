package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.gen.lemma.v1.InputDelivery
import io.github.mistvesper.gen.lemma.v1.Provider
import io.github.mistvesper.gen.lemma.v1.Session
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.data.ModelSelection
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.errorText
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.launch
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.errors_model_required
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
    private val defaultDispatcher: CoroutineDispatcher = Dispatchers.Default,
    private val resumeBackoffMillis: Long = DEFAULT_RESUME_BACKOFF_MILLIS,
    private val commitIntervalMillis: Long = STREAM_COMMIT_INTERVAL_MS,
) : ViewModel() {
    private var startingTurn by mutableStateOf(false)
    private var providersLoaded = false
    private var pendingSessionPath: List<UiMessage>? = null
    private val drafts =
        DraftSync(
            api,
            viewModelScope,
            onLoadFailed = { error = errorText(it) },
            onSaveFailed = {
                error = UiText.Resource(Res.string.session_draft_save_failed, listOf(errorText(it)))
            },
        )
    private val _turns = MutableSharedFlow<SessionTurn>(extraBufferCapacity = Channel.UNLIMITED)

    val turns: SharedFlow<SessionTurn> = _turns.asSharedFlow()

    var openSession by mutableStateOf<OpenSession?>(null)
        private set

    var input by mutableStateOf("")
        private set

    var providers by mutableStateOf<List<Provider>>(emptyList())
        private set

    var selection by mutableStateOf<ModelSelection?>(null)
        private set

    var error by mutableStateOf<UiText?>(null)
        private set

    val entries: List<MessageEntry>
        get() = openSession?.entries.orEmpty()

    val messages: List<UiMessage>
        get() = openSession?.messages.orEmpty()

    val turnRunning: Boolean
        get() = startingTurn || openSession?.turnRunning == true

    val turnStartedAt: Long?
        get() = (openSession?.executionState as? TurnExecutionState.Running)?.startedAt

    val reconnecting: Boolean
        get() = (openSession?.executionState as? TurnExecutionState.Running)?.reconnecting == true

    val queuedCount: Int
        get() = (openSession?.executionState as? TurnExecutionState.Running)?.queuedCount ?: 0

    val turnFailure: UiMessage?
        get() = messages.lastOrNull()?.takeIf { !turnRunning && it.status == UiMessageStatus.Error }

    val rewinding: Boolean
        get() = openSession?.rewinding == true

    init {
        val restored = savedState.get<String>(KEY_OPEN_SESSION)
        if (restored == null) loadDraft(null) else open(restored)
    }

    /** Lazily computes the message tree of the open session; null when no session is open. */
    fun buildSessionTree(): SessionTree? = openSession?.buildTree()

    /** Reloads providers while preserving an open session's last-used model selection. */
    fun loadProviders() {
        viewModelScope.launch {
            try {
                val loaded = api.listProviders().providersList
                providers = loaded
                providersLoaded = true
                val pending = pendingSessionPath
                pendingSessionPath = null
                selection =
                    pending?.let { lastUsedSelection(it, loaded) }
                        ?: selection?.takeIf { it.isOffered(loaded) }
                        ?: defaultSelection(loaded, settings.getModelSelection())
            } catch (e: ServiceException) {
                error = errorText(e.failure)
            }
        }
    }

    fun newSession() {
        close()
        selection = defaultSelection(providers, settings.getModelSelection())
    }

    fun selectSession(session: Session) {
        if (session.id != openSession?.id) open(session.id)
    }

    fun closeSession(sessionId: String) {
        drafts.change(sessionId, "")
        if (openSession?.id == sessionId) close()
    }

    fun showError(error: UiText) {
        this.error = error
    }

    fun changeInput(value: String) {
        input = value
        drafts.change(openSession?.id, value)
    }

    /** Saves every draft still waiting for its quiet period, such as when the app stops. */
    fun flushDrafts() {
        drafts.flush()
    }

    fun selectModel(selection: ModelSelection) {
        this.selection = selection
        settings.setModelSelection(selection)
    }

    fun send(createSession: suspend () -> Session) {
        val text = input.trim()
        if (text.isEmpty() || startingTurn) return
        val model =
            selection
                ?: run {
                    error = UiText.Resource(Res.string.errors_model_required)
                    return
                }
        openSession?.let { session ->
            clearInput(session.id)
            if (session.turnRunning) {
                session.enqueue(text, model, InputDelivery.INPUT_DELIVERY_FOLLOW_UP)
            } else {
                session.send(text, model)
            }
            return
        }
        startingTurn = true
        viewModelScope.launch {
            try {
                val session = createSession()
                clearInput(null)
                show(session.id).send(text, model)
            } catch (e: ServiceException) {
                error = errorText(e.failure)
            } finally {
                startingTurn = false
            }
        }
    }

    fun steer() {
        val session = openSession?.takeIf { it.turnRunning } ?: return
        val text = input.trim()
        if (text.isEmpty()) return
        val model =
            selection
                ?: run {
                    error = UiText.Resource(Res.string.errors_model_required)
                    return
                }
        clearInput(session.id)
        session.enqueue(text, model, InputDelivery.INPUT_DELIVERY_STEER)
    }

    fun stop() {
        openSession?.stop()
    }

    fun regenerate(messageId: String) {
        val session = openSession ?: return
        if (turnRunning) return
        val model = selection ?: return
        val question =
            session.messages
                .takeWhile { it.id != messageId }
                .lastOrNull { it.role == MessageRole.User } ?: return
        session.send(question.content, model, parentId = question.parentId.orEmpty())
    }

    fun retry() {
        turnFailure?.let { regenerate(it.id) }
    }

    fun switchLeaf(messageId: String) {
        if (!turnRunning) openSession?.switchLeaf(messageId)
    }

    fun rewind(questionId: String) {
        if (turnRunning) return
        openSession?.rewind(questionId, input)?.let(::changeInput)
    }

    fun cancelRewind() {
        openSession?.cancelRewind()?.let(::changeInput)
    }

    fun labelMessage(messageId: String, label: String) {
        openSession?.label(messageId, label.trim())
    }

    fun dismissError() {
        error = null
    }

    private fun open(sessionId: String) {
        pendingSessionPath = null
        show(sessionId).load { newestFirst ->
            if (providersLoaded) {
                selection =
                    lastUsedSelection(newestFirst, providers)
                        ?: defaultSelection(providers, settings.getModelSelection())
            } else {
                pendingSessionPath = newestFirst
            }
        }
    }

    private fun show(sessionId: String): OpenSession {
        cancelRewind()
        openSession?.close()
        savedState[KEY_OPEN_SESSION] = sessionId
        loadDraft(sessionId)
        return OpenSession(
                id = sessionId,
                api = api,
                parent = viewModelScope,
                defaultDispatcher = defaultDispatcher,
                onTurn = { _turns.tryEmit(SessionTurn(sessionId, it)) },
                onError = { error = it },
                resumeBackoffMillis = resumeBackoffMillis,
                commitIntervalMillis = commitIntervalMillis,
            )
            .also { openSession = it }
    }

    private fun close() {
        cancelRewind()
        openSession?.close()
        openSession = null
        pendingSessionPath = null
        savedState.remove<String>(KEY_OPEN_SESSION)
        loadDraft(null)
    }

    /**
     * Clears the input and shows the stored draft of [sessionId] once it loads; [DraftSync] drops
     * the read when the input changes or another session opens first.
     */
    private fun loadDraft(sessionId: String?) {
        input = ""
        drafts.open(sessionId) { input = it }
    }

    private fun clearInput(sessionId: String?) {
        input = ""
        drafts.change(sessionId, "")
    }
}
