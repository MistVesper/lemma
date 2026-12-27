package io.github.mistvesper.lemma.ui.agent

import android.content.ClipboardManager
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import io.github.mistvesper.lemma.surface.StepDetail
import io.github.mistvesper.lemma.surface.StepLabel
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

@RunWith(RobolectricTestRunner::class)
class StepDetailSheetTest {

    @get:Rule val compose = createComposeRule()

    private fun show(detail: StepDetail?) {
        compose.setContent {
            LemmaTheme {
                StepDetailSheet(
                    step = stepViewOf(StepLabel.Shell, "ls"),
                    detail = detail,
                    onDismiss = {},
                )
            }
        }
    }

    @Test
    fun commandOutputCopiesWhole() {
        val output = (1..400).joinToString("\n") { "line $it" }
        show(StepDetail.Output(output))

        compose.onNodeWithContentDescription("Copy").performClick()

        compose.onNodeWithContentDescription("Copied").assertIsDisplayed()
        val clipboard =
            RuntimeEnvironment.getApplication().getSystemService(ClipboardManager::class.java)
        assertEquals(output, clipboard.primaryClip?.getItemAt(0)?.text.toString())
    }

    @Test
    fun emptyOutputOffersNoCopy() {
        show(StepDetail.Output(""))

        compose.onNodeWithText("Step details").assertIsDisplayed()
        compose.onNodeWithContentDescription("Copy").assertDoesNotExist()
    }

    @Test
    fun aStepWithoutItsDetailYetShowsWhatItRuns() {
        show(null)

        compose.onNodeWithText("ls").assertIsDisplayed()
        compose.onNodeWithContentDescription("Copy").assertDoesNotExist()
    }
}
