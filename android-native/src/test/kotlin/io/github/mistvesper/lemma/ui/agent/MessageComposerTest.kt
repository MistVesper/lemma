package io.github.mistvesper.lemma.ui.agent

import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.surface.ComposerControl
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val MODEL = "A model with a very long display name"
private const val BADGE = "Chat Completions"

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class MessageComposerTest {

    @get:Rule val compose = createComposeRule()

    private val focusRequester = FocusRequester()

    private fun showRunningComposer(model: String = MODEL) {
        compose.setContent {
            LemmaTheme {
                MessageComposer(
                    value = "Look at the tests first",
                    onValueChange = {},
                    control = ComposerControl.ACTIVE,
                    onTakeControl = {},
                    turnRunning = true,
                    hasModel = true,
                    onSend = {},
                    onSteer = {},
                    onStop = null,
                    modelLabel = model,
                    modelProtocolBadge = BADGE,
                    onOpenModelPicker = {},
                    onSetUpProvider = null,
                    focusRequester = focusRequester,
                    header = {},
                )
            }
        }
    }

    private fun isCut(text: String): Boolean {
        val layouts = mutableListOf<TextLayoutResult>()
        compose.onNodeWithText(text, useUnmergedTree = true).performSemanticsAction(
            SemanticsActions.GetTextLayoutResult
        ) {
            it(layouts)
        }
        return layouts.single().let { it.size.width < it.multiParagraph.maxIntrinsicWidth.toInt() }
    }

    private fun assertTheFooterFits() {
        val root = compose.onRoot().getBoundsInRoot()
        val model = compose.onNodeWithText(MODEL, useUnmergedTree = true).assertIsDisplayed()
        val badge = compose.onNodeWithText(BADGE, useUnmergedTree = true).assertIsDisplayed()
        val steer = compose.onNodeWithText("Steer").assertIsDisplayed().getBoundsInRoot()
        val send = compose.onNodeWithContentDescription("Follow up").getBoundsInRoot()

        assertTrue(isCut(MODEL))
        assertFalse(isCut(BADGE))
        assertTrue(model.getBoundsInRoot().right <= badge.getBoundsInRoot().left)
        assertTrue(badge.getBoundsInRoot().right <= steer.left)
        assertTrue(steer.right <= send.left && send.right <= root.right)
        assertTrue(send.right - send.left >= 40.dp)
    }

    @Test
    @Config(qualifiers = "w360dp-h640dp")
    fun aLongModelNameIsCutBeforeItsBadgeAndTheActions() {
        showRunningComposer()

        assertTheFooterFits()
    }

    @Test
    @Config(qualifiers = "w320dp-h640dp", fontScale = 1.25f)
    fun theNarrowestFooterStillShowsTheBadgeAndTheActions() {
        showRunningComposer()

        assertTheFooterFits()
    }

    @Test
    @Config(qualifiers = "w360dp-h640dp")
    fun aShortModelNameShowsWholeBesideItsBadge() {
        showRunningComposer(model = "gpt-5.4-mini")

        assertFalse(isCut("gpt-5.4-mini"))
        assertFalse(isCut(BADGE))
    }
}
