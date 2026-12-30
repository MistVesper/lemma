package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.core.BranchTarget
import io.github.mistvesper.lemma.core.InputDelivery
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.SendInputRequest
import io.github.mistvesper.lemma.core.TurnParams
import io.github.mistvesper.lemma.surface.ModelChoice
import io.github.mistvesper.lemma.surface.SubmitInput
import io.github.mistvesper.lemma.surface.TurnTarget
import io.github.mistvesper.lemma.uniffi.webSearchModeFor

/** What a turn on the model [choice] names runs on; null when no endpoint has that model. */
internal fun List<Provider>.turnTargetOf(choice: ModelChoice): TurnTarget? {
    val endpoint = endpointOf(choice) ?: return null
    val model = modelOf(choice) ?: return null
    return TurnTarget(
        choice = choice,
        webSearchMode =
            webSearchModeFor(null, endpoint.apiFormat, model.capabilities, model.params),
        params = TurnParams.ModelDefaults,
    )
}

/** The trimmed [text] with what its turn on [choice] runs on; null while either is missing. */
internal fun List<Provider>.submitInputOf(text: String, choice: ModelChoice?): SubmitInput? {
    val content = text.trim().ifEmpty { null } ?: return null
    return choice?.let(::turnTargetOf)?.let { SubmitInput(content, it) }
}

/**
 * The request that asks [submit], which [submitInputOf] built and which therefore has a target, as
 * the first question of the session [sessionId].
 */
internal fun firstTurnRequest(sessionId: String, submit: SubmitInput): SendInputRequest {
    val target = requireNotNull(submit.target)
    return SendInputRequest(
        sessionId = sessionId,
        content = submit.text,
        endpointId = target.choice.endpointId,
        model = target.choice.model,
        delivery = InputDelivery.START,
        branch = BranchTarget.ActiveLeaf,
        webSearchMode = target.webSearchMode,
        params = target.params,
    )
}
