package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.surface.StepLabel
import io.github.mistvesper.lemma.surface.StepSummary
import io.github.mistvesper.lemma.surface.ThinkingSummary
import io.github.mistvesper.lemma.surface.ToolAction
import kotlin.test.Test
import kotlin.test.assertEquals

class StepLabelsTest {

    @Test
    fun eachStepIsLabeledByItsVerb() {
        assertEquals(
            listOf(
                UiText.Resource(R.string.agent_thinking),
                UiText.Resource(R.string.agent_verb_read),
                UiText.Resource(R.string.agent_verb_write),
                UiText.Resource(R.string.agent_verb_shell),
                UiText.Resource(R.string.agent_verb_search),
                UiText.Resource(R.string.agent_verb_fetch),
                UiText.Raw("custom"),
            ),
            listOf(
                    StepLabel.Thinking,
                    StepLabel.Read,
                    StepLabel.Write,
                    StepLabel.Shell,
                    StepLabel.Search,
                    StepLabel.Fetch,
                    StepLabel.Tool("custom"),
                )
                .map(::stepVerb),
        )
    }

    @Test
    fun aStepWithoutArgumentShowsThatItThinks() {
        assertEquals(
            listOf(UiText.Raw("ls"), UiText.Resource(R.string.agent_thinking_in_progress)),
            listOf(stepViewOf(StepLabel.Shell, "ls"), stepViewOf(StepLabel.Thinking))
                .map(::stepArgument),
        )
    }

    @Test
    fun aFailureReadsCalmOnceLaterStepsFixedIt() {
        val done = stepViewOf(StepLabel.Shell)
        val failed = done.copy(isError = true)

        assertEquals(
            listOf(
                UiText.Resource(R.string.agent_self_healed),
                UiText.Resource(R.string.agent_tool_call_failed),
                null,
            ),
            listOf(failed.copy(selfHealed = true), failed, done).map(::stepFailure),
        )
    }

    @Test
    fun theSummaryTellsHowLongTheReplyThoughtThenWhatEachToolDid() {
        assertEquals(
            listOf(
                UiText.Resource(R.string.agent_thought_duration, listOf("3.8s")),
                UiText.Resource(R.string.agent_summary_read, listOf("main.rs")),
                UiText.Resource(R.string.agent_summary_wrote, listOf("notes.md")),
                UiText.Resource(R.string.agent_summary_ran, listOf("cargo test")),
                UiText.Resource(R.string.agent_summary_searched_web),
                UiText.Resource(R.string.agent_summary_fetched_web),
                UiText.Raw("custom"),
            ),
            summaryParts(
                StepSummary(
                    thinking = ThinkingSummary(running = false, totalMs = 3_800),
                    actions =
                        listOf(
                            ToolAction.Read("main.rs"),
                            ToolAction.Wrote("notes.md"),
                            ToolAction.Ran("cargo test"),
                            ToolAction.SearchedWeb,
                            ToolAction.FetchedWeb,
                            ToolAction.Used("custom"),
                        ),
                )
            ),
        )
    }

    @Test
    fun thinkingReadsAsOngoingUntimedOrTimed() {
        assertEquals(
            listOf(
                listOf(UiText.Resource(R.string.agent_thinking_in_progress)),
                listOf(UiText.Resource(R.string.agent_thinking)),
                listOf(UiText.Resource(R.string.agent_thought_duration, listOf("1ms"))),
                emptyList(),
            ),
            listOf(
                    ThinkingSummary(running = true, totalMs = 1_000),
                    ThinkingSummary(running = false, totalMs = null),
                    ThinkingSummary(running = false, totalMs = 0),
                    null,
                )
                .map { summaryParts(StepSummary(thinking = it, actions = emptyList())) },
        )
    }
}
