package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText

/** The submission of the form that creates a provider. */
internal sealed interface CreateProviderState {
    data object Editing : CreateProviderState

    data object Saving : CreateProviderState

    /**
     * The engine refused the save [attemptId]. The violation of a field stays until that field
     * changes; [error] is what the engine reported apart from both fields.
     */
    data class Refused(
        val attemptId: Long,
        val identifierError: UiText?,
        val baseUrlError: UiText?,
        val error: FailureNotice?,
    ) : CreateProviderState

    /** The stored [provider], whose page opens next. */
    data class Created(val provider: Provider) : CreateProviderState
}
