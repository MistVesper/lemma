package io.github.mistvesper.lemma.e2e

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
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
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.LocalViewModelStoreOwner
import io.github.mistvesper.lemma.App
import io.github.mistvesper.lemma.NativeGraphicsRule
import io.github.mistvesper.lemma.client.sampleModel
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.CreateProviderRequest
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.data.inMemoryPreferences
import io.github.mistvesper.lemma.network.AndroidEngineOpener
import kotlin.io.path.exists
import kotlin.io.path.readText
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
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * Journeys through the whole app over the real engine and a scripted loopback vendor. Instrumenting
 * this package gives them a Robolectric sandbox of their own, so their windows do not make the
 * captures of other test classes empty.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(
    qualifiers = "w411dp-h891dp-xhdpi",
    instrumentedPackages = ["io.github.mistvesper.lemma.e2e"],
)
class AndroidJourneysTest {

    @get:Rule(order = 0) val nativeGraphics = NativeGraphicsRule()
    @get:Rule(order = 1) val dataDir = TemporaryFolder()
    @get:Rule(order = 2) val compose = createComposeRule()

    private val gated = replyScript("gated-reply")
    private val stopped = replyScript("stopped-reply")
    private val plain = replyScript("plain-reply")
    private val vendor = ScriptedVendor(listOf(gated, stopped, plain))
    @get:Rule(order = 3) val recorder = JourneyRecorder(compose, vendor)
    private var launch by mutableStateOf<AppLaunch?>(null)

    @BeforeTest
    fun openTheAppWithAProvider() {
        vendor.start()
        val first = AppLaunch(dataDir.root.path)
        runBlocking { first.engineOpener.open().createProvider(vendorProvider()) }
        launch = first
        compose.setContent {
            launch?.let { current ->
                key(current) {
                    CompositionLocalProvider(LocalViewModelStoreOwner provides current) {
                        App(current.settings, current.engineOpener)
                    }
                }
            }
        }
        waitFor(hasText(MODEL_ID))
    }

    @AfterTest
    fun closeTheEngineAndVendor() {
        launch?.close()
        vendor.close()
    }

    /** @feature:turn.send */
    @Test
    fun aReplyStreamsAndIsTheSameOnceTheSessionIsReopened() {
        recorder.step("stream-at-gate", "Stream the first half of the reply") {
            send(gated.prompt)
            waitForGate("mid-reply")
            waitFor(hasText(gated.textBeforeGate))
            compose.onNodeWithText(gated.textBeforeGate).assertIsDisplayed()
        }

        recorder.step("complete-reply", "Complete the reply") {
            vendor.release("mid-reply")
            waitFor(hasText(gated.fullText))
            waitForTurnEnd()
        }

        recorder.step("complete-and-reopen", "Reopen the session from the list") {
            openNewSession()
            compose.onNodeWithText(gated.fullText).assertDoesNotExist()
            openSession(gated.prompt)
            waitFor(hasText(gated.fullText))
            compose.onNodeWithText(gated.fullText).assertIsDisplayed()
        }

        val request = vendor.requests.single()
        assertEquals(MODEL_ID, request.getString("model"))
        assertTrue(request.getBoolean("stream"))
        assertContains(request.lastUserContent(), gated.prompt)
    }

    /** @feature:turn.stop */
    @Test
    fun aStoppedReplyStaysCutAndTheSessionTakesTheNextMessage() {
        val lateText = hasText(stopped.textAfterGate.trim(), substring = true)
        recorder.step("stream-at-gate", "Stream the first half of the reply") {
            send(stopped.prompt)
            waitForGate("before-stop")
            waitFor(hasText(stopped.textBeforeGate))
        }

        recorder.step("stop-mid-stream", "Stop the running turn") {
            compose.onNodeWithContentDescription("Stop").performClick()
            waitFor(hasText("Generation stopped"))
            waitForTurnEnd()
            vendor.release("before-stop")
        }

        recorder.step("send-after-stop", "Send the next message") {
            send(plain.prompt)
            waitFor(hasText(plain.fullText))
            waitForTurnEnd()
            compose.onNodeWithText(plain.fullText).assertIsDisplayed()
            compose.onNodeWithText("Generation stopped").assertExists()
            compose.onNode(lateText).assertDoesNotExist()
        }
    }

    /** @feature:session.list */
    @Test
    fun aTurnKeepsStreamingWhileANewSessionIsOpen() {
        recorder.step("stream-at-gate", "Stream the first half of the reply") {
            send(gated.prompt)
            waitForGate("mid-reply")
            waitFor(hasText(gated.textBeforeGate))
        }

        recorder.step("stream-in-background-session", "Open a new session meanwhile") {
            openNewSession()
            compose.onNodeWithText("How can I help you today?").assertIsDisplayed()
            compose.onNodeWithText(gated.textBeforeGate).assertDoesNotExist()
        }

        recorder.step(
            "return-to-streamed-session",
            "Return to the first session and its complete reply",
        ) {
            vendor.release("mid-reply")
            openSession(gated.prompt)
            waitFor(hasText(gated.fullText))
            waitForTurnEnd()
            compose.onNodeWithText(gated.fullText).assertIsDisplayed()
        }
    }

    /** @feature:session.draft */
    @Test
    fun theReplyAndTheUnsentDraftAreRestoredAfterARelaunch() {
        recorder.step("complete-reply", "Complete the reply") {
            send(plain.prompt)
            waitFor(hasText(plain.fullText))
            waitForTurnEnd()
        }

        recorder.step("save-draft", "Type a draft until it is stored") {
            compose.onNode(hasSetTextAction()).performTextInput(DRAFT)
            waitForStoredDraft()
        }

        recorder.step("restore-draft", "Relaunch and find the reply and the draft") {
            relaunch()
            openSession(plain.prompt)
            waitFor(hasText(plain.fullText))
            compose.onNodeWithText(plain.fullText).assertIsDisplayed()
            val restoredDraft = hasSetTextAction() and hasText(DRAFT)
            waitFor(restoredDraft)
            compose.onNode(restoredDraft).assertIsDisplayed()
        }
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
        waitFor(hasText(title))
        compose.onNodeWithText(title).performClick()
    }

    private fun waitForStoredDraft() {
        val drafts = dataDir.root.toPath().resolve("drafts.json")
        compose.waitUntil(TIMEOUT_MILLIS) {
            compose.waitForIdle()
            drafts.exists() && DRAFT in drafts.readText()
        }
    }

    /** Ends the running launch and starts another one over the same data directory. */
    private fun relaunch() {
        compose.runOnIdle {
            launch?.close()
            launch = AppLaunch(dataDir.root.path)
        }
        waitFor(hasText(MODEL_ID))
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

    /** One run of the app over [dataDir], sharing no memory with other runs. */
    private class AppLaunch(dataDir: String) : ViewModelStoreOwner, AutoCloseable {
        override val viewModelStore = ViewModelStore()
        val settings = SettingsRepository(inMemoryPreferences())
        val engineOpener = AndroidEngineOpener(dataDir, installPlatformVerifier = {})

        override fun close() {
            viewModelStore.clear()
            runBlocking { engineOpener.close() }
        }
    }

    private companion object {
        const val DRAFT = "Ask about the evening tide"
        const val MODEL_ID = "journey-model"
        const val TIMEOUT_MILLIS = 15_000L
    }
}
