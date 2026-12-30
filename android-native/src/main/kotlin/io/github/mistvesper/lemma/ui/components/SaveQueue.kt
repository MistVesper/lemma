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
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.job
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
    get() = (this as? ClientFailure.Answered)?.v1?.reason is FailureReason.InvalidFields

/**
 * Runs the saves of one page one at a time in [scope], in the order of their keys. A save reads the
 * latest values once it runs and reports a refusal as a [ServiceException].
 */
internal class SaveQueue(private val scope: CoroutineScope) {
    private class Entry(val key: String, val save: suspend () -> Unit) {
        /** Set once the user gave up the save while it ran. */
        var discarded = false
    }

    private class FailedSave(val entry: Entry, val failure: ClientFailure)

    private sealed interface Execution {
        data object Idle : Execution

        class Running(val entry: Entry, val worker: Job) : Execution
    }

    private val waiting = LinkedHashMap<String, Entry>()
    private var failures by mutableStateOf(emptyMap<String, FailedSave>())
    private var execution by mutableStateOf<Execution>(Execution.Idle)
    private var pill: PillPhase = PillPhase.None

    var status by mutableStateOf<SaveStatus>(SaveStatus.Idle)
        private set

    /** Whether a save runs or waits. */
    val isBusy: Boolean
        get() = execution is Execution.Running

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
        (execution as? Execution.Running)?.worker?.join()
        return failures.isEmpty()
    }

    /** Runs the failed saves again whose failure names no refused field. */
    fun retry() {
        failures.values
            .filterNot { it.failure.refusesFields }
            .forEach { enqueue(Entry(it.entry.key, it.entry.save)) }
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
        (execution as? Execution.Running)
            ?.entry
            ?.takeIf { key == null || it.key == key }
            ?.discarded = true
        refreshStatus()
    }

    private fun enqueue(entry: Entry) {
        failures = failures - entry.key
        waiting[entry.key] = entry
        refreshStatus()
    }

    private fun start() {
        val first = waiting.values.firstOrNull()
        if (isBusy || first == null) return
        announceRun()
        val worker = scope.launch(start = CoroutineStart.LAZY) { runWaiting() }
        execution = Execution.Running(first, worker)
        worker.start()
    }

    private suspend fun runWaiting() {
        val worker = currentCoroutineContext().job
        var succeeded = false
        while (waiting.isNotEmpty()) {
            val entry = waiting.values.first()
            waiting.remove(entry.key)
            execution = Execution.Running(entry, worker)
            try {
                entry.save()
                succeeded = true
            } catch (e: ServiceException) {
                if (!entry.discarded && entry.key !in waiting) {
                    failures = failures + (entry.key to FailedSave(entry, e.failure))
                    refreshStatus()
                }
            }
        }
        execution = Execution.Idle
        settleAfterMinimum(succeeded)
    }

    private fun announceRun() {
        when (val current = pill) {
            PillPhase.None,
            is PillPhase.DelaySaving -> show(PillPhase.DelaySaving(launchShowSaving()))
            is PillPhase.Saving -> show(PillPhase.Saving(current.minimum))
            is PillPhase.Saved -> show(PillPhase.Saved(launchShowSaving()))
        }
    }

    private fun launchShowSaving(): Job = scope.launch {
        delay(SHOW_DELAY_MILLIS)
        show(PillPhase.Saving(minimum = scope.launch { delay(MIN_SAVING_MILLIS) }))
    }

    /** Settles once [SaveStatus.Saving] was readable. */
    private fun settleAfterMinimum(succeeded: Boolean) {
        val minimum = (pill as? PillPhase.Saving)?.minimum
        if (minimum == null || minimum.isCompleted) {
            settle(succeeded)
            return
        }
        val settle = scope.launch {
            minimum.join()
            settle(succeeded)
        }
        show(PillPhase.Saving(minimum, settle))
    }

    private fun settle(succeeded: Boolean) {
        if (!succeeded || hasFailures) {
            show(PillPhase.None)
            return
        }
        val hold = scope.launch {
            delay(SAVED_HOLD_MILLIS)
            show(PillPhase.None)
        }
        show(PillPhase.Saved(hold))
    }

    private fun show(next: PillPhase) {
        pill.cancelTransition()
        pill = next
        refreshStatus()
    }

    private fun refreshStatus() {
        val failed =
            if (failures.isEmpty()) null
            else SaveStatus.Failed(failures.mapValues { (_, failed) -> failed.failure })
        status =
            when (pill) {
                is PillPhase.Saving -> SaveStatus.Saving
                is PillPhase.Saved -> failed ?: SaveStatus.Saved
                PillPhase.None,
                is PillPhase.DelaySaving -> failed ?: SaveStatus.Idle
            }
    }
}
