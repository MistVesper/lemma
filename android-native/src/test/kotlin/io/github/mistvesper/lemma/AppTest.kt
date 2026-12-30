package io.github.mistvesper.lemma

import android.content.ComponentName
import android.view.WindowManager
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasProgressBarRangeInfo
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.unit.width
import androidx.test.core.app.ApplicationProvider
import androidx.test.espresso.Espresso
import io.github.mistvesper.lemma.client.FakeEngineOpener
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.OPENAI_ENDPOINT
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.failure
import io.github.mistvesper.lemma.client.generalFailure
import io.github.mistvesper.lemma.client.sampleMessage
import io.github.mistvesper.lemma.client.sampleMessageTree
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.sampleSession
import io.github.mistvesper.lemma.client.sampleSessionListFrame
import io.github.mistvesper.lemma.client.withText
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.MessageStatus
import io.github.mistvesper.lemma.data.LanguagePreference
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.data.ThemePreference
import io.github.mistvesper.lemma.data.inMemoryPreferences
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.CompletableDeferred
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class AppTest {

    @get:Rule val compose = createComposeRule()

    private val settings = SettingsRepository(inMemoryPreferences())
    private val client = FakeLemmaApi()
    private val backGesture = BackGesture(compose)

    /** The title of the settings page, which the drawer item of the same name leads to. */
    private val settingsTitle = hasText("Settings") and !hasClickAction()

    @Test
    fun opensIntoSessionAndNavigatesSettings() {
        val opening = CompletableDeferred<Unit>()
        val engineOpener =
            FakeEngineOpener(client).apply {
                onOpen = {
                    opening.await()
                    client
                }
            }
        compose.setContent { App(settings, engineOpener) }

        compose.onNode(hasProgressBarRangeInfo(ProgressBarRangeInfo.Indeterminate)).assertExists()
        opening.complete(Unit)
        compose.onNodeWithContentDescription("Show sessions").assertIsDisplayed()
        compose.onNodeWithText("Set up a model to start").assertIsDisplayed()

        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNodeWithText("Settings").performClick()
        compose.onNode(settingsTitle).assertIsDisplayed()

        compose.onNodeWithText("Appearance").performClick()
        compose.onNodeWithText("Dark").performClick()
        compose.onNodeWithText("Dark").assertIsSelected()
        assertEquals(ThemePreference.Dark, settings.theme.value)

        compose.onNodeWithText("中文").performScrollTo().performClick()
        compose.onNodeWithText("外观").assertIsDisplayed()
        assertEquals(LanguagePreference.Chinese, settings.language.value)
        compose.onNodeWithText("English").performScrollTo().performClick()
        compose.onNodeWithText("Appearance").assertIsDisplayed()
        assertEquals(LanguagePreference.English, settings.language.value)

        compose.onNodeWithContentDescription("Back").performClick()
        compose.onNode(hasText("Appearance") and hasText("Dark")).assertIsDisplayed()
        compose.onNodeWithText("AI providers").performClick()
        compose.onNodeWithText("No providers yet").assertIsDisplayed()
        compose.onNodeWithContentDescription("Back").performClick()
        compose.onNodeWithText("Web search & fetch").performClick()
        compose.onNodeWithText("Backends").assertIsDisplayed()
        compose.onNodeWithContentDescription("Back").performClick()
        compose.onNodeWithText("Environment").performScrollTo().performClick()
        compose.onNodeWithText("Extra PATH directories").assertIsDisplayed()
        compose.onNodeWithContentDescription("Back").performClick()
        compose.onNodeWithContentDescription("Back").performClick()
        compose.onNodeWithContentDescription("Show sessions").assertIsDisplayed()
    }

    @Test
    fun systemBackReturnsFromAPageAndOnlyLeavesTheAppFromTheSession() {
        var backsAtRoot = 0
        compose.setContent {
            App(settings, FakeEngineOpener(client), onBackAtRoot = { backsAtRoot++ })
        }

        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNodeWithText("Settings").performClick()
        compose.onNodeWithText("Appearance").assertIsDisplayed()
        Espresso.pressBack()
        compose.onNodeWithContentDescription("Show sessions").assertIsDisplayed()
        assertEquals(0, backsAtRoot)

        Espresso.pressBack()
        compose.onNodeWithContentDescription("Show sessions").assertIsDisplayed()
        assertEquals(1, backsAtRoot)
    }

    @Test
    fun aRecreatedActivityKeepsTheOpenPageAndThePagesBelowIt() {
        val restoration = StateRestorationTester(compose)
        restoration.setContent { App(settings, FakeEngineOpener(client)) }

        for ((page, content) in
            listOf("Appearance" to "Dark", "AI providers" to "No providers yet")) {
            compose.onNodeWithContentDescription("Show sessions").performClick()
            compose.onNodeWithText("Settings").performClick()
            compose.onNodeWithText(page).performClick()
            compose.onNode(settingsTitle).assertDoesNotExist()

            restoration.emulateSavedInstanceStateRestore()

            compose.onNodeWithText(content).assertIsDisplayed()
            Espresso.pressBack()
            compose.onNode(settingsTitle).assertIsDisplayed()
            Espresso.pressBack()
            compose.onNodeWithContentDescription("Show sessions").assertIsDisplayed()
        }
    }

    private fun openSettings() {
        compose.setContent {
            backGesture.Source()
            App(settings, FakeEngineOpener(client))
        }
        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNodeWithText("Settings").performClick()
        compose.onNodeWithText("Appearance").assertIsDisplayed()
    }

    @Test
    fun aPageFollowsTheBackGestureInProportionAndLeavesOnceItCompletes() {
        openSettings()
        val title = compose.onNode(settingsTitle)
        val rest = title.getUnclippedBoundsInRoot().left
        val pageWidth = compose.onRoot().getBoundsInRoot().width

        backGesture.swipeTo(0.5f)
        val moved = title.getUnclippedBoundsInRoot().left - rest
        assertEquals((pageWidth / 5 * 0.5f).value, moved.value, absoluteTolerance = 1f)
        compose.onNodeWithContentDescription("Show sessions").assertExists()

        backGesture.complete()
        title.assertDoesNotExist()
        compose.onNodeWithContentDescription("Show sessions").assertIsDisplayed()
    }

    @Test
    fun aCancelledBackGestureReturnsThePageToItsPlace() {
        openSettings()
        val title = compose.onNode(settingsTitle)
        val rest = title.getUnclippedBoundsInRoot().left

        backGesture.swipeTo(0.5f)
        backGesture.cancel()

        assertEquals(rest, title.assertIsDisplayed().getUnclippedBoundsInRoot().left)
        compose.onNodeWithContentDescription("Show sessions").assertDoesNotExist()
    }

    @Test
    fun backWhileAPageStillOpensReturnsToTheSession() {
        client.onListProviders = { listOf(sampleProvider("openai", "gpt-4o")) }
        var backsAtRoot = 0
        compose.setContent {
            App(settings, FakeEngineOpener(client), onBackAtRoot = { backsAtRoot++ })
        }
        compose.onNodeWithText("gpt-4o").performClick()
        compose.onNodeWithText("Manage providers").assertIsDisplayed()

        compose.mainClock.autoAdvance = false
        compose.onNodeWithText("Manage providers").performClick()
        compose.mainClock.advanceTimeByFrame()
        compose.mainClock.advanceTimeByFrame()
        compose.onNodeWithText("AI providers").assertExists()
        compose.onNodeWithContentDescription("Show sessions").assertExists()
        Espresso.pressBack()
        compose.mainClock.autoAdvance = true

        compose.onNodeWithText("AI providers").assertDoesNotExist()
        compose.onNodeWithContentDescription("Show sessions").assertIsDisplayed()
        assertEquals(0, backsAtRoot)
    }

    @Test
    fun backWhileTheDrawerStillClosesLeavesTheOpenedPage() {
        var backsAtRoot = 0
        compose.setContent {
            App(settings, FakeEngineOpener(client), onBackAtRoot = { backsAtRoot++ })
        }
        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNodeWithText("Settings").assertIsDisplayed()

        compose.mainClock.autoAdvance = false
        compose.onNodeWithText("Settings").performClick()
        repeat(2) { compose.mainClock.advanceTimeByFrame() }
        compose.onNodeWithText("Appearance").assertExists()
        Espresso.pressBack()
        compose.mainClock.autoAdvance = true

        compose.onNodeWithText("Appearance").assertDoesNotExist()
        compose.onNodeWithContentDescription("Show sessions").assertIsDisplayed()
        assertEquals(0, backsAtRoot)
    }

    @Test
    fun aKeyFailureOpensThePageOfItsEndpointAndBackReturnsToTheSession() {
        client.onListProviders = { listOf(sampleProvider("openai", "gpt-4o")) }
        client.onListMessages = {
            sampleMessageTree(
                listOf(
                    sampleMessage("q1", MessageRole.USER).withText("Hi"),
                    sampleMessage("a1", MessageRole.ASSISTANT, OPENAI_ENDPOINT, "gpt-4o", "q1")
                        .copy(
                            status = MessageStatus.ERROR,
                            failure = failure(FailureReason.ApiKeyInvalid),
                        ),
                ),
                leafId = "a1",
            )
        }
        client.sessionFrames.trySend(sampleSessionListFrame(sampleSession("trip", "Trip")))
        compose.setContent { App(settings, FakeEngineOpener(client)) }
        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNodeWithText("Trip").performClick()
        compose.waitUntil {
            compose.onAllNodesWithText("Open provider settings").fetchSemanticsNodes().isNotEmpty()
        }

        compose.onNodeWithText("Open provider settings").performClick()
        compose.onNodeWithText(OPENAI_ENDPOINT).assertIsDisplayed()

        Espresso.pressBack()
        compose.onNodeWithText("Open provider settings").assertIsDisplayed()
    }

    @Test
    fun aFailedEngineStartShowsRetryAndRecovers() {
        var fail = true
        val engineOpener =
            FakeEngineOpener(client).apply {
                onOpen = {
                    if (fail) throw ServiceException(generalFailure())
                    client
                }
            }
        compose.setContent { App(settings, engineOpener) }

        compose.onNodeWithText("Can't start the engine").assertIsDisplayed()
        fail = false
        compose.onNodeWithText("Retry").performClick()

        compose.onNodeWithContentDescription("Show sessions").assertIsDisplayed()
    }

    @Test
    @Suppress("DEPRECATION")
    fun mainActivityResizesForTheSoftKeyboardInsteadOfPanningEdgeToEdgeInsets() {
        val context = ApplicationProvider.getApplicationContext<LemmaApplication>()
        val info =
            context.packageManager.getActivityInfo(
                ComponentName(context, MainActivity::class.java),
                0,
            )

        assertEquals(
            WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE,
            info.softInputMode and WindowManager.LayoutParams.SOFT_INPUT_MASK_ADJUST,
        )
    }
}
