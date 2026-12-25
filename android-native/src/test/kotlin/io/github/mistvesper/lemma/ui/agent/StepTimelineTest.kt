package io.github.mistvesper.lemma.ui.agent

import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import io.github.mistvesper.lemma.surface.StepLabel
import io.github.mistvesper.lemma.surface.StepSummary
import io.github.mistvesper.lemma.surface.StepView
import io.github.mistvesper.lemma.surface.ToolAction
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class StepTimelineTest {

    @get:Rule val compose = createComposeRule()

    private val passed = stepViewOf(StepLabel.Read, "main.rs")
    private val failed = stepViewOf(StepLabel.Shell, "date").copy(id = "a1:1", isError = true)

    private fun show(vararg steps: StepView) {
        val summary = StepSummary(thinking = null, actions = listOf(ToolAction.Ran("date")))
        compose.setContent {
            LemmaTheme { StepTimeline(steps.toList(), summary, key = "q1", onOpenStep = {}) }
        }
    }

    @Test
    fun aCollapsedTimelineTellsThatAStepFailedUntilItsRowsDo() {
        show(passed, failed)
        val header = compose.onNode(hasText("2 steps") and hasClickAction())

        compose.onNode(hasText("2 steps") and hasText("Failed")).assertIsDisplayed()

        header.performClick()
        compose.onNode(hasText("2 steps") and hasText("Failed")).assertDoesNotExist()
        compose.onAllNodesWithText("Failed").assertCountEquals(1)

        header.performClick()
        compose.onNode(hasText("2 steps") and hasText("Failed")).assertIsDisplayed()
    }

    @Test
    fun aCollapsedTimelineStaysCalmOnceTheFailureIsFixed() {
        show(failed.copy(selfHealed = true), passed)

        compose.onNodeWithText("2 steps").assertIsDisplayed()
        compose.onNodeWithText("Failed").assertDoesNotExist()
    }
}
