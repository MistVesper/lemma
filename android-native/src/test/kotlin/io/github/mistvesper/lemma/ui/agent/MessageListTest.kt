package io.github.mistvesper.lemma.ui.agent

import android.content.ClipboardManager
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.text.TextLayoutResult
import io.github.mistvesper.lemma.client.OPENAI_ENDPOINT
import io.github.mistvesper.lemma.client.answeredFailure
import io.github.mistvesper.lemma.client.sampleEndpointId
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.surface.ClientFailure
import io.github.mistvesper.lemma.surface.TurnState
import io.github.mistvesper.lemma.surface.TurnView
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
class MessageListTest {

    @get:Rule val compose = createComposeRule()

    private val regenerated = mutableListOf<String>()

    private fun show(
        vararg turns: TurnView,
        canRegenerate: Boolean = true,
        providers: List<Provider> = emptyList(),
    ) {
        compose.setContent {
            LemmaTheme {
                MessageList(
                    turns = turns.toList(),
                    providers = providers,
                    canRegenerate = canRegenerate,
                    onRegenerate = { regenerated += it },
                    onOpenStep = {},
                    onOpenCode = { _, _ -> },
                )
            }
        }
    }

    @Test
    fun aTurnThatLostTheEngineSaysThatTheConnectionFailed() {
        show(turnViewOf("q1", TurnState.Failed(ClientFailure.EngineDisconnected)))

        compose.onNodeWithText("q1").assertIsDisplayed()
        compose.onNodeWithText("Connection failed. Try again.").assertIsDisplayed()
        compose.onNodeWithText("Internal error").assertDoesNotExist()
        compose.onNodeWithContentDescription("Show details").assertDoesNotExist()
    }

    @Test
    fun aTurnTheEngineFailedInternallySaysSo() {
        val failure = answeredFailure(FailureReason.Internal, "db: closed")
        show(turnViewOf("q1", TurnState.Failed(failure), replyViewOf("a1", "Partial")))

        compose.onNodeWithText("Partial").assertIsDisplayed()
        compose.onNodeWithText("Internal error").assertIsDisplayed()
        compose.onNodeWithContentDescription("Show details").assertIsDisplayed()
    }

    @Test
    fun everyFinishedTurnCanBeAskedAgain() {
        show(
            turnViewOf("q1", TurnState.Done, replyViewOf("a1", "First")),
            turnViewOf("q2", TurnState.Aborted, replyViewOf("a2", "Second")),
            turnViewOf("q3", TurnState.Done, replyViewOf("a3", "Third")),
        )

        val buttons = compose.onAllNodesWithContentDescription("Regenerate")
        buttons.assertCountEquals(3)
        for (index in 0..2) buttons[index].performClick()

        assertEquals(setOf("q1", "q2", "q3"), regenerated.toSet())
    }

    @Test
    fun aStoppedReplyCopiesItsPartialTextAndCanBeAskedAgain() {
        show(turnViewOf("q1", TurnState.Aborted, replyViewOf("a1", "Partial")))

        compose.onNodeWithText("Generation stopped").assertIsDisplayed()
        compose.onNodeWithContentDescription("Copy").performClick()
        val clipboard =
            RuntimeEnvironment.getApplication().getSystemService(ClipboardManager::class.java)
        assertEquals("Partial", clipboard.primaryClip?.getItemAt(0)?.text.toString())
        compose.onNodeWithContentDescription("Regenerate").performClick()
        assertEquals(listOf("q1"), regenerated)
    }

    @Test
    fun aTurnStoppedBeforeItsReplyHasNothingToCopy() {
        show(turnViewOf("q1", TurnState.Aborted))

        compose.onNodeWithText("Generation stopped").assertIsDisplayed()
        compose.onNodeWithContentDescription("Copy").assertDoesNotExist()
        compose.onNodeWithContentDescription("Regenerate").assertIsDisplayed()
    }

    @Test
    fun noTurnCanBeAskedAgainWhileOneRuns() {
        show(
            turnViewOf("q1", TurnState.Done, replyViewOf("a1", "First")),
            canRegenerate = false,
        )

        compose.onNodeWithContentDescription("Copy").assertIsDisplayed()
        compose.onNodeWithContentDescription("Regenerate").assertDoesNotExist()
    }

    @Test
    fun aDoneTurnShowsTheTokensItUsedBesideItsModel() {
        val used = usageOf(input = 1_234, output = 300)
        show(
            turnViewOf("q1", TurnState.Aborted, replyViewOf("a1", "First")).copy(usage = used),
            turnViewOf("q2", TurnState.Done, replyViewOf("a2", "Second")),
            turnViewOf("q3", TurnState.Done, replyViewOf("a3", "Third", OPENAI_ENDPOINT, "gpt-4o"))
                .copy(usage = used),
        )

        compose.onNodeWithText("gpt-4o").assertIsDisplayed()
        compose.onNodeWithText("1.2k in · 300 out").assertIsDisplayed()
    }

    @Test
    fun aDoneTurnShowsItsFormattedDurationAndAnAbortedTurnOmitsIt() {
        val used = usageOf(input = 500, output = 120)
        show(
            turnViewOf("q1", TurnState.Aborted, replyViewOf("a1", "Cut", elapsedMs = 9_500L)),
            turnViewOf("q2", TurnState.Done, replyViewOf("a2", "No time")),
            turnViewOf("q3", TurnState.Done, replyViewOf("a3", "Fast", elapsedMs = 350L)),
            turnViewOf(
                    "q4",
                    TurnState.Done,
                    replyViewOf("a4", "Steady", OPENAI_ENDPOINT, "gpt-4o", elapsedMs = 4_000L),
                )
                .copy(usage = used),
            turnViewOf("q5", TurnState.Done, replyViewOf("a5", "Long", elapsedMs = 125_000L)),
            canRegenerate = false,
        )

        compose.onNodeWithText("9.5s").assertDoesNotExist()
        compose.onNodeWithText("350ms").assertIsDisplayed()
        compose.onNodeWithText("gpt-4o").assertIsDisplayed()
        compose.onNodeWithText("4.0s").assertIsDisplayed()
        compose.onNodeWithText("500 in · 120 out").assertIsDisplayed()
        compose.onNodeWithText("2m 05s").assertIsDisplayed()
    }

    @Test
    fun aDoneTurnWithOnlyDurationStillRendersItsFooterWithoutButtons() {
        show(
            turnViewOf("q1", TurnState.Done, replyViewOf("a1", "", elapsedMs = 4_000L)),
            canRegenerate = false,
        )

        compose.onNodeWithText("4.0s").assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = "w360dp-h640dp", fontScale = 1.25f)
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun aNarrowFooterCutsTheProviderBeforeTheModel() {
        showLongFooter()

        assertFalse(isCut("gpt-4o-mini"))
        assertFalse(isCut("4.0s"))
        assertFalse(isCut("1.2k in · 300 out"))
        assertTrue(isCut("· A provider with a long name"))
    }

    @Test
    @Config(qualifiers = "w320dp-h640dp", fontScale = 1.25f)
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun theNarrowestFooterStillShowsTheWholeModel() {
        showLongFooter()

        assertFalse(isCut("gpt-4o-mini"))
        assertTrue(isCut("1.2k in · 300 out"))
    }

    private fun showLongFooter() {
        val reply =
            replyViewOf("a1", "Hi", sampleEndpointId("relay"), "gpt-4o-mini", elapsedMs = 4_000L)
        show(
            turnViewOf("q1", TurnState.Done, reply).copy(usage = usageOf(1_234, 300)),
            providers = listOf(sampleProvider("relay", name = "A provider with a long name")),
        )
    }

    private fun isCut(text: String): Boolean {
        val layouts = mutableListOf<TextLayoutResult>()
        compose.onNodeWithText(text).performSemanticsAction(SemanticsActions.GetTextLayoutResult) {
            assertTrue(it(layouts))
        }
        return layouts.single().isLineEllipsized(0)
    }

    @Test
    fun aReplyNamesItsProviderWhenTheProviderIsKnownAndNamed() {
        val reply = replyViewOf("a1", endpointId = OPENAI_ENDPOINT)
        val named = sampleProvider("openai")
        val modeled = reply.copy(model = "gpt-4o")

        assertEquals(
            listOf(
                null,
                MessageSource("gpt-4o", null),
                MessageSource("gpt-4o", null),
                MessageSource("gpt-4o", "openai"),
            ),
            listOf(
                    reply to listOf(named),
                    modeled to emptyList(),
                    modeled to listOf(sampleProvider("openai", name = "")),
                    modeled to listOf(sampleProvider("other"), named),
                )
                .map { (reply, providers) -> messageSource(reply, providers) },
        )
    }
}
