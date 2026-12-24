package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.surface.StepLabel
import io.github.mistvesper.lemma.surface.StepSummary
import io.github.mistvesper.lemma.surface.StepView
import io.github.mistvesper.lemma.surface.ThinkingSummary
import io.github.mistvesper.lemma.surface.ToolAction
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.agent_self_healed
import lemma.mobile.shared.generated.resources.agent_summary_fetched_web
import lemma.mobile.shared.generated.resources.agent_summary_ran
import lemma.mobile.shared.generated.resources.agent_summary_read
import lemma.mobile.shared.generated.resources.agent_summary_searched_web
import lemma.mobile.shared.generated.resources.agent_summary_wrote
import lemma.mobile.shared.generated.resources.agent_thinking
import lemma.mobile.shared.generated.resources.agent_thinking_in_progress
import lemma.mobile.shared.generated.resources.agent_thought_duration
import lemma.mobile.shared.generated.resources.agent_tool_call_failed
import lemma.mobile.shared.generated.resources.agent_verb_bash
import lemma.mobile.shared.generated.resources.agent_verb_fetch
import lemma.mobile.shared.generated.resources.agent_verb_read
import lemma.mobile.shared.generated.resources.agent_verb_search
import lemma.mobile.shared.generated.resources.agent_verb_write

/** The short verb of [label]: thinking, the tool's action, or an unknown tool's name. */
internal fun stepVerb(label: StepLabel): UiText =
    when (label) {
        StepLabel.Thinking -> UiText.Resource(Res.string.agent_thinking)
        StepLabel.Read -> UiText.Resource(Res.string.agent_verb_read)
        StepLabel.Write -> UiText.Resource(Res.string.agent_verb_write)
        StepLabel.Bash -> UiText.Resource(Res.string.agent_verb_bash)
        StepLabel.Search -> UiText.Resource(Res.string.agent_verb_search)
        StepLabel.Fetch -> UiText.Resource(Res.string.agent_verb_fetch)
        is StepLabel.Tool -> UiText.Raw(label.v1)
    }

/** The text after [step]'s verb: its argument, or that it thinks while it has none. */
internal fun stepArgument(step: StepView): UiText =
    if (step.argument.isEmpty()) UiText.Resource(Res.string.agent_thinking_in_progress)
    else UiText.Raw(step.argument)

/** How [step] failed, calm when later steps fixed it; null for a step that did not fail. */
internal fun stepFailure(step: StepView): UiText? =
    when {
        step.selfHealed -> UiText.Resource(Res.string.agent_self_healed)
        step.isError -> UiText.Resource(Res.string.agent_tool_call_failed)
        else -> null
    }

/**
 * The parts [summary] reads as: how long the reply thought, then each thing its tools did, such as
 * reading a file or searching the web.
 */
internal fun summaryParts(summary: StepSummary): List<UiText> =
    listOfNotNull(summary.thinking?.let(::thinkingText)) + summary.actions.map(::actionText)

private fun thinkingText(thinking: ThinkingSummary): UiText {
    val totalMs = thinking.totalMs
    return when {
        thinking.running -> UiText.Resource(Res.string.agent_thinking_in_progress)
        totalMs != null ->
            UiText.Resource(Res.string.agent_thought_duration, listOf(formatDuration(totalMs)))
        else -> UiText.Resource(Res.string.agent_thinking)
    }
}

private fun actionText(action: ToolAction): UiText =
    when (action) {
        is ToolAction.Read -> UiText.Resource(Res.string.agent_summary_read, listOf(action.v1))
        is ToolAction.Wrote -> UiText.Resource(Res.string.agent_summary_wrote, listOf(action.v1))
        is ToolAction.Ran -> UiText.Resource(Res.string.agent_summary_ran, listOf(action.v1))
        ToolAction.SearchedWeb -> UiText.Resource(Res.string.agent_summary_searched_web)
        ToolAction.FetchedWeb -> UiText.Resource(Res.string.agent_summary_fetched_web)
        is ToolAction.Used -> UiText.Raw(action.v1)
    }
