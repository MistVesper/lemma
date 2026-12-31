package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.Request
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.core.SessionSettings
import io.github.mistvesper.lemma.surface.ClientFailure
import io.github.mistvesper.lemma.surface.SubmitInput
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/**
 * Creates the session of a first question and has [openCreated] show it and ask the question. Once
 * the user left the [stage] of a creation, its question is asked in the background instead, and
 * once the user cancelled it, not at all. [onFailure] receives why a call failed.
 */
internal class SessionCreation(
    private val api: LemmaApi,
    private val draft: ComposerDraft,
    private val directories: SessionDirectories,
    stage: MutableState<StageState>,
    private val openCreated: (Session, SubmitInput) -> Unit,
    private val onFailure: (ClientFailure) -> Unit,
) {
    private var stage by stage
    private var attempts = 0L
    private val cancelled = mutableSetOf<Long>()

    /** Asks [submit] in the session [createSession] returns for the picked directories. */
    fun start(
        scope: CoroutineScope,
        submit: SubmitInput,
        createSession: suspend (directories: List<String>, settings: SessionSettings?) -> Session,
    ) {
        val attempt = StageState.Creating(++attempts, draft.text, directories.ofNewSession)
        stage = attempt
        scope.launch {
            val created =
                try {
                    createSession(attempt.directories, null)
                } catch (e: ServiceException) {
                    cancelled -= attempt.attemptId
                    onFailure(e.failure)
                    if (stage == attempt) stage = StageState.NewSession
                    return@launch
                }
            if (cancelled.remove(attempt.attemptId)) release(created.id)
            else ask(attempt, created, submit)
        }
    }

    /** Returns the stage of [attempt] to the new session, whose draft and directories stay. */
    fun cancel(attempt: StageState.Creating) {
        cancelled += attempt.attemptId
        stage = StageState.NewSession
    }

    private suspend fun ask(attempt: StageState.Creating, created: Session, submit: SubmitInput) {
        val isWaiting = stage == attempt
        if (isWaiting || stage !is StageState.Creating) {
            directories.resetNewSessionIfUnchanged(attempt.directories)
            draft.clearNewSessionIfUnchanged(
                attempt.submittedDraft,
                isNewSessionActive = stage !is StageState.Open,
            )
        }
        if (isWaiting) openCreated(created, submit) else askInBackground(created.id, submit)
    }

    private suspend fun askInBackground(sessionId: String, submit: SubmitInput) {
        try {
            api.call(Request.SendInput(firstTurnRequest(sessionId, submit)))
        } catch (e: ServiceException) {
            onFailure(e.failure)
            draft.restoreDraft(sessionId, submit.text)
        }
        release(sessionId)
    }

    /** Gives up control of [sessionId] behind its last draft, unless the user opened it. */
    private suspend fun release(sessionId: String) {
        draft.awaitSavedDraft(sessionId)
        if ((stage as? StageState.Open)?.session?.id == sessionId) return
        try {
            api.releaseControl(sessionId)
        } catch (_: ServiceException) {}
    }
}
