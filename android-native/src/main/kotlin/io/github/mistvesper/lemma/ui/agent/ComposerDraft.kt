package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.detail
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.i18n.failureText
import io.github.mistvesper.lemma.surface.ClientFailure
import io.github.mistvesper.lemma.surface.ComposerControl
import kotlinx.coroutines.CoroutineScope

/**
 * The composer text: the draft of [openSession], or of the session not created yet while none is
 * open, which [DraftSync] stores in the engine. It is the [SessionHost] of every [OpenSession],
 * including the ones left before, and [onFailure] receives what the user has to know.
 */
internal class ComposerDraft(
    api: LemmaApi,
    scope: CoroutineScope,
    private val openSession: () -> OpenSession?,
    private val awaitSavedSettings: suspend (String) -> Unit,
    private val onFailure: (FailureNotice) -> Unit,
) : SessionHost {
    private val drafts =
        DraftSync(
            api,
            scope,
            onLoadFailed = { onFailure(failureNotice(it)) },
            onSaveFailed = { onFailure(saveNotice(it)) },
        )

    var text by mutableStateOf("")
        private set

    fun change(value: String) {
        text = value
        drafts.change(openSession()?.id, value)
    }

    /**
     * Clears the text and shows the stored draft of [sessionId] once it loads; [DraftSync] drops
     * the read when the text changes or another session opens first.
     */
    fun open(sessionId: String?) {
        text = ""
        drafts.open(sessionId) { text = it }
    }

    /** Saves every draft still waiting for its quiet period. */
    fun flush() {
        drafts.flush()
    }

    /** Drops the draft of [sessionId], whose session the engine deleted. */
    fun forget(sessionId: String) {
        drafts.forget(sessionId)
    }

    /**
     * Clears the draft of the new session once a session was created from [submittedDraft], unless
     * other text was typed since; the composer shows that draft while [isNewSessionActive].
     */
    fun clearNewSessionIfUnchanged(submittedDraft: String, isNewSessionActive: Boolean) {
        if (drafts.textOf(null) != submittedDraft) return
        if (isNewSessionActive) change("") else drafts.change(null, "")
    }

    override fun replaceDraft(sessionId: String, text: String) {
        val session = openSession()
        if (session == null || session.id != sessionId) {
            drafts.change(sessionId, text)
            drafts.flush()
        } else if (session.status.control == ComposerControl.ACTIVE) {
            change(text)
        } else {
            drafts.adopt(sessionId, text)
            this.text = text
        }
    }

    override fun restoreDraft(sessionId: String, text: String) {
        val open = openSession()?.takeIf { it.id == sessionId }
        val typed = if (open != null) this.text else drafts.textOf(sessionId)
        if (typed.isNotEmpty()) return
        if (open != null && open.status.control != ComposerControl.ACTIVE) {
            this.text = text
        } else {
            replaceDraft(sessionId, text)
        }
    }

    override fun dropUnsavedDraft(sessionId: String) {
        drafts.cancel(sessionId)
    }

    override suspend fun awaitSavedDraft(sessionId: String) {
        drafts.awaitQueued(sessionId)
        awaitSavedSettings(sessionId)
    }

    override fun notify(failure: ClientFailure) {
        onFailure(failureNotice(failure))
    }
}

private fun saveNotice(failure: ClientFailure): FailureNotice =
    FailureNotice(
        UiText.Resource(R.string.session_draft_save_failed, listOf(failureText(failure))),
        failure.detail,
    )
