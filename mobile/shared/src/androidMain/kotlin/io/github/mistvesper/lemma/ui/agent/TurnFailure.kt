package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.i18n.FailureNotice

/** The failed reply [messageId] that ended the last turn, why it failed, and its [model]. */
internal data class TurnFailure(
    val messageId: String,
    val notice: FailureNotice?,
    val model: String,
)
