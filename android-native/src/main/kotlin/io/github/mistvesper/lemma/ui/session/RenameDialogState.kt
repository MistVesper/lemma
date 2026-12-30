package io.github.mistvesper.lemma.ui.session

import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText

/**
 * State of one open rename-session dialog instance, which [attemptId] tells from the ones closed
 * before. [titleError] is the violation the last save reported for the title, and [error] what it
 * reported apart from the title.
 */
internal data class RenameDialogState(
    val attemptId: Long,
    val session: Session,
    val saving: Boolean = false,
    val titleError: UiText? = null,
    val error: FailureNotice? = null,
)
