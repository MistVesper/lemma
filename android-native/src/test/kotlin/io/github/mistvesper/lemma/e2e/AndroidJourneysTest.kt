package io.github.mistvesper.lemma.e2e

import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import io.github.mistvesper.lemma.App
import io.github.mistvesper.lemma.client.sampleModel
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.CreateProviderRequest
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.data.inMemoryPreferences
import io.github.mistvesper.lemma.network.AndroidEngineOpener
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertContains
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** Journeys through the whole app over the real engine and a scripted loopback vendor. */
@RunWith(RobolectricTestRunner::class)
class AndroidJourneysTest {

    @get:Rule(order = 0) val dataDir = TemporaryFolder()
    @get:Rule(order = 1) val compose = createComposeRule()

    private val gated = replyScript("gated-reply")
    private val stopped = replyScript("stopped-reply")
    private val plain = replyScript("plain-reply")
    private val vendor = ScriptedVendor(listOf(gated, stopped, plain))
    private lateinit var engineOpener: AndroidEngineOpener

    @BeforeTest
    fun openTheAppWithAProvider() {
        vendor.start()
        engineOpener = AndroidEngineOpener(dataDir.root.path, installPlatformVerifier = {})
        runBlocking { engineOpener.open().createProvider(vendorProvider()) }
        compose.setContent { App(SettingsRepository(inMemoryPreferences()), engineOpener) }
        waitFor(hasText(MODEL_ID))
    }

    @AfterTest
    fun closeTheEngineAndVendor() {
        runBlocking { engineOpener.close() }
        vendor.close()
    }

    /** @feature:turn.send */
    @Test
    fun aReplyStreamsAndIsTheSameOnceTheSessionIsReopened() {
        send(gated.prompt)
        waitForGate("mid-reply")
        waitFor(hasText(gated.textBeforeGate))
        compose.onNodeWithText(gated.textBeforeGate).assertIsDisplayed()

        vendor.release("mid-reply")
        waitFor(hasText(gated.fullText))
        waitForTurnEnd()

        openNewSession()
        compose.onNodeWithText(gated.fullText).assertDoesNotExist()
        openSession(gated.prompt)
        waitFor(hasText(gated.fullText))
        compose.onNodeWithText(gated.fullText).assertIsDisplayed()

        val request = vendor.requests.single()
        assertEquals(MODEL_ID, request.getString("model"))
        assertTrue(request.getBoolean("stream"))
        assertContains(request.lastUserContent(), gated.prompt)
    }

    /** @feature:turn.stop */
    @Test
    fun aStoppedReplyStaysCutAndTheSessionTakesTheNextMessage() {
        val lateText = hasText(stopped.textAfterGate.trim(), substring = true)
        send(stopped.prompt)
        waitForGate("before-stop")
        waitFor(hasText(stopped.textBeforeGate))

        compose.onNodeWithContentDescription("Stop").performClick()
        waitFor(hasText("Generation stopped."))
        waitForTurnEnd()
        vendor.release("before-stop")

        send(plain.prompt)
        waitFor(hasText(plain.fullText))
        waitForTurnEnd()
        compose.onNodeWithText(plain.fullText).assertIsDisplayed()
        compose.onNodeWithText("Generation stopped.").assertExists()
        compose.onNode(lateText).assertDoesNotExist()
    }

    /** @feature:session.list */
    @Test
    fun aTurnKeepsStreamingWhileANewSessionIsOpen() {
        send(gated.prompt)
        waitForGate("mid-reply")
        waitFor(hasText(gated.textBeforeGate))

        openNewSession()
        compose.onNodeWithText("How can I help you today?").assertIsDisplayed()
        compose.onNodeWithText(gated.textBeforeGate).assertDoesNotExist()

        vendor.release("mid-reply")
        openSession(gated.prompt)
        waitFor(hasText(gated.fullText))
        waitForTurnEnd()
        compose.onNodeWithText(gated.fullText).assertIsDisplayed()
    }

    private fun send(text: String) {
        compose.onNode(hasSetTextAction()).performTextInput(text)
        compose.onNodeWithContentDescription("Send").performClick()
    }

    private fun openNewSession() {
        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNodeWithText("New session").performClick()
    }

    /** Opens the listed session titled [title] from the view of a new session. */
    private fun openSession(title: String) {
        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNodeWithText(title).performClick()
    }

    /** Waits for the gate [name] while running the main looper, on which the app sends. */
    private fun waitForGate(name: String) {
        compose.waitUntil(TIMEOUT_MILLIS) {
            compose.waitForIdle()
            vendor.hasReached(name)
        }
    }

    /** Waits until the button of the composer sends again. */
    private fun waitForTurnEnd() = waitFor(hasContentDescription("Send"))

    private fun waitFor(matcher: SemanticsMatcher) {
        compose.waitUntil(TIMEOUT_MILLIS) {
            compose.onAllNodes(matcher).fetchSemanticsNodes().isNotEmpty()
        }
    }

    private fun vendorProvider() =
        CreateProviderRequest(
            identifier = "journey-vendor",
            name = "Journey vendor",
            apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
            baseUrl = vendor.baseUrl,
            apiKey = "sk-journey",
            apiPath = "",
            modelsPath = "",
            models = listOf(sampleModel(MODEL_ID)),
        )

    private companion object {
        const val MODEL_ID = "journey-model"
        const val TIMEOUT_MILLIS = 15_000L
    }
}
