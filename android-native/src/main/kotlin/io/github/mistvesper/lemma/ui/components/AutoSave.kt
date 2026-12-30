package io.github.mistvesper.lemma.ui.components

import kotlinx.coroutines.CoroutineScope

/**
 * The edits of one settings page, saved through a [queue] in [scope]: [drafts] reads the typed
 * values, or null before the page is loaded, [hasDrafts] tells whether the engine has not stored
 * them, [commitDrafts] queues them, and [dropDrafts] shows the stored values again.
 */
internal class AutoSave(
    scope: CoroutineScope,
    private val drafts: () -> Any?,
    private val hasDrafts: () -> Boolean,
    private val commitDrafts: () -> Unit,
    private val dropDrafts: () -> Unit,
) {
    val queue = SaveQueue(scope)
    private var committed: Any? = null

    /** Whether leaving the page now could lose an edit. */
    val hasUnsaved: Boolean
        get() = hasDrafts() || queue.hasUnsaved

    /** Queues the edits that are not stored, unless the engine refused these very ones. */
    fun commit() {
        if (!queue.hasFailures || drafts() != committed) queueDrafts()
    }

    /** Saves every edit and returns whether the engine stored all of them. */
    suspend fun flush(): Boolean {
        queueDrafts()
        return queue.flush()
    }

    /** Gives up the edits that are not stored. */
    fun discard() {
        queue.discard()
        dropDrafts()
    }

    private fun queueDrafts() {
        committed = drafts()
        commitDrafts()
    }
}
