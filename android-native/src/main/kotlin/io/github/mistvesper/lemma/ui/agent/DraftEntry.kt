package io.github.mistvesper.lemma.ui.agent

import kotlinx.coroutines.Job
import kotlinx.coroutines.sync.Mutex

/** What is known of the draft of one session. */
internal sealed interface DraftState {
    /** Neither typed, read, nor saved here, or refused by the engine. */
    data object Unknown : DraftState

    /**
     * [text] waits in [job] for its quiet period, after the engine held [stored], null when that is
     * unknown; [failing] tells that a save failed and none succeeded since.
     */
    data class Waiting(
        val text: String,
        val job: Job,
        val stored: String?,
        val failing: Boolean,
    ) : DraftState

    /** The save of [text] is queued or running; [failing] is that of [Waiting]. */
    data class Saving(val text: String, val failing: Boolean) : DraftState

    /** The engine holds [text]. */
    data class Stored(val text: String) : DraftState

    /** The engine holds an older draft, because the save of [unsavedText] failed. */
    data class Failed(val unsavedText: String) : DraftState

    /** The session is gone, which no later change or outcome undoes. */
    data object Forgotten : DraftState
}

/** The draft of one session, whose reads and saves run in order through [queue]. */
internal class DraftEntry {
    val queue = Mutex()

    /** Grows with every change, so that a read or save can tell it was overtaken. */
    var revision = 0
        private set

    var state: DraftState = DraftState.Unknown

    val text: String
        get() =
            when (val current = state) {
                is DraftState.Waiting -> current.text
                is DraftState.Saving -> current.text
                is DraftState.Stored -> current.text
                is DraftState.Failed -> current.unsavedText
                DraftState.Unknown,
                DraftState.Forgotten -> ""
            }

    /** Whether a save failed and none succeeded since. */
    val isFailing: Boolean
        get() =
            when (val current = state) {
                is DraftState.Waiting -> current.failing
                is DraftState.Saving -> current.failing
                is DraftState.Failed -> true
                is DraftState.Stored,
                DraftState.Unknown,
                DraftState.Forgotten -> false
            }

    /** Starts a new revision without the change still waiting for its quiet period. */
    fun revise() {
        cancelWaiting()
        revision++
    }

    /** Drops the change still waiting for its quiet period and returns to the state before it. */
    fun cancelWaiting() {
        val waiting = state as? DraftState.Waiting ?: return
        waiting.job.cancel()
        state =
            when {
                waiting.failing -> DraftState.Failed(waiting.text)
                waiting.stored != null -> DraftState.Stored(waiting.stored)
                else -> DraftState.Unknown
            }
    }

    /** Records in a change not saved yet whether the save before it was [failing]. */
    fun passOutcome(failing: Boolean) {
        state =
            when (val current = state) {
                is DraftState.Waiting -> current.copy(failing = failing)
                is DraftState.Saving -> current.copy(failing = failing)
                is DraftState.Stored,
                is DraftState.Failed,
                DraftState.Unknown,
                DraftState.Forgotten -> current
            }
    }
}
