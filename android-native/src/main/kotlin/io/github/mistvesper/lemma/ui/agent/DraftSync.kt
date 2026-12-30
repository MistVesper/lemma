package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.surface.ClientFailure
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/** Quiet period after the last change before a non-empty draft is saved. */
internal const val DRAFT_SAVE_DELAY_MILLIS = 300L

/**
 * Engine persistence of composer drafts keyed by session ID, null for the session not created yet:
 * runs each key's reads and saves in order, finishes started saves after [scope] is cancelled,
 * reports failed reads to [onLoadFailed], and reports the first failed save of a key to
 * [onSaveFailed] until one of its saves succeeds. The text of a failed save stays the draft of its
 * key. A save the engine refuses because another client controls the session is dropped, as that
 * client writes the draft.
 */
internal class DraftSync(
    private val api: LemmaApi,
    private val scope: CoroutineScope,
    private val onLoadFailed: (ClientFailure) -> Unit,
    private val onSaveFailed: (ClientFailure) -> Unit,
) {
    private val entries = mutableMapOf<String?, DraftEntry>()
    private var opened = 0

    /** The latest text of [sessionId] typed or read here; empty when there is none. */
    fun textOf(sessionId: String?): String = entries[sessionId]?.text.orEmpty()

    /**
     * Saves [text] as the draft of [sessionId]: empty text at once, other text after
     * [DRAFT_SAVE_DELAY_MILLIS] without a further change of that key, and stored text not at all.
     */
    fun change(sessionId: String?, text: String) {
        val entry = entryOf(sessionId)
        if (entry.state == DraftState.Forgotten) return
        entry.revise()
        val stored = (entry.state as? DraftState.Stored)?.text
        if (stored == text) return
        if (text.isEmpty()) {
            save(sessionId, entry, text)
            return
        }
        val failing = entry.isFailing
        val job = scope.launch {
            delay(DRAFT_SAVE_DELAY_MILLIS)
            save(sessionId, entry, text)
        }
        entry.state = DraftState.Waiting(text, job, stored, failing)
    }

    /**
     * Takes [text], which the engine reported, as the stored draft of [sessionId]; a change still
     * waiting for its quiet period is dropped.
     */
    fun adopt(sessionId: String, text: String) {
        val entry = entryOf(sessionId)
        if (entry.state == DraftState.Forgotten) return
        entry.revise()
        entry.state = DraftState.Stored(text)
    }

    /** Drops the change of [sessionId] still waiting for its quiet period. */
    fun cancel(sessionId: String?) {
        entries[sessionId]?.cancelWaiting()
    }

    /**
     * Drops the draft of [sessionId], whose session the engine deleted together with its draft, and
     * ignores its later changes and the outcome of a started save.
     */
    fun forget(sessionId: String) {
        val entry = entryOf(sessionId)
        entry.cancelWaiting()
        entry.state = DraftState.Forgotten
    }

    /**
     * Saves waiting drafts, then passes the stored non-empty draft of [sessionId], or its newer
     * text that could not be saved, to [onLoaded] unless [open] runs again or the key changes
     * before the read, which waits for the key's queued saves, finishes.
     */
    fun open(sessionId: String?, onLoaded: (String) -> Unit) {
        flush()
        val generation = ++opened
        val entry = entryOf(sessionId)
        if (entry.state == DraftState.Forgotten) return
        val revision = entry.revision
        scope.launch {
            val text =
                try {
                    entry.queue.withLock { api.getDraft(sessionId) }
                } catch (e: ServiceException) {
                    onLoadFailed(e.failure)
                    return@launch
                }
            val overtaken = generation != opened || entry.revision != revision
            if (overtaken || entry.state == DraftState.Forgotten) return@launch
            if (entry.state !is DraftState.Failed) entry.state = DraftState.Stored(text)
            entry.text.ifEmpty { null }?.let(onLoaded)
        }
    }

    /** Saves every draft still waiting for its quiet period. */
    fun flush() {
        entries.forEach { (sessionId, entry) ->
            val waiting = entry.state as? DraftState.Waiting ?: return@forEach
            waiting.job.cancel()
            save(sessionId, entry, waiting.text)
        }
    }

    /** Returns once the queued reads and saves of [sessionId] have ended. */
    suspend fun awaitQueued(sessionId: String) {
        entries[sessionId]?.queue?.withLock {}
    }

    private fun entryOf(sessionId: String?): DraftEntry =
        entries.getOrPut(sessionId) {
            DraftEntry()
        }

    private fun save(sessionId: String?, entry: DraftEntry, text: String) {
        entry.state = DraftState.Saving(text, entry.isFailing)
        val revision = entry.revision
        scope.launch(start = CoroutineStart.UNDISPATCHED) {
            withContext(NonCancellable) {
                entry.queue.withLock {
                    if (entry.state == DraftState.Forgotten) return@withLock
                    val failure =
                        try {
                            api.setDraft(sessionId, text)
                            null
                        } catch (e: ServiceException) {
                            e.failure
                        }
                    if (entry.state == DraftState.Forgotten) return@withLock
                    settle(entry, text, isLatest = entry.revision == revision, failure)
                }
            }
        }
    }

    /**
     * Records the outcome of the save of [text], which failed with [failure] unless null; a later
     * change that overtook it, told by [isLatest], keeps its own text.
     */
    private fun settle(
        entry: DraftEntry,
        text: String,
        isLatest: Boolean,
        failure: ClientFailure?,
    ) {
        if (failure == null) {
            if (isLatest) entry.state = DraftState.Stored(text) else entry.passOutcome(false)
            return
        }
        if (failure.isControlledElsewhere) {
            if (isLatest) entry.state = DraftState.Unknown
            return
        }
        if (!entry.isFailing) onSaveFailed(failure)
        if (isLatest) entry.state = DraftState.Failed(text) else entry.passOutcome(true)
    }
}

/** Whether the engine refused a change because another client controls the session. */
private val ClientFailure.isControlledElsewhere: Boolean
    get() = this is ClientFailure.Answered && v1.reason == FailureReason.SessionControlledElsewhere
