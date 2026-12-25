package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.surface.StepLabel
import io.github.mistvesper.lemma.surface.StepSummary
import io.github.mistvesper.lemma.surface.StepView
import io.github.mistvesper.lemma.surface.ThinkingSummary
import io.github.mistvesper.lemma.surface.ToolAction

/** The short verb of [label]: thinking, the tool's action, or an unknown tool's name. */
internal fun stepVerb(label: StepLabel): UiText =
    when (label) {
        StepLabel.Thinking -> UiText.Resource(R.string.agent_thinking)
        StepLabel.Read -> UiText.Resource(R.string.agent_verb_read)
        StepLabel.Write -> UiText.Resource(R.string.agent_verb_write)
        StepLabel.Shell -> UiText.Resource(R.string.agent_verb_shell)
        StepLabel.Search -> UiText.Resource(R.string.agent_verb_search)
        StepLabel.Fetch -> UiText.Resource(R.string.agent_verb_fetch)
        is StepLabel.Tool -> UiText.Raw(label.v1)
    }

/** The text after [step]'s verb: its argument, or that it thinks while it has none. */
internal fun stepArgument(step: StepView): UiText =
    if (step.argument.isEmpty()) UiText.Resource(R.string.agent_thinking_in_progress)
    else UiText.Raw(step.argument)

/** How [step] failed, calm when later steps fixed it; null for a step that did not fail. */
internal fun stepFailure(step: StepView): UiText? =
    when {
        step.selfHealed -> UiText.Resource(R.string.agent_self_healed)
        step.isError -> UiText.Resource(R.string.agent_tool_call_failed)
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
        thinking.running -> UiText.Resource(R.string.agent_thinking_in_progress)
        totalMs != null ->
            UiText.Resource(R.string.agent_thought_duration, listOf(formatDuration(totalMs)))
        else -> UiText.Resource(R.string.agent_thinking)
    }
}

private fun actionText(action: ToolAction): UiText =
    when (action) {
        is ToolAction.Read -> UiText.Resource(R.string.agent_summary_read, listOf(action.v1))
        is ToolAction.Wrote -> UiText.Resource(R.string.agent_summary_wrote, listOf(action.v1))
        is ToolAction.Ran -> UiText.Resource(R.string.agent_summary_ran, listOf(action.v1))
        ToolAction.SearchedWeb -> UiText.Resource(R.string.agent_summary_searched_web)
        ToolAction.FetchedWeb -> UiText.Resource(R.string.agent_summary_fetched_web)
        is ToolAction.Used -> UiText.Raw(action.v1)
    }
