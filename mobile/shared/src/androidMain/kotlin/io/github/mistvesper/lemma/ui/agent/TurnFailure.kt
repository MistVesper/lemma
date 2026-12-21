package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.Failure

/**
 * The failed reply [messageId] that ended the last turn, why it failed, and the [providerId] and
 * [model] it ran on; [providerId] is empty for a failure the client recorded itself.
 */
internal data class TurnFailure(
    val messageId: String,
    val failure: Failure,
    val providerId: String,
    val model: String,
)
