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
import io.github.mistvesper.lemma.core.SessionSettings
import io.github.mistvesper.lemma.i18n.FailureNotice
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

/** Whether the engine may still list [sessionId], which only a loaded list can rule out. */
internal fun SessionListState.mayList(sessionId: String): Boolean =
    when (this) {
        SessionListState.Loading,
        is SessionListState.Error -> true
        is SessionListState.Ready -> sessions.any { it.session.id == sessionId }
    }

/**
 * Runs the session list, which the engine's `WatchSessions` stream keeps up to date: creates,
 * renames, deletes, and opens sessions through [agent], and tells [agent] about each new row of the
 * open one and about each session that is gone.
 */
internal class SessionListViewModel(
    private val api: LemmaApi,
    private val agent: SessionAgentActions,
) : ViewModel() {
    private val list = SessionList()

    var state by mutableStateOf<SessionListState>(SessionListState.Loading)
        private set

    /** The open rename dialog; null while none is open. */
    var renaming by mutableStateOf<RenameDialogState?>(null)
        private set

    private var nextRenameAttempt = 0L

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

    suspend fun createSession(directories: List<String>, settings: SessionSettings?): Session =
        api.createSession(directories, settings)

    /** Opens the rename dialog of [session]. */
    fun openRename(session: Session) {
        renaming = RenameDialogState(attemptId = ++nextRenameAttempt, session = session)
    }

    /** Closes the rename dialog; a rename it started goes on. */
    fun closeRename() {
        renaming = null
    }

    /**
     * Renames the session the dialog edits to the trimmed [title], leaving it free if no client
     * controls it; the engine checks the title, so a violation keeps the dialog open. Does nothing
     * while the dialog is saving, and the outcome reaches no other dialog opened meanwhile.
     */
    fun renameSession(title: String) {
        val dialog = renaming?.takeUnless { it.saving } ?: return
        val sessionId = dialog.session.id
        renaming = dialog.copy(saving = true, titleError = null, error = null)
        viewModelScope.launch {
            val wasFree = listed(sessionId)?.control == SessionControl.FREE
            try {
                api.renameSession(sessionId, title.trim())
                if (wasFree) api.releaseControl(sessionId)
                if (renaming?.attemptId == dialog.attemptId) closeRename()
            } catch (e: ServiceException) {
                renaming
                    ?.takeIf { it.attemptId == dialog.attemptId }
                    ?.let { active ->
                        renaming =
                            active.copy(
                                saving = false,
                                titleError = fieldText(e.failure, Field.SessionTitle),
                                error = otherNotice(e.failure, INLINE_FIELDS),
                            )
                    }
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

    /** Shows [frame] and leaves every session it deletes, or omits from a list sent anew. */
    private fun show(frame: SessionListFrame) {
        val replaced = if (frame.reset) sessions else emptyList()
        list.select(agent.openSessionId())
        val listed = list.apply(frame)
        state = SessionListState.Ready(listed)
        val kept = listed.mapTo(mutableSetOf()) { it.session.id }
        val omitted = replaced.map { it.session.id }.filterNot(kept::contains)
        (frame.deleted + omitted).forEach { sessionId ->
            agent.closeSession(sessionId)
            if (renaming?.session?.id == sessionId) closeRename()
        }
        agent.followListed(frame.sessions)
    }

    private fun listed(sessionId: String): Session? =
        sessions.find { it.session.id == sessionId }?.session
}
