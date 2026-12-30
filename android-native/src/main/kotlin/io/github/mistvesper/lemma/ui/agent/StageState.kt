package io.github.mistvesper.lemma.ui.agent

/** What the session stage currently holds. */
internal sealed interface StageState {
    data object NewSession : StageState

    /**
     * The session of [submittedDraft] in [directories] is being created; [attemptId] tells this
     * creation from the ones the user left or stopped before.
     */
    data class Creating(
        val attemptId: Long,
        val submittedDraft: String,
        val directories: List<String>,
    ) : StageState

    data class Open(val session: OpenSession) : StageState
}
