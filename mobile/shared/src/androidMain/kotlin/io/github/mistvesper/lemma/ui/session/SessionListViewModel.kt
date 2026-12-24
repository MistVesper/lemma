package io.github.mistvesper.lemma.ui.session

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.core.SessionStatus
import io.github.mistvesper.lemma.core.TurnOutcome
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.i18n.fieldText
import io.github.mistvesper.lemma.i18n.otherNotice
import io.github.mistvesper.lemma.ui.agent.AgentViewModel
import io.github.mistvesper.lemma.uniffi.reconnectDelayMs
import io.github.mistvesper.lemma.uniffi.statusUpdateApplies
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private val INLINE_FIELDS = setOf(Field.SessionTitle)

/** Explicit load state of the session drawer list. */
internal sealed interface SessionListState {
    data object Loading : SessionListState

    data class Error(val notice: FailureNotice) : SessionListState

    data class Ready(val sessions: List<Session>) : SessionListState
}

/**
 * Runs the session list: loads, creates, renames, deletes, and opens sessions in [agent]. The
 * loaded list is the baseline of the session markers, which only the engine's status stream
 * changes.
 */
internal class SessionListViewModel(
    private val api: LemmaApi,
    private val agent: AgentViewModel,
) : ViewModel() {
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
        viewModelScope.launch {
            loadSessions()
            watchStatuses()
        }
    }

    fun refreshSessions() {
        if (state is SessionListState.Error) state = SessionListState.Loading
        viewModelScope.launch { loadSessions() }
    }

    fun markerOf(session: Session): SessionMarker? =
        when {
            session.activeMessageId != null -> SessionMarker.Running
            session.id in failed -> SessionMarker.Failed
            session.id in finished -> SessionMarker.Finished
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
                renameTitleError = fieldText(e.failure, Field.SessionTitle)
                renameError = otherNotice(e.failure, INLINE_FIELDS)
            }
        }
    }

    /** Deletes [session], and closes it when it is open. */
    fun deleteSession(session: Session) {
        viewModelScope.launch {
            try {
                api.deleteSession(session.id)
                updateReady { list -> list.filter { it.id != session.id } }
                finished -= session.id
                failed -= session.id
                agent.closeSession(session.id)
            } catch (e: ServiceException) {
                agent.showError(failureNotice(e.failure))
            }
        }
    }

    private suspend fun loadSessions() {
        try {
            state = SessionListState.Ready(api.listSessions())
        } catch (e: ServiceException) {
            val notice = failureNotice(e.failure)
            if (state is SessionListState.Ready) {
                agent.showError(notice)
            } else {
                state = SessionListState.Error(notice)
            }
        }
    }

    /**
     * Follows the status stream and reconnects whenever it ends. The first batch after a reconnect
     * repeats the latest status of every session, so only the statuses newer than the list apply.
     */
    private suspend fun watchStatuses() {
        var failures = 0
        var connected = false
        while (true) {
            var repeats = connected
            try {
                api.watchSessionStatuses().collect { batch ->
                    applyStatuses(if (repeats) batch.filter(::isNew) else batch)
                    failures = 0
                    connected = true
                    repeats = false
                }
            } catch (_: ServiceException) {}
            failures++
            delay(reconnectDelayMs(failures))
        }
    }

    private fun isNew(status: SessionStatus): Boolean {
        val listed = sessions.find { it.id == status.sessionId }
        return statusUpdateApplies(listed?.updatedAt, status)
    }

    private fun applyStatuses(changed: List<SessionStatus>) {
        if (changed.isEmpty()) return
        val byId = changed.associateBy { it.sessionId }
        updateReady { list ->
            list.map { session ->
                val status = byId[session.id] ?: return@map session
                session.copy(activeMessageId = status.activeMessageId, updatedAt = status.updatedAt)
            }
        }
        changed.forEach(::applyOutcome)
    }

    private fun applyOutcome(status: SessionStatus) {
        val id = status.sessionId
        if (status.activeMessageId != null) {
            finished -= id
            failed -= id
            return
        }
        when (status.lastOutcome) {
            TurnOutcome.Done -> {
                failed -= id
                if (agent.openSession?.id != id) finished += id
            }
            is TurnOutcome.Error -> {
                failed += id
                finished -= id
            }
            TurnOutcome.Aborted,
            null -> Unit
        }
    }

    private fun updateReady(transform: (List<Session>) -> List<Session>) {
        val current = state
        if (current !is SessionListState.Ready) return
        state = SessionListState.Ready(transform(current.sessions))
    }
}
