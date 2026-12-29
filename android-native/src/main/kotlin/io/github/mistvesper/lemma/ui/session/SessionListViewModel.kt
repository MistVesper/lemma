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
import io.github.mistvesper.lemma.core.SessionControl
import io.github.mistvesper.lemma.core.SessionListFrame
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.i18n.fieldText
import io.github.mistvesper.lemma.i18n.otherNotice
import io.github.mistvesper.lemma.surface.ListedSession
import io.github.mistvesper.lemma.uniffi.SessionList
import io.github.mistvesper.lemma.uniffi.reconnectDelayMs
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private val INLINE_FIELDS = setOf(Field.SessionTitle)

/** Callbacks connecting the session list to the active session stage. */
internal interface SessionAgentActions {
    fun openSessionId(): String?

    fun selectSession(session: Session)

    fun followListed(sessions: List<Session>)

    fun closeSession(sessionId: String)

    fun showError(notice: FailureNotice)
}

/** Explicit load state of the session drawer list. */
internal sealed interface SessionListState {
    data object Loading : SessionListState

    data class Error(val notice: FailureNotice) : SessionListState

    /** The listed [sessions], most recently updated first. */
    data class Ready(val sessions: List<ListedSession>) : SessionListState
}

/**
 * Runs the session list, which the engine's `WatchSessions` stream keeps up to date: creates,
 * renames, deletes, and opens sessions through [agent], and notifies [agent] about each new row of
 * the open one.
 */
internal class SessionListViewModel(
    private val api: LemmaApi,
    private val agent: SessionAgentActions,
) : ViewModel() {
    private val list = SessionList()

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

    val sessions: List<ListedSession>
        get() =
            when (val current = state) {
                is SessionListState.Ready -> current.sessions
                SessionListState.Loading,
                is SessionListState.Error -> emptyList()
            }

    /** The listed session that is open; null when none is open or the list lacks it. */
    val currentSession: Session?
        get() = agent.openSessionId()?.let(::listed)

    private var watching = viewModelScope.launch { watchSessions() }

    /** Lists the sessions again at once after they could not be listed. */
    fun retry() {
        if (state !is SessionListState.Error) return
        state = SessionListState.Loading
        watching.cancel()
        watching = viewModelScope.launch { watchSessions() }
    }

    /** Opens [session] in [agent] and clears its finished or failed marker. */
    fun selectSession(session: Session) {
        agent.selectSession(session)
        state = SessionListState.Ready(list.select(session.id))
        agent.followListed(listOf(session))
    }

    suspend fun createSession(directories: List<String>): Session = api.createSession(directories)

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
     * Renames the session the dialog edits to the trimmed [title], leaving it free if no client
     * controls it; the engine checks the title, so a violation keeps the dialog open.
     */
    fun renameSession(title: String) {
        val session = renaming ?: return
        viewModelScope.launch {
            val wasFree = listed(session.id)?.control == SessionControl.FREE
            try {
                api.renameSession(session.id, title.trim())
                if (wasFree) api.releaseControl(session.id)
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
                agent.closeSession(session.id)
            } catch (e: ServiceException) {
                agent.showError(failureNotice(e.failure))
            }
        }
    }

    override fun onCleared() {
        list.close()
    }

    /** Follows the session list and reconnects whenever the stream ends. */
    private suspend fun watchSessions() {
        var failures = 0
        while (true) {
            try {
                api.watchSessions().collect { frame ->
                    failures = 0
                    show(frame)
                }
            } catch (e: ServiceException) {
                if (state !is SessionListState.Ready) {
                    state = SessionListState.Error(failureNotice(e.failure))
                }
            }
            failures++
            delay(reconnectDelayMs(failures))
        }
    }

    private fun show(frame: SessionListFrame) {
        list.select(agent.openSessionId())
        state = SessionListState.Ready(list.apply(frame))
        agent.followListed(frame.sessions)
    }

    private fun listed(sessionId: String): Session? =
        sessions.find { it.session.id == sessionId }?.session
}
