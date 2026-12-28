package io.github.mistvesper.lemma.ui.components

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.surface.ClientFailure
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** How long a save runs before [SaveStatus.Saving] shows. */
internal const val SHOW_DELAY_MILLIS = 150L

/** How long [SaveStatus.Saving] stays at least once it shows. */
internal const val MIN_SAVING_MILLIS = 350L

/** How long [SaveStatus.Saved] stays after the last save. */
internal const val SAVED_HOLD_MILLIS = 3_000L

/** What a page tells about its saves. */
internal sealed interface SaveStatus {
    data object Idle : SaveStatus

    data object Saving : SaveStatus

    data object Saved : SaveStatus

    /** The failure of each key whose last save failed. */
    data class Failed(val causes: Map<String, ClientFailure>) : SaveStatus
}

/**
 * Whether the engine refused fields of the request, which the form shows beside them and only an
 * edit resolves.
 */
internal val ClientFailure.refusesFields: Boolean
    get() {
        val reason = (this as? ClientFailure.Answered)?.v1?.reason
        return reason is FailureReason.InvalidFields && reason.v1.isNotEmpty()
    }

/**
 * Runs the saves of one page one at a time in [scope], in the order of their keys. A save reads the
 * latest values once it runs and reports a refusal as a [ServiceException].
 */
internal class SaveQueue(private val scope: CoroutineScope) {
    private class Entry(val key: String, val save: suspend () -> Unit) {
        /** Set once the user gave up the save while it ran. */
        var discarded = false
    }

    private val waiting = LinkedHashMap<String, Entry>()
    private var failures by mutableStateOf(emptyMap<String, Pair<Entry, ClientFailure>>())
    private var running: Entry? = null
    private var worker by mutableStateOf<Job?>(null)
    private var statusTimer: Job? = null
    private var minimumSaving: Job? = null
    private var succeeded = false

    var status by mutableStateOf<SaveStatus>(SaveStatus.Idle)
        private set

    /** Whether a save runs or waits. */
    val isBusy: Boolean
        get() = worker != null

    val hasFailures: Boolean
        get() = failures.isNotEmpty()

    /** Whether a save runs, waits, or failed. */
    val hasUnsaved: Boolean
        get() = isBusy || hasFailures

    /** Whether the last save of [key] failed. */
    fun hasFailed(key: String): Boolean = key in failures

    /** Queues [save] in place of a waiting save of [key] and drops the failure of [key]. */
    fun commit(key: String, save: suspend () -> Unit) {
        enqueue(Entry(key, save))
        start()
    }

    /** Waits for every queued save and returns whether no failure is left. */
    suspend fun flush(): Boolean {
        worker?.join()
        return failures.isEmpty()
    }

    /** Runs the failed saves again whose failure names no refused field. */
    fun retry() {
        failures.values
            .filterNot { (_, failure) -> failure.refusesFields }
            .forEach { (entry, _) -> enqueue(Entry(entry.key, entry.save)) }
        start()
    }

    /** Drops the waiting and failed saves of [key], or of every key when it is null. */
    fun discard(key: String? = null) {
        if (key == null) {
            waiting.clear()
            failures = emptyMap()
        } else {
            waiting.remove(key)
            failures = failures - key
        }
        running?.takeIf { key == null || it.key == key }?.discarded = true
        if (!isBusy && status is SaveStatus.Failed) settle()
    }

    private fun enqueue(entry: Entry) {
        failures = failures - entry.key
        waiting[entry.key] = entry
    }

    private fun start() {
        if (isBusy || waiting.isEmpty()) return
        statusTimer?.cancel()
        if (status != SaveStatus.Saving) {
            statusTimer = scope.launch {
                delay(SHOW_DELAY_MILLIS)
                status = SaveStatus.Saving
                minimumSaving = scope.launch { delay(MIN_SAVING_MILLIS) }
            }
        }
        val job = scope.launch(start = CoroutineStart.LAZY) { runWaiting() }
        worker = job
        job.start()
    }

    private suspend fun runWaiting() {
        while (waiting.isNotEmpty()) {
            val entry = waiting.values.first()
            waiting.remove(entry.key)
            running = entry
            try {
                entry.save()
                succeeded = true
            } catch (e: ServiceException) {
                if (!entry.discarded && entry.key !in waiting) {
                    failures = failures + (entry.key to (entry to e.failure))
                }
            }
        }
        running = null
        worker = null
        settle()
    }

    /** Shows the outcome of the saves once [SaveStatus.Saving] was readable. */
    private fun settle() {
        statusTimer?.cancel()
        statusTimer = scope.launch {
            if (status == SaveStatus.Saving) minimumSaving?.join()
            val saved = succeeded
            succeeded = false
            status =
                when {
                    failures.isNotEmpty() ->
                        SaveStatus.Failed(failures.mapValues { (_, failed) -> failed.second })
                    saved -> SaveStatus.Saved
                    else -> SaveStatus.Idle
                }
            if (status == SaveStatus.Saved) {
                delay(SAVED_HOLD_MILLIS)
                status = SaveStatus.Idle
            }
        }
    }
}
