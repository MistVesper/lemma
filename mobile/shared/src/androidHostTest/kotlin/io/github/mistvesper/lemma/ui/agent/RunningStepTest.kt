package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.i18n.UiText
import kotlin.test.Test
import kotlin.test.assertEquals
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.agent_reconnecting
import lemma.mobile.shared.generated.resources.agent_running_tool
import lemma.mobile.shared.generated.resources.agent_thinking_in_progress

class RunningStepTest {

    private val thinking = UiText.Resource(Res.string.agent_thinking_in_progress)

    private fun step(id: String, toolName: String?, running: Boolean) =
        TurnStep(id, toolName, "", null, null, running, StepDetail.Output(""))

    private val steps =
        listOf(
            step("t1", null, running = true),
            step("c1", "read_file", running = false),
            step("c2", "bash", running = true),
            step("c3", "web_fetch", running = true),
        )

    @Test
    fun theStepNamesTheFirstRunningToolElseThinking() {
        assertEquals(
            listOf(
                UiText.Resource(Res.string.agent_running_tool, listOf("bash")),
                thinking,
                thinking,
            ),
            listOf(steps, steps.take(2), emptyList()).map { runningStep(it, false) },
        )
    }

    @Test
    fun aBrokenStreamShowsReconnectingStatus() {
        assertEquals(UiText.Resource(Res.string.agent_reconnecting), runningStep(steps, true))
    }
}
