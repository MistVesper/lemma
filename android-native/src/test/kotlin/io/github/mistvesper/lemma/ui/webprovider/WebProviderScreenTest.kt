package io.github.mistvesper.lemma.ui.webprovider

import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.hasProgressBarRangeInfo
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.sampleWebProvider
import io.github.mistvesper.lemma.core.UpdateWebProviderRequest
import io.github.mistvesper.lemma.core.WebFunction
import io.github.mistvesper.lemma.core.WebProvider
import io.github.mistvesper.lemma.core.WebProviderKind
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class WebProviderScreenTest {

    @get:Rule val compose = createComposeRule()

    private val stored = mutableListOf(native(), exa(), deepSeek())
    private val api = FakeLemmaApi()

    private fun showScreen(onBack: () -> Unit = {}) {
        api.onListWebProviders = { stored.toList() }
        api.onUpdateWebProvider = { req ->
            val index = stored.indexOfFirst { it.id == req.id }
            stored[index].patched(req).also { stored[index] = it }
        }
        api.onSetWebProviderOrder = { _, _ -> stored.toList() }
        val viewModel = WebProviderViewModel(api)
        compose.setContent { LemmaTheme { WebProviderScreen(viewModel, onBack) } }
    }

    @Test
    fun backendsToggleAndSaveKeysThroughTheClient() {
        showScreen()

        compose.onNodeWithText("Web search & fetch").assertIsDisplayed()
        compose.onAllNodes(hasSetTextAction())[0].assertIsDisplayed()
        compose
            .onNodeWithText("Add an API key to enable this provider")
            .performScrollTo()
            .assertIsDisplayed()
        compose
            .onNodeWithText("Fetches pages directly from this device. No API key required.")
            .performScrollTo()
            .assertIsDisplayed()
        compose.onAllNodes(hasSetTextAction()).assertCountEquals(2)
        compose.onNodeWithText("Enable DeepSeek").performScrollTo().assertIsNotEnabled()

        compose.onNodeWithText("Enable Exa").performScrollTo().performClick()
        compose.onNodeWithText("Enable Native").performScrollTo().performClick()
        assertEquals(
            listOf(
                Call(
                    "updateWebProvider",
                    UpdateWebProviderRequest(id = "exa", apiKey = null, enabled = true),
                ),
                Call(
                    "updateWebProvider",
                    UpdateWebProviderRequest(id = "native", apiKey = null, enabled = false),
                ),
            ),
            api.calls.filter { it.name == "updateWebProvider" },
        )

        val beforeDone = api.calls.count { it.name == "updateWebProvider" }
        compose
            .onAllNodes(hasSetTextAction())[0]
            .performScrollTo()
            .performTextReplacement("  sk-screen  ")
        compose.onAllNodes(hasSetTextAction())[0].performImeAction()
        compose.onAllNodes(hasSetTextAction())[0].assertIsNotFocused()
        assertEquals(beforeDone + 1, api.calls.count { it.name == "updateWebProvider" })
        assertEquals(
            Call(
                "updateWebProvider",
                UpdateWebProviderRequest(id = "exa", apiKey = "sk-screen", enabled = null),
            ),
            api.calls.last(),
        )
        compose.onNodeWithText("Saved").assertIsDisplayed()
    }

    @Test
    fun aKeySavesOnceItsFieldIsLeftAndBackendsReorder() {
        showScreen()

        compose.onAllNodes(hasSetTextAction())[1].performScrollTo().performTextInput("sk-left")
        compose.onAllNodes(hasSetTextAction())[0].performScrollTo().performClick()
        assertEquals(
            Call(
                "updateWebProvider",
                UpdateWebProviderRequest(id = "deepseek", apiKey = "sk-left", enabled = null),
            ),
            api.calls.last(),
        )

        compose.onAllNodesWithContentDescription("Move Exa up")[0].performScrollTo().performClick()
        assertEquals(
            Call(
                "setWebProviderOrder",
                WebFunction.SEARCH,
                listOf("exa", "deepseek"),
            ),
            api.calls.last(),
        )
        compose.onNodeWithContentDescription("Move Native up").performScrollTo().performClick()
        assertEquals(
            Call(
                "setWebProviderOrder",
                WebFunction.FETCH,
                listOf("deepseek", "native", "exa"),
            ),
            api.calls.last(),
        )
        compose.onAllNodesWithContentDescription("Move DeepSeek up")[0].assertIsNotEnabled()
        compose.onAllNodesWithContentDescription("Move Exa down")[0].assertIsNotEnabled()
        compose.onNodeWithContentDescription("Move Native down").assertIsNotEnabled()
    }

    @Test
    fun eachBackendNamesItsCapabilitiesAndHost() {
        showScreen()

        listOf(
                "Search · Fetch · api.exa.ai",
                "Search · Fetch · api.deepseek.com",
                "Fetch only",
            )
            .forEach { compose.onNodeWithText(it).performScrollTo().assertIsDisplayed() }
    }

    @Test
    fun anOrderWithoutAnActiveBackendSaysSo() {
        showScreen()
        fun assertNotices(count: Int) =
            compose.onAllNodesWithText("No enabled backends").assertCountEquals(count)

        assertNotices(1)
        compose.onNodeWithText("Enable Native").performScrollTo().performClick()
        assertNotices(2)
        compose.onNodeWithText("Enable Exa").performScrollTo().performClick()
        assertNotices(0)
    }

    @Test
    fun anEnabledBackendWithoutItsKeyIsInactive() {
        stored[1] = exa().copy(apiKey = "", enabled = true)
        showScreen()

        compose.onAllNodesWithText("No enabled backends").assertCountEquals(1)
    }

    @Test
    fun loadingFailuresAndBackNavigationAreVisible() {
        val loaded = CompletableDeferred<List<WebProvider>>()
        api.onListWebProviders = { loaded.await() }
        var backed = false
        val viewModel = WebProviderViewModel(api)
        compose.setContent {
            LemmaTheme { WebProviderScreen(viewModel, onBack = { backed = true }) }
        }
        compose.onNode(hasProgressBarRangeInfo(ProgressBarRangeInfo.Indeterminate)).assertExists()
        compose.onNodeWithContentDescription("Back").performClick()
        assertTrue(backed)
        loaded.complete(emptyList())
        compose.onNodeWithText("Backends").assertIsDisplayed()
    }

    @Test
    fun loadFailureShowsItsReasonAndRetries() {
        api.onListWebProviders = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = WebProviderViewModel(api)
        compose.setContent { LemmaTheme { WebProviderScreen(viewModel, onBack = {}) } }
        compose.onNodeWithText("Connection failed. Try again.").assertIsDisplayed()

        api.onListWebProviders = { stored.toList() }
        compose.onNodeWithText("Retry").performClick()
        compose.onNodeWithText("Backends").assertIsDisplayed()
    }

    @Test
    fun updateFailureShowsItsReason() {
        showScreen()
        api.onUpdateWebProvider = { throw ServiceException(engineDisconnectedFailure()) }
        compose.onNodeWithText("Enable Exa").performScrollTo().performClick()
        compose.onNodeWithText("Save failed").performClick()
        compose.onNodeWithText("Connection failed. Try again.").assertIsDisplayed()
    }
}

private fun native() =
    sampleWebProvider("native", WebProviderKind.NATIVE, "Native", enabled = true) {
        copy(fetchRank = 2)
    }

private fun exa() =
    sampleWebProvider("exa", WebProviderKind.EXA, "Exa", enabled = false) {
        copy(apiKey = "sk-exa", searchRank = 1, fetchRank = 1)
    }

private fun deepSeek() =
    sampleWebProvider("deepseek", WebProviderKind.DEEP_SEEK, "DeepSeek", enabled = false)

private fun WebProvider.patched(req: UpdateWebProviderRequest): WebProvider {
    val key = req.apiKey
    val withKey =
        if (key != null) {
            copy(apiKey = key, enabled = if (key.isEmpty()) false else enabled)
        } else {
            this
        }
    val enabledValue = req.enabled
    return if (enabledValue != null) withKey.copy(enabled = enabledValue) else withKey
}
