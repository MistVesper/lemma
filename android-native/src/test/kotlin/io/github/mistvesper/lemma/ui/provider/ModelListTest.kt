package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import io.github.mistvesper.lemma.client.sampleModel
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

private const val EMPTY = "No models yet. Fetch the list or add one manually."
private const val NO_MATCH = "No models match the current filter."

@RunWith(RobolectricTestRunner::class)
class ModelListTest {

    @get:Rule val compose = createComposeRule()

    private var models by mutableStateOf<List<Model>>(emptyList())

    private fun showList() {
        compose.setContent {
            LemmaTheme {
                ModelList(
                    models = models,
                    fetching = false,
                    fetchEnabled = true,
                    onFetch = {},
                    onAdd = {},
                    onRemove = {},
                    onToolCallingChange = { _, _ -> },
                )
            }
        }
    }

    @Test
    fun anEmptyListTellsHowToFillItAndASearchWithoutAMatchSaysSo() {
        showList()
        compose.onNodeWithText(EMPTY).assertIsDisplayed()
        compose.onNode(hasSetTextAction()).assertDoesNotExist()

        compose.runOnIdle { models = listOf(sampleModel("gpt-4o")) }
        compose.onNodeWithText(EMPTY).assertDoesNotExist()
        compose.onNodeWithText("gpt-4o").assertIsDisplayed()

        compose.onNode(hasSetTextAction()).performTextInput("zzz")
        compose.onNodeWithText(NO_MATCH).assertIsDisplayed()
        compose.onNodeWithText(EMPTY).assertDoesNotExist()
    }

    @Test
    fun addingAModelFocusesItsField() {
        showList()

        compose.onNodeWithContentDescription("Add model").performClick()

        compose.onNode(hasSetTextAction()).assertIsFocused()
    }
}
