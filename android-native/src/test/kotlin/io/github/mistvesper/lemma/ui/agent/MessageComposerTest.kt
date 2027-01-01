package io.github.mistvesper.lemma.ui.agent

import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.click
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.core.WebSearchMode
import io.github.mistvesper.lemma.surface.ComposerControl
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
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

    private val taps = mutableListOf<String>()
    private val chosenModes = mutableListOf<WebSearchMode>()
    private var webSearchMode = WebSearchMode.TOOL
    private var builtinWebSearch = false

    private fun showRunningComposer(model: String = MODEL) {
        showComposer(model = model, turnRunning = true)
    }

    private fun showComposer(
        model: String = MODEL,
        turnRunning: Boolean = false,
        control: ComposerControl = ComposerControl.ACTIVE,
        enabled: Boolean = true,
    ) {
        compose.setContent {
            LemmaTheme {
                MessageComposer(
                    value = "Look at the tests first",
                    onValueChange = {},
                    control = control,
                    onTakeControl = { taps += "take over" },
                    turnRunning = turnRunning,
                    hasModel = true,
                    onSend = { taps += "send" },
                    onSteer = {},
                    onStop = null,
                    modelLabel = model,
                    modelProtocolBadge = BADGE,
                    webSearchMode = webSearchMode,
                    builtinWebSearch = builtinWebSearch,
                    onWebSearchModeChange = { chosenModes += it },
                    onOpenRequestParams = { taps += "params" },
                    onOpenModelPicker = { taps += "model" },
                    onSetUpProvider = null,
                    focusRequester = focusRequester,
                    enabled = enabled,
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
            assertTrue(it(layouts))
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

    @Test
    fun aDisabledComposerShowsItsTextButTakesAndSendsNone() {
        showComposer(control = ComposerControl.OBSERVING, enabled = false)

        compose.onNodeWithText("Look at the tests first").assertIsDisplayed()
        compose.onNode(hasSetTextAction()).assertDoesNotExist()
        compose.onNodeWithContentDescription("Send").assertIsNotEnabled()
        compose.onNodeWithText("Take over").assertDoesNotExist()
    }

    @Test
    fun aLockedComposerIsTakenOverByATapAnywhereAndItsButtonStandsInTheCorner() {
        showComposer(control = ComposerControl.OBSERVING)

        val button = compose.onNodeWithText("Take over", useUnmergedTree = true).getBoundsInRoot()
        val hint =
            compose.onNodeWithText("Controlled elsewhere", useUnmergedTree = true).getBoundsInRoot()
        val send = compose.onNodeWithContentDescription("Send").getBoundsInRoot()
        assertTrue(hint.right <= button.left)
        assertTrue(button.right in send.left..send.right)
        assertTrue(button.top >= send.top && button.bottom <= send.bottom)

        compose.onNodeWithText("Take over").performTouchInput {
            click(topLeft + percentOffset(0.1f, 0.1f))
        }

        assertEquals(listOf("take over"), taps)
    }

    @Test
    fun aComposerThatIsBeingTakenOverTakesNoTaps() {
        showComposer(control = ComposerControl.TAKING_CONTROL)

        compose.onNodeWithText("Controlled elsewhere").assertDoesNotExist()
        compose.onNodeWithText("Taking over…").assertIsNotEnabled()
        val model = compose.onNodeWithText(MODEL, useUnmergedTree = true).getBoundsInRoot()
        compose.onRoot().performTouchInput {
            click(Offset(model.left.toPx() + 1f, (model.top.toPx() + model.bottom.toPx()) / 2))
        }

        assertEquals(emptyList(), taps)
    }

    @Test
    fun plusMenuShowsWebSearchModesUnavailableCaptionAndRequestParamsShortcut() {
        webSearchMode = WebSearchMode.TOOL
        builtinWebSearch = false
        showComposer()

        compose.onNodeWithContentDescription("More options").performClick()
        compose.onNodeWithText("Web search & fetch").assertIsDisplayed()
        compose.onNodeWithText("Model built-in").assertIsNotEnabled()
        compose.onNodeWithText("This model doesn't support built-in search").assertIsDisplayed()
        compose.onNodeWithText("Off").performClick()
        assertEquals(listOf(WebSearchMode.OFF), chosenModes)

        compose.onNodeWithContentDescription("More options").performClick()
        compose.onNodeWithText("Request parameters").performClick()
        assertEquals(listOf("params"), taps)
    }
}
