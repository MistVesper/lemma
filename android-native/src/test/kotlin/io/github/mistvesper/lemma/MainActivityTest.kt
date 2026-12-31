package io.github.mistvesper.lemma

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.test.espresso.Espresso
import io.github.mistvesper.lemma.data.ThemePreference
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

@RunWith(RobolectricTestRunner::class)
class MainActivityTest {

    @get:Rule val compose = createAndroidComposeRule<MainActivity>()

    private val application
        get() = RuntimeEnvironment.getApplication() as LemmaApplication

    @After fun closeTheEngine() = runBlocking { application.engineOpener.close() }

    private fun waitForTheSession() {
        compose.waitUntil(timeoutMillis = 10_000) {
            compose
                .onAllNodesWithContentDescription("Show sessions")
                .fetchSemanticsNodes()
                .isNotEmpty()
        }
    }

    @Test
    fun theAppOpensASessionAndKeepsItsScreenAcrossThemes() {
        waitForTheSession()
        compose.onNodeWithContentDescription("Show sessions").assertIsDisplayed()

        compose.runOnUiThread { application.settings.setTheme(ThemePreference.Dark) }

        compose.onNodeWithContentDescription("Show sessions").assertIsDisplayed()
    }

    @Test
    fun backOnTheSessionKeepsTheActivity() {
        waitForTheSession()

        Espresso.pressBackUnconditionally()

        assertFalse(compose.activity.isFinishing)
        compose.onNodeWithContentDescription("Show sessions").assertExists()
    }

    @Test
    fun aFinishedActivityLeavesTheEngineRunningForItsOtherClients() {
        waitForTheSession()
        val other = runBlocking { application.engineOpener.open() }

        compose.activityRule.scenario.close()

        val created = runBlocking { other.createSession(emptyList(), null) }
        val listed = runBlocking { other.watchSessions().first() }.sessions
        assertEquals(listOf(created.id), listed.map { it.id })
    }
}
