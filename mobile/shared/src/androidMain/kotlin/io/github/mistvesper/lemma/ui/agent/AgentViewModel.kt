package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.gen.lemma.v1.InputDelivery
import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.gen.lemma.v1.Provider
import io.github.mistvesper.gen.lemma.v1.Session
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.data.ModelSelection
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.i18n.failureText
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.asSharedFlow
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
    private val defaultDispatcher: CoroutineDispatcher = Dispatchers.Default,
    private val resumeBackoffMillis: Long = DEFAULT_RESUME_BACKOFF_MILLIS,
    private val commitIntervalMillis: Long = STREAM_COMMIT_INTERVAL_MS,
) : ViewModel() {
    private var startingTurn by mutableStateOf(false)
    private var providersLoaded = false
    private var pendingSessionPath: List<Message>? = null
    private val drafts =
        DraftSync(
            api,
            viewModelScope,
            onLoadFailed = { error = failureNotice(it) },
            onSaveFailed = {
                error =
                    FailureNotice(
                        UiText.Resource(
                            Res.string.session_draft_save_failed,
                            listOf(failureText(it)),
                        ),
                        it.detail,
                    )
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

    var error by mutableStateOf<FailureNotice?>(null)
        private set

    /** The entries along the active path: the closed turns, then the running one. */
    val entries: List<MessageEntry>
        get() = conversation?.entries.orEmpty()

    /** The messages along the active path, oldest first. */
    val path: List<Message>
        get() = conversation?.path.orEmpty()

    /** The run the open session watches, or null while none runs. */
    val live: LiveState?
        get() = openSession?.live

    val turnRunning: Boolean
        get() = startingTurn || openSession?.turnRunning == true

    /** The steps of the running turn's reply. */
    val liveSteps: List<TurnStep>
        get() = conversation?.liveReply?.steps.orEmpty()

    /** When the running turn's question was sent, in epoch milliseconds, or null when unknown. */
    val turnStartedAt: Long?
        get() = conversation?.startedAt

    /** The failed reply that ended the last closed turn, or null while a turn runs. */
    val turnFailure: TurnFailure?
        get() = openSession?.takeIf { !turnRunning }?.turnFailure()

    val rewinding: Boolean
        get() = openSession?.rewinding == true

    private val conversation: Conversation?
        get() = openSession?.conversation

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
                error = failureNotice(e.failure)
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

    fun selectModel(selection: ModelSelection) {
        this.selection = selection
        settings.setModelSelection(selection)
    }

    fun send(createSession: suspend () -> Session) {
        val text = input.trim()
        if (text.isEmpty() || startingTurn) return
        openSession?.let { session ->
            clearInput(session.id)
            if (session.turnRunning) {
                session.enqueue(text, selection, InputDelivery.INPUT_DELIVERY_FOLLOW_UP)
            } else {
                session.send(text, selection, null)
            }
            return
        }
        startingTurn = true
        viewModelScope.launch {
            try {
                val session = createSession()
                clearInput(null)
                show(session.id).send(text, selection, null)
            } catch (e: ServiceException) {
                error = failureNotice(e.failure)
            } finally {
                startingTurn = false
            }
        }
    }

    fun steer() {
        val session = openSession?.takeIf { it.turnRunning } ?: return
        val text = input.trim()
        if (text.isEmpty()) return
        clearInput(session.id)
        session.enqueue(text, selection, InputDelivery.INPUT_DELIVERY_STEER)
    }

    fun stop() {
        openSession?.stop()
    }

    fun regenerate(messageId: String) {
        if (turnRunning) return
        openSession?.regenerate(messageId, selection)
    }

    fun retry() {
        turnFailure?.let { regenerate(it.messageId) }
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
