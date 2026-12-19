package io.github.mistvesper.lemma.ui.session

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.gen.lemma.v1.FieldViolation
import io.github.mistvesper.gen.lemma.v1.Session
import io.github.mistvesper.gen.lemma.v1.SessionStatus
import io.github.mistvesper.gen.lemma.v1.TurnOutcome
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.reconnectDelayMillis
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.i18n.fieldText
import io.github.mistvesper.lemma.i18n.otherText
import io.github.mistvesper.lemma.ui.agent.AgentViewModel
import io.github.mistvesper.lemma.ui.agent.SessionTurn
import io.github.mistvesper.lemma.ui.agent.TurnState
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private const val DEFAULT_STATUS_RETRY_MILLIS = 500L

private val INLINE_FIELDS = setOf(FieldViolation.Field.FIELD_SESSION_TITLE)

/** Explicit load state of the session drawer list. */
internal sealed interface SessionListState {
    data object Loading : SessionListState

    data class Error(val notice: FailureNotice) : SessionListState

    data class Ready(val sessions: List<Session>) : SessionListState
}

/**
 * Runs the session list: loads, creates, renames, deletes, and opens sessions in [agent], and
 * tracks background session statuses in real time through `WatchSessionStatuses`.
 */
internal class SessionListViewModel(
    private val api: LemmaApi,
    private val agent: AgentViewModel,
    private val statusRetryDelayMillis: Long = DEFAULT_STATUS_RETRY_MILLIS,
) : ViewModel() {
    private var running by mutableStateOf(emptySet<String>())
    private var finished by mutableStateOf(emptySet<String>())
    private var failed by mutableStateOf(emptySet<String>())

    var state by mutableStateOf<SessionListState>(SessionListState.Loading)
        private set

    /** The session whose title the rename dialog edits; null while no dialog is open. */
    var renaming by mutableStateOf<Session?>(null)
        private set

    /** The violation the last rename reported for the title; null when it reported none. */
    var renameTitleError by mutableStateOf<UiText?>(null)
        private set

    /** What the last rename reported apart from the title. */
    var renameError by mutableStateOf<FailureNotice?>(null)
        private set

    val sessions: List<Session>
        get() =
            when (val current = state) {
                is SessionListState.Ready -> current.sessions
                SessionListState.Loading,
                is SessionListState.Error -> emptyList()
            }

    /** The listed session that is open; null when none is open or the list lacks it. */
    val currentSession: Session?
        get() = agent.openSession?.let { open -> sessions.find { it.id == open.id } }

    init {
        refreshSessions()
        viewModelScope.launch { agent.turns.collect(::track) }
        viewModelScope.launch { watchStatuses() }
    }

    fun refreshSessions() {
        if (state is SessionListState.Error) state = SessionListState.Loading
        viewModelScope.launch {
            try {
                val loaded = api.listSessions()
                state = SessionListState.Ready(loaded)
                running = loaded.filter { it.hasActiveMessageId() }.map { it.id }.toSet()
            } catch (e: ServiceException) {
                val notice = failureNotice(e.failure)
                if (state is SessionListState.Ready) {
                    agent.showError(notice)
                } else {
                    state = SessionListState.Error(notice)
                }
            }
        }
    }

    fun markerOf(session: Session): SessionMarker? =
        when (session.id) {
            in running -> SessionMarker.Running
            in failed -> SessionMarker.Failed
            in finished -> SessionMarker.Finished
            else -> null
        }

    /** Opens [session] in [agent] and clears its finished and failed markers. */
    fun selectSession(session: Session) {
        finished -= session.id
        failed -= session.id
        agent.selectSession(session)
    }

    /** Creates a session and lists it first. */
    suspend fun createSession(): Session =
        api.createSession().also { created ->
            state = SessionListState.Ready(listOf(created) + sessions)
        }

    /** Opens the rename dialog of [session]. */
    fun openRename(session: Session) {
        renaming = session
        renameTitleError = null
        renameError = null
    }

    /** Closes the rename dialog without renaming. */
    fun closeRename() {
        renaming = null
        renameTitleError = null
        renameError = null
    }

    /**
     * Renames the session the dialog edits to the trimmed [title]; the engine checks the title, so
     * a violation keeps the dialog open.
     */
    fun renameSession(title: String) {
        val session = renaming ?: return
        viewModelScope.launch {
            try {
                val renamed = api.renameSession(session.id, title.trim())
                updateReady { list -> list.map { if (it.id == renamed.id) renamed else it } }
                closeRename()
            } catch (e: ServiceException) {
                val failure = e.failure
                renameTitleError = fieldText(failure, FieldViolation.Field.FIELD_SESSION_TITLE)
                renameError =
                    otherText(failure, INLINE_FIELDS)?.let { FailureNotice(it, failure.detail) }
            }
        }
    }

    /** Deletes [session], and closes it when it is open. */
    fun deleteSession(session: Session) {
        viewModelScope.launch {
            try {
                api.deleteSession(session.id)
                updateReady { list -> list.filter { it.id != session.id } }
                running -= session.id
                finished -= session.id
                failed -= session.id
                agent.closeSession(session.id)
            } catch (e: ServiceException) {
                agent.showError(failureNotice(e.failure))
            }
        }
    }

    private suspend fun watchStatuses() {
        var failures = 0
        while (true) {
            try {
                api.watchSessionStatuses().collect { batch ->
                    failures = 0
                    applyStatuses(batch.changedList)
                }
                return
            } catch (_: ServiceException) {
                failures++
                delay(reconnectDelayMillis(statusRetryDelayMillis, failures))
            }
        }
    }

    private fun applyStatuses(changed: List<SessionStatus>) {
        if (changed.isEmpty()) return
        val byId = changed.associateBy { it.sessionId }
        updateReady { list ->
            list.map { session ->
                val status = byId[session.id] ?: return@map session
                session.copy {
                    if (status.hasActiveMessageId()) {
                        activeMessageId = status.activeMessageId
                    } else {
                        clearActiveMessageId()
                    }
                    if (status.hasUpdatedAt()) updatedAt = status.updatedAt
                }
            }
        }
        for (status in changed) {
            val id = status.sessionId
            if (status.hasActiveMessageId()) {
                running += id
                finished -= id
                failed -= id
            } else {
                running -= id
                applyOutcomeMarker(id, status)
            }
        }
    }

    private fun applyOutcomeMarker(id: String, status: SessionStatus) {
        if (!status.hasLastOutcome()) return
        val kind: TurnOutcome.KindCase = status.lastOutcome.kindCase
        when (kind) {
            TurnOutcome.KindCase.DONE -> {
                failed -= id
                if (agent.openSession?.id != id) finished += id
            }
            TurnOutcome.KindCase.ERROR -> {
                failed += id
                finished -= id
            }
            TurnOutcome.KindCase.ABORTED,
            TurnOutcome.KindCase.KIND_NOT_SET -> Unit
        }
    }

    private fun track(turn: SessionTurn) {
        val id = turn.sessionId
        running = if (turn.state == TurnState.Running) running + id else running - id
        when (turn.state) {
            TurnState.Running -> {
                finished -= id
                failed -= id
            }
            TurnState.Done -> {
                failed -= id
                if (agent.openSession?.id != id) finished += id
            }
            TurnState.Failed -> {
                failed += id
                finished -= id
            }
            TurnState.Aborted -> Unit
        }
    }

    private fun updateReady(transform: (List<Session>) -> List<Session>) {
        val current = state
        if (current !is SessionListState.Ready) return
        state = SessionListState.Ready(transform(current.sessions))
    }
}
