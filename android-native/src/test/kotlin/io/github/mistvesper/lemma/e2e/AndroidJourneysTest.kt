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

/** Journeys through the whole app over the real engine and a scripted loopback vendor. */
@RunWith(RobolectricTestRunner::class)
class AndroidJourneysTest {

    @get:Rule(order = 0) val dataDir = TemporaryFolder()
    @get:Rule(order = 1) val compose = createComposeRule()

    private val gated = replyScript("gated-reply")
    private val stopped = replyScript("stopped-reply")
    private val plain = replyScript("plain-reply")
    private val vendor = ScriptedVendor(listOf(gated, stopped, plain))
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

    /** @feature:session.draft */
    @Test
    fun theReplyAndTheUnsentDraftAreRestoredAfterARelaunch() {
        send(plain.prompt)
        waitFor(hasText(plain.fullText))
        waitForTurnEnd()

        compose.onNode(hasSetTextAction()).performTextInput(DRAFT)
        waitForStoredDraft()
        relaunch()

        openSession(plain.prompt)
        waitFor(hasText(plain.fullText))
        compose.onNodeWithText(plain.fullText).assertIsDisplayed()
        val restoredDraft = hasSetTextAction() and hasText(DRAFT)
        waitFor(restoredDraft)
        compose.onNode(restoredDraft).assertIsDisplayed()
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
