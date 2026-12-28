package io.github.mistvesper.lemma.ui.provider

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotDisplayed
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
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
            LemmaTheme { NewProviderScreen(viewModel, onBack = {}, onOpenProvider = {}) }
        }
    }

    private fun field(index: Int) = compose.onAllNodes(hasSetTextAction())[index]

    @Test
    fun everyRefusedSaveScrollsToTheFirstViolationAndEditingClearsIt() {
        showScreen(Field.ProviderIdentifier, Field.ProviderBaseUrl)

        repeat(2) {
            field(4).performScrollTo()
            field(0).assertIsNotDisplayed()
            compose.onNodeWithText("Save and create").performClick()
            compose.onNodeWithText(IDENTIFIER_ERROR).assertIsDisplayed()
        }

        field(0).performTextInput("openai")
        compose.onNodeWithText(IDENTIFIER_ERROR).assertDoesNotExist()
        compose.onNodeWithText(BASE_URL_ERROR).assertExists()
        field(3).performScrollTo().performTextInput("https://api.example.com")
        compose.onNodeWithText(BASE_URL_ERROR).assertDoesNotExist()
    }

    @Test
    fun aRefusedBaseUrlScrollsDownToItsViolation() {
        showScreen(Field.ProviderBaseUrl)
        field(3).assertIsNotDisplayed()

        compose.onNodeWithText("Save and create").performClick()

        compose.onNodeWithText(BASE_URL_ERROR).assertIsDisplayed()
    }
}
