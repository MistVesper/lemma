package io.github.mistvesper.lemma.ui.agent

import android.content.ClipboardManager
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import io.github.mistvesper.lemma.client.answeredFailure
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.surface.ClientFailure
import io.github.mistvesper.lemma.surface.TurnState
import io.github.mistvesper.lemma.surface.TurnView
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

@RunWith(RobolectricTestRunner::class)
class MessageListTest {

    @get:Rule val compose = createComposeRule()

    private val regenerated = mutableListOf<String>()

    private fun show(vararg turns: TurnView, canRegenerate: Boolean = true) {
        compose.setContent {
            LemmaTheme {
                MessageList(
                    turns = turns.toList(),
                    providers = emptyList(),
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
        compose.onNodeWithText("Connection failed, try again").assertIsDisplayed()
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

        compose.onNodeWithText("Generation stopped.").assertIsDisplayed()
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

        compose.onNodeWithText("Generation stopped.").assertIsDisplayed()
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
            turnViewOf("q3", TurnState.Done, replyViewOf("a3", "Third", "openai", "gpt-4o"))
                .copy(usage = used),
        )

        compose.onNodeWithText("gpt-4o").assertIsDisplayed()
        compose.onNodeWithText("1.2k in · 300 out").assertIsDisplayed()
    }

    @Test
    fun aReplyNamesItsProviderWhenTheProviderIsKnownAndNamed() {
        val reply = replyViewOf("a1", providerId = "openai")
        val named = sampleProvider("openai")
        val modeled = reply.copy(model = "gpt-4o")

        assertEquals(
            listOf(null, "gpt-4o", "gpt-4o", "openai · gpt-4o"),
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
