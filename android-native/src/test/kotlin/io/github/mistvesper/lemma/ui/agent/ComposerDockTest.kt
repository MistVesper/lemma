package io.github.mistvesper.lemma.ui.agent

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import io.github.mistvesper.lemma.client.OPENAI_ENDPOINT
import io.github.mistvesper.lemma.client.answeredFailure
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.surface.DockView
import io.github.mistvesper.lemma.surface.FailedTurn
import io.github.mistvesper.lemma.surface.FailureAction
import io.github.mistvesper.lemma.surface.ModelChoice
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w320dp-h640dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ComposerDockTest {

    @get:Rule val compose = createComposeRule()

    private val calls = mutableListOf<String>()

    private fun showFailedTurn(model: String, vararg actions: FailureAction) {
        val turn =
            FailedTurn(
                questionId = "q1",
                failure = answeredFailure(FailureReason.ProviderFailure),
                actions = actions.toList(),
                model = ModelChoice(OPENAI_ENDPOINT, model),
            )
        compose.setContent {
            LemmaTheme {
                ComposerDock(
                    dock = DockView.TurnFailed(turn),
                    model = model,
                    onRestore = {},
                    onRetry = { calls += "retry $it" },
                    onSwitchModel = { calls += "switch" },
                    onOpenEndpoint = { calls += "open $it" },
                    onNewSession = {},
                )
            }
        }
    }

    @Test
    fun aLongModelNameLeavesRoomForTheOtherActions() {
        val model = "m".repeat(65)
        showFailedTurn(
            model,
            FailureAction.RETRY,
            FailureAction.SWITCH_MODEL,
            FailureAction.OPEN_PROVIDER_SETTINGS,
        )
        val root = compose.onRoot().getBoundsInRoot()
        val actions = listOf("Retry with $model", "Switch model", "Open provider settings")

        for (action in actions) {
            val bounds = compose.onNodeWithText(action).assertIsDisplayed().getBoundsInRoot()
            assertTrue(bounds.left >= root.left && bounds.right <= root.right, action)
            compose.onNode(hasText(action)).performClick()
        }
        val heights = actions.map {
            val bounds = compose.onNodeWithText(it).getBoundsInRoot()
            bounds.bottom - bounds.top
        }
        assertEquals(1, heights.distinct().size, "every action takes one line")
        assertEquals(listOf("retry q1", "switch", "open $OPENAI_ENDPOINT"), calls)
    }
}
