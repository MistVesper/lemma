package io.github.mistvesper.lemma.ui.components

import kotlinx.coroutines.Job

/** What the status pill of a [SaveQueue] holds on screen apart from the recorded failures. */
internal sealed interface PillPhase {
    data object None : PillPhase

    /** A save runs, and [timer] shows [Saving] once it takes long. */
    data class DelaySaving(val timer: Job) : PillPhase

    /** Stays until [minimum] ends; [settle] waits for that once every save ended. */
    data class Saving(val minimum: Job, val settle: Job? = null) : PillPhase

    /** [timer] hides the pill, or shows [Saving] once another save runs. */
    data class Saved(val timer: Job) : PillPhase

    /** Cancels the transition this phase scheduled. */
    fun cancelTransition() {
        when (this) {
            None -> Unit
            is DelaySaving -> timer.cancel()
            is Saving -> settle?.cancel()
            is Saved -> timer.cancel()
        }
    }
}
