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

private const val EMPTY = "No models yet"
private const val NO_MATCH = "No matching models"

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
                    onFetch = {},
                    onAdd = {},
                    onRemove = { id -> models = models.filter { it.id != id } },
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
    fun removingAModelAsksFirst() {
        models = listOf(sampleModel("gpt-4o"))
        showList()

        compose.onNodeWithContentDescription("Remove model").performClick()
        compose.onNodeWithText("Remove gpt-4o?").assertIsDisplayed()
        compose.onNodeWithText("Its custom settings will be lost.").assertIsDisplayed()
        compose.onNodeWithText("Cancel").performClick()
        compose.onNodeWithText("Remove gpt-4o?").assertDoesNotExist()
        compose.onNodeWithText("gpt-4o").assertIsDisplayed()

        compose.onNodeWithContentDescription("Remove model").performClick()
        compose.onNodeWithText("Remove model").performClick()
        compose.onNodeWithText("Remove gpt-4o?").assertDoesNotExist()
        compose.onNodeWithText("gpt-4o").assertDoesNotExist()
        compose.onNodeWithText(EMPTY).assertIsDisplayed()
    }

    @Test
    fun addingAModelFocusesItsField() {
        showList()

        compose.onNodeWithContentDescription("Add model").performClick()

        compose.onNode(hasSetTextAction()).assertIsFocused()
    }
}
