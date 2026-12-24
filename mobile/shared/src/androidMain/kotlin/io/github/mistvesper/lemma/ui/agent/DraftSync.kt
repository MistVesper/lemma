package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.surface.ClientFailure
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/** Quiet period after the last change before a non-empty draft is saved. */
internal const val DRAFT_SAVE_DELAY_MILLIS = 300L

/**
 * Engine persistence of composer drafts keyed by session ID, null for the session not created yet:
 * runs each key's reads and saves in order, finishes started saves after [scope] is cancelled,
 * reports failed reads to [onLoadFailed], and reports the first failed save of a key to
 * [onSaveFailed] until one of its saves succeeds.
 */
internal class DraftSync(
    private val api: LemmaApi,
    private val scope: CoroutineScope,
    private val onLoadFailed: (ClientFailure) -> Unit,
    private val onSaveFailed: (ClientFailure) -> Unit,
) {
    private val waiting = mutableMapOf<String?, Pair<String, Job>>()
    private val stored = mutableMapOf<String?, String>()
    private val revisions = mutableMapOf<String?, Int>()
    private val queues = mutableMapOf<String?, Mutex>()
    private val failing = mutableSetOf<String?>()
    private val forgotten = mutableSetOf<String?>()
    private var opened = 0

    /** The latest text of [sessionId] typed or read here; empty when there is none. */
    fun textOf(sessionId: String?): String =
        waiting[sessionId]?.first ?: stored[sessionId].orEmpty()

    /**
     * Saves [text] as the draft of [sessionId]: empty text at once, other text after
     * [DRAFT_SAVE_DELAY_MILLIS] without a further change of that key.
     */
    fun change(sessionId: String?, text: String) {
        if (sessionId in forgotten) return
        revisions[sessionId] = (revisions[sessionId] ?: 0) + 1
        waiting.remove(sessionId)?.let { (_, job) -> job.cancel() }
        if (stored[sessionId] == text) return
        if (text.isEmpty()) {
            save(sessionId, text)
            return
        }
        waiting[sessionId] =
            text to
                scope.launch {
                    delay(DRAFT_SAVE_DELAY_MILLIS)
                    waiting.remove(sessionId)
                    save(sessionId, text)
                }
    }

    /** Deletes the draft of [sessionId], whose session is gone, and ignores its later changes. */
    fun forget(sessionId: String) {
        change(sessionId, "")
        forgotten += sessionId
    }

    /**
     * Saves waiting drafts, then passes the stored non-empty draft of [sessionId] to [onLoaded]
     * unless [open] runs again or the key changes before the read, which waits for the key's queued
     * saves, finishes.
     */
    fun open(sessionId: String?, onLoaded: (String) -> Unit) {
        flush()
        val generation = ++opened
        val revision = revisions[sessionId]
        scope.launch {
            val text =
                try {
                    queue(sessionId).withLock { api.getDraft(sessionId) }
                } catch (e: ServiceException) {
                    onLoadFailed(e.failure)
                    return@launch
                }
            if (generation != opened || revisions[sessionId] != revision) return@launch
            stored[sessionId] = text
            if (text.isNotEmpty()) onLoaded(text)
        }
    }

    /** Saves every draft still waiting for its quiet period. */
    fun flush() {
        val pending = waiting.toMap()
        waiting.clear()
        pending.forEach { (sessionId, entry) ->
            entry.second.cancel()
            save(sessionId, entry.first)
        }
    }

    private fun save(sessionId: String?, text: String) {
        stored[sessionId] = text
        val queue = queue(sessionId)
        scope.launch(start = CoroutineStart.UNDISPATCHED) {
            withContext(NonCancellable) {
                queue.withLock {
                    try {
                        api.setDraft(sessionId, text)
                        failing.remove(sessionId)
                    } catch (e: ServiceException) {
                        if (stored[sessionId] == text) stored.remove(sessionId)
                        if (failing.add(sessionId)) onSaveFailed(e.failure)
                    }
                }
            }
        }
    }

    private fun queue(sessionId: String?): Mutex = queues.getOrPut(sessionId) { Mutex() }
}
