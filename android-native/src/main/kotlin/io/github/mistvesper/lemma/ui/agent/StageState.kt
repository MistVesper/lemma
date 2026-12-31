package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.core.SessionSettings
import io.github.mistvesper.lemma.surface.ClientFailure
import io.github.mistvesper.lemma.surface.EditAvailability

/** What the session stage currently holds. */
internal sealed interface StageState {
    data object NewSession : StageState

    /**
     * The session of [submittedDraft] in [directories] with [submittedSettings] is being created;
     * [attemptId] tells this creation from the ones the user left or stopped before.
     */
    data class Creating(
        val attemptId: Long,
        val submittedDraft: String,
        val directories: List<String>,
        val submittedSettings: SessionSettings,
        val submittedModel: ModelChoice?,
    ) : StageState

    data class Open(val session: OpenSession) : StageState
}

internal val StageState.isTurnRunning: Boolean
    get() =
        when (this) {
            StageState.NewSession -> false
            is StageState.Creating -> true
            is StageState.Open -> session.status.run != null
        }

internal val StageState.isEditable: Boolean
    get() =
        when (this) {
            StageState.NewSession -> true
            is StageState.Creating -> false
            is StageState.Open -> session.status.edit == EditAvailability.Available
        }

internal val ClientFailure.isSessionNotFound: Boolean
    get() = this is ClientFailure.Answered && v1.reason == FailureReason.SessionNotFound
