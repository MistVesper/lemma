package io.github.mistvesper.lemma.ui.webprovider

import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasProgressBarRangeInfo
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import io.github.mistvesper.gen.lemma.v1.SetWebProviderOrderRequest
import io.github.mistvesper.gen.lemma.v1.UpdateWebProviderRequest
import io.github.mistvesper.gen.lemma.v1.WebProvider
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.updateWebProviderRequest
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.sampleWebProvider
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

        compose.onNodeWithText("Web Search & Fetch").assertIsDisplayed()
        compose.onAllNodes(hasSetTextAction())[0].assertIsDisplayed()
        compose
            .onNodeWithText("Save an API key before enabling this provider.")
            .performScrollTo()
            .assertIsDisplayed()
        compose
            .onNodeWithText(
                "Fetches pages directly on this device and extracts their text. No API key required."
            )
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
                    updateWebProviderRequest {
                        id = "exa"
                        enabled = true
                    },
                ),
                Call(
                    "updateWebProvider",
                    updateWebProviderRequest {
                        id = "native"
                        enabled = false
                    },
                ),
            ),
            api.calls.filter { it.name == "updateWebProvider" },
        )

        compose
            .onAllNodes(hasSetTextAction())[0]
            .performScrollTo()
            .performTextReplacement("  sk-screen  ")
        compose.onNodeWithText("Save").performScrollTo().performClick()
        assertEquals(
            Call(
                "updateWebProvider",
                updateWebProviderRequest {
                    id = "exa"
                    apiKey = "sk-screen"
                },
            ),
            api.calls.last(),
        )
        compose.onNodeWithText("You have unsaved changes.").assertDoesNotExist()
    }

    @Test
    fun backendsDiscardDraftsAndReorderThroughTheClient() {
        showScreen()

        compose.onAllNodes(hasSetTextAction())[1].performScrollTo().performTextInput("sk-discard")
        compose.onNodeWithText("Cancel").performScrollTo().performClick()
        compose.onNodeWithText("You have unsaved changes.").assertDoesNotExist()

        compose.onAllNodesWithContentDescription("Move Exa up")[0].performScrollTo().performClick()
        assertEquals(
            Call(
                "setWebProviderOrder",
                SetWebProviderOrderRequest.Function.FUNCTION_SEARCH,
                listOf("exa", "deepseek"),
            ),
            api.calls.last(),
        )
        compose.onNodeWithContentDescription("Move Native up").performScrollTo().performClick()
        assertEquals(
            Call(
                "setWebProviderOrder",
                SetWebProviderOrderRequest.Function.FUNCTION_FETCH,
                listOf("deepseek", "native", "exa"),
            ),
            api.calls.last(),
        )
        compose.onAllNodesWithContentDescription("Move DeepSeek up")[0].assertIsNotEnabled()
        compose.onAllNodesWithContentDescription("Move Exa down")[0].assertIsNotEnabled()
        compose.onNodeWithContentDescription("Move Native down").assertIsNotEnabled()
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
        compose.onNodeWithText("Connection failed, try again").assertIsDisplayed()

        api.onListWebProviders = { stored.toList() }
        compose.onNodeWithText("Retry").performClick()
        compose.onNodeWithText("Backends").assertIsDisplayed()
    }

    @Test
    fun updateFailureShowsItsReason() {
        showScreen()
        api.onUpdateWebProvider = { throw ServiceException(engineDisconnectedFailure()) }
        compose.onNodeWithText("Enable Exa").performScrollTo().performClick()
        compose.onNodeWithText("Connection failed, try again").assertIsDisplayed()
    }
}

private fun native() =
    sampleWebProvider("native", WebProvider.Kind.KIND_NATIVE, "Native", enabled = true) {
        fetchRank = 2
    }

private fun exa() =
    sampleWebProvider("exa", WebProvider.Kind.KIND_EXA, "Exa", enabled = false) {
        apiKey = "sk-exa"
        searchRank = 1
        fetchRank = 1
    }

private fun deepSeek() =
    sampleWebProvider("deepseek", WebProvider.Kind.KIND_DEEPSEEK, "DeepSeek", enabled = false)

private fun WebProvider.patched(req: UpdateWebProviderRequest) = copy {
    if (req.hasApiKey()) {
        apiKey = req.apiKey
        if (req.apiKey.isEmpty()) enabled = false
    }
    if (req.hasEnabled()) enabled = req.enabled
}
