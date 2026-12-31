package io.github.mistvesper.lemma.ui.model

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.OPENAI_ENDPOINT
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.withFormats
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class ModelsScreenTest {

    @get:Rule val compose = createComposeRule()

    @Test
    fun selectsDefaultModelShowsFormatDistinctionAndRestoresAutomatic() {
        val api = FakeLemmaApi()
        val provider =
            sampleProvider("openai", "gpt-5")
                .withFormats(ApiFormat.OPEN_AI_RESPONSES, ApiFormat.OPEN_AI_CHAT_COMPLETIONS)
        api.onListProviders = { listOf(provider) }
        val viewModel = ModelsViewModel(api)
        var managed = false

        compose.setContent {
            LemmaTheme {
                ModelsScreen(
                    viewModel = viewModel,
                    onManageProviders = { managed = true },
                    onBack = {},
                )
            }
        }
        compose.waitForIdle()
        compose.onNodeWithText("Automatic (first available)").assertIsDisplayed()

        compose.onNodeWithText("Automatic (first available)").performClick()
        compose.waitForIdle()
        compose.onAllNodesWithText("gpt-5")[0].performClick()
        compose.waitForIdle()

        assertEquals(ModelChoice("openai:openai-responses", "gpt-5"), api.defaultModel)
        compose.onNodeWithText("gpt-5 · Responses").assertIsDisplayed()

        compose.onNodeWithText("gpt-5 · Responses").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("Automatic (first available)").performClick()
        compose.waitForIdle()

        assertNull(api.defaultModel)
        compose.onNodeWithText("Automatic (first available)").assertIsDisplayed()
        assertTrue(!managed)
    }

    @Test
    fun showsEmptyStateAndNavigatesToProviderSettings() {
        val api = FakeLemmaApi()
        api.onListProviders = { listOf(sampleProvider("openai", "gpt-5", enabled = false)) }
        val viewModel = ModelsViewModel(api)
        var managed = false

        compose.setContent {
            LemmaTheme {
                ModelsScreen(
                    viewModel = viewModel,
                    onManageProviders = { managed = true },
                    onBack = {},
                )
            }
        }
        compose.waitForIdle()
        compose.onNodeWithText("No enabled models").assertIsDisplayed()
        compose.onNodeWithText("Manage providers").performClick()
        assertTrue(managed)
    }

    @Test
    fun showsUnavailableWarningAndErrorSnackbarOnSaveFailure() {
        val api = FakeLemmaApi()
        api.onListProviders = { listOf(sampleProvider("openai", "gpt-5")) }
        api.defaultModel = ModelChoice("gone:openai-responses", "old-model")
        api.onSetDefaultModel = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = ModelsViewModel(api)

        compose.setContent {
            LemmaTheme {
                ModelsScreen(viewModel = viewModel, onManageProviders = {}, onBack = {})
            }
        }
        compose.waitForIdle()
        val warning =
            "old-model (gone:openai-responses) is currently unavailable. " +
                "New sessions fall back to the first available model."
        compose.onNodeWithText(warning).assertIsDisplayed()

        compose.onNodeWithText("old-model").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("gpt-5").performClick()
        compose.waitForIdle()

        compose.onNodeWithText("Connection failed. Try again.").assertIsDisplayed()
        assertEquals(ModelChoice("gone:openai-responses", "old-model"), api.defaultModel)
    }

    @Test
    fun retriesLoadAfterInitialFailure() {
        val api = FakeLemmaApi()
        api.onListProviders = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = ModelsViewModel(api)

        compose.setContent {
            LemmaTheme {
                ModelsScreen(viewModel = viewModel, onManageProviders = {}, onBack = {})
            }
        }
        compose.waitForIdle()
        compose.onNodeWithText("Connection failed. Try again.").assertIsDisplayed()

        api.onListProviders = { listOf(sampleProvider("openai", "gpt-5")) }
        api.defaultModel = ModelChoice(OPENAI_ENDPOINT, "gpt-5")
        compose.onNodeWithText("Retry").performClick()
        compose.waitForIdle()

        compose.onNodeWithText("gpt-5").assertIsDisplayed()
    }
}
