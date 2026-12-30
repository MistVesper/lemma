package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.remember
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotDisplayed
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.CompletableDeferred
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

private const val IDENTIFIER_ERROR = "Provider ID is required"
private const val BASE_URL_ERROR = "Base URL is required"

@RunWith(RobolectricTestRunner::class)
class NewProviderScreenTest {

    @get:Rule val compose = createComposeRule()

    private val api = FakeLemmaApi()

    private fun showScreen(vararg refused: Field) {
        val failure = fieldFailure(refused.map { violation(it, FieldRule.REQUIRED) })
        api.onCreateProvider = { throw ServiceException(failure) }
        val viewModel = NewProviderViewModel(api) {}
        compose.setContent {
            LemmaTheme { NewProviderScreen(viewModel, onBack = {}, onOpenEndpoint = {}) }
        }
    }

    private fun field(index: Int) = compose.onAllNodes(hasSetTextAction())[index]

    @Test
    fun everyRefusedSaveScrollsToTheFirstViolationAndEditingClearsIt() {
        showScreen(Field.ProviderIdentifier, Field.ProviderBaseUrl)

        repeat(2) {
            field(4).performScrollTo()
            field(0).assertIsNotDisplayed()
            compose.onNodeWithText("Create").performClick()
            compose.onNodeWithText(IDENTIFIER_ERROR).assertIsDisplayed()
        }

        field(0).performTextInput("openai")
        compose.onNodeWithText(IDENTIFIER_ERROR).assertDoesNotExist()
        compose.onNodeWithText(BASE_URL_ERROR).assertExists()
        field(3).performScrollTo().performTextInput("https://api.example.com")
        compose.onNodeWithText(BASE_URL_ERROR).assertDoesNotExist()
    }

    @Test
    fun aProviderCreatedAfterTheActivityIsRecreatedOpensThroughTheNewCallback() {
        val answer = CompletableDeferred<Provider>()
        api.onCreateProvider = { answer.await() }
        val viewModel = NewProviderViewModel(api) {}
        val openedPerActivity = mutableListOf<MutableList<String>>()
        val restoration = StateRestorationTester(compose)
        restoration.setContent {
            val opened = remember { mutableListOf<String>().also { openedPerActivity += it } }
            LemmaTheme {
                NewProviderScreen(viewModel, onBack = {}, onOpenEndpoint = { opened += it })
            }
        }
        compose.onNodeWithText("Create").performClick()

        restoration.emulateSavedInstanceStateRestore()
        val provider = sampleProvider("openai")
        compose.runOnIdle { answer.complete(provider) }
        compose.waitForIdle()

        val expected = listOf(emptyList<String>(), listOf(provider.endpoints.first().id))
        assertEquals(expected, openedPerActivity.map { it.toList() })
    }

    @Test
    fun aRefusedBaseUrlScrollsDownToItsViolation() {
        showScreen(Field.ProviderBaseUrl)
        field(3).assertIsNotDisplayed()

        compose.onNodeWithText("Create").performClick()

        compose.onNodeWithText(BASE_URL_ERROR).assertIsDisplayed()
    }
}
