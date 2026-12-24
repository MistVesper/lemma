package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.surface.StepLabel
import io.github.mistvesper.lemma.surface.StepSummary
import io.github.mistvesper.lemma.surface.ThinkingSummary
import io.github.mistvesper.lemma.surface.ToolAction
import kotlin.test.Test
import kotlin.test.assertEquals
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

class StepLabelsTest {

    @Test
    fun eachStepIsLabeledByItsVerb() {
        assertEquals(
            listOf(
                UiText.Resource(Res.string.agent_thinking),
                UiText.Resource(Res.string.agent_verb_read),
                UiText.Resource(Res.string.agent_verb_write),
                UiText.Resource(Res.string.agent_verb_bash),
                UiText.Resource(Res.string.agent_verb_search),
                UiText.Resource(Res.string.agent_verb_fetch),
                UiText.Raw("custom"),
            ),
            listOf(
                    StepLabel.Thinking,
                    StepLabel.Read,
                    StepLabel.Write,
                    StepLabel.Bash,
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
            listOf(UiText.Raw("ls"), UiText.Resource(Res.string.agent_thinking_in_progress)),
            listOf(stepViewOf(StepLabel.Bash, "ls"), stepViewOf(StepLabel.Thinking))
                .map(::stepArgument),
        )
    }

    @Test
    fun aFailureReadsCalmOnceLaterStepsFixedIt() {
        val done = stepViewOf(StepLabel.Bash)
        val failed = done.copy(isError = true)

        assertEquals(
            listOf(
                UiText.Resource(Res.string.agent_self_healed),
                UiText.Resource(Res.string.agent_tool_call_failed),
                null,
            ),
            listOf(failed.copy(selfHealed = true), failed, done).map(::stepFailure),
        )
    }

    @Test
    fun theSummaryTellsHowLongTheReplyThoughtThenWhatEachToolDid() {
        assertEquals(
            listOf(
                UiText.Resource(Res.string.agent_thought_duration, listOf("3.8s")),
                UiText.Resource(Res.string.agent_summary_read, listOf("main.rs")),
                UiText.Resource(Res.string.agent_summary_wrote, listOf("notes.md")),
                UiText.Resource(Res.string.agent_summary_ran, listOf("cargo test")),
                UiText.Resource(Res.string.agent_summary_searched_web),
                UiText.Resource(Res.string.agent_summary_fetched_web),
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
                listOf(UiText.Resource(Res.string.agent_thinking_in_progress)),
                listOf(UiText.Resource(Res.string.agent_thinking)),
                listOf(UiText.Resource(Res.string.agent_thought_duration, listOf("1ms"))),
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
