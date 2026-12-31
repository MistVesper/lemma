package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.core.BranchTarget
import io.github.mistvesper.lemma.core.InputDelivery
import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.core.ParamControl
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.SendInputRequest
import io.github.mistvesper.lemma.core.SessionSettings
import io.github.mistvesper.lemma.core.WebSearchMode
import io.github.mistvesper.lemma.surface.SubmitInput
import io.github.mistvesper.lemma.surface.TurnTarget
import io.github.mistvesper.lemma.ui.components.endpointOf
import io.github.mistvesper.lemma.ui.components.modelOf
import io.github.mistvesper.lemma.uniffi.offersBuiltinWebSearch
import io.github.mistvesper.lemma.uniffi.paramControls
import io.github.mistvesper.lemma.uniffi.turnParams
import io.github.mistvesper.lemma.uniffi.webSearchModeFor

/** Effective request controls and web search mode resolved for the selected model. */
internal data class ResolvedTurnControls(
    val controls: List<ParamControl>,
    val webSearchMode: WebSearchMode,
    val builtinWebSearch: Boolean,
)

/** A turn's wire [target] paired with the [pinnedSettings] to persist on the session. */
internal data class PreparedTurn(val target: TurnTarget, val pinnedSettings: SessionSettings)

/** Resolves effective request controls and web search mode for [choice] under [settings]. */
internal fun List<Provider>.turnControlsOf(
    choice: ModelChoice?,
    settings: SessionSettings,
): ResolvedTurnControls {
    val selected = choice ?: return ResolvedTurnControls(emptyList(), WebSearchMode.OFF, false)
    val endpoint =
        endpointOf(selected) ?: return ResolvedTurnControls(emptyList(), WebSearchMode.OFF, false)
    val model =
        modelOf(selected) ?: return ResolvedTurnControls(emptyList(), WebSearchMode.OFF, false)
    val stored = settings.params[requestModelKey(selected)].orEmpty()
    val controls = paramControls(endpoint.apiFormat, model.params, stored)
    val webSearchMode =
        webSearchModeFor(
            settings.webSearchMode,
            endpoint.apiFormat,
            model.capabilities,
            model.params,
        )
    val builtin = offersBuiltinWebSearch(endpoint.apiFormat, model.capabilities, model.params)
    return ResolvedTurnControls(controls, webSearchMode, builtin)
}

/**
 * Resolves the [TurnTarget] and [SessionSettings] to pin for a turn on [choice] under [settings];
 * returns null when no endpoint has that model.
 */
internal fun List<Provider>.prepareTurn(
    choice: ModelChoice,
    settings: SessionSettings,
): PreparedTurn? {
    val endpoint = endpointOf(choice) ?: return null
    val model = modelOf(choice) ?: return null
    val modelKey = requestModelKey(choice)
    val stored = settings.params[modelKey].orEmpty()
    val controls = paramControls(endpoint.apiFormat, model.params, stored)
    val webSearchMode =
        webSearchModeFor(
            settings.webSearchMode,
            endpoint.apiFormat,
            model.capabilities,
            model.params,
        )
    val target =
        TurnTarget(
            choice = choice,
            webSearchMode = webSearchMode,
            params = turnParams(controls, webSearchMode),
        )
    val pinned = pinModelRequest(settings, modelKey, controls, webSearchMode)
    return PreparedTurn(target, pinned)
}

/** The trimmed [text] paired with the prepared turn on [choice]; null while either is missing. */
internal fun List<Provider>.submitInputOf(
    text: String,
    choice: ModelChoice?,
    settings: SessionSettings,
): Pair<SubmitInput, SessionSettings>? {
    val content = text.trim().ifEmpty { null } ?: return null
    val prepared = choice?.let { prepareTurn(it, settings) } ?: return null
    return SubmitInput(content, prepared.target) to prepared.pinnedSettings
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
