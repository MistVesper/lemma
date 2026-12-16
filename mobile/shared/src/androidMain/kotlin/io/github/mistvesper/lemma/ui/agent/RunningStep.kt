package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.i18n.UiText
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.agent_reconnecting
import lemma.mobile.shared.generated.resources.agent_running_tool
import lemma.mobile.shared.generated.resources.agent_thinking_in_progress

/**
 * What the running turn does now: resuming a broken stream when [reconnecting], else running the
 * first running tool among [steps], else thinking.
 */
internal fun runningStep(steps: List<TurnStep>, reconnecting: Boolean): UiText {
    if (reconnecting) {
        return UiText.Resource(Res.string.agent_reconnecting)
    }
    val tool = steps.firstOrNull { it.running && it.toolName != null }?.toolName
    return if (tool == null) {
        UiText.Resource(Res.string.agent_thinking_in_progress)
    } else {
        UiText.Resource(Res.string.agent_running_tool, listOf(tool))
    }
}
