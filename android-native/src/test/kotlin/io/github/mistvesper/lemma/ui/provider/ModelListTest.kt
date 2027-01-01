package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.assertTouchHeightIsEqualTo
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.sampleModel
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.CapabilityKey
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.ParamDomain
import io.github.mistvesper.lemma.core.ParamSpec
import io.github.mistvesper.lemma.surface.ClientFailure
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val EMPTY = "No models yet"
private const val NO_MATCH = "No matching models"

@RunWith(RobolectricTestRunner::class)
class ModelListTest {

    @get:Rule val compose = createComposeRule()

    private var models by mutableStateOf<List<Model>>(emptyList())
    private var addingModels by mutableStateOf(false)
    private var saveFailure by mutableStateOf<ClientFailure?>(null)
    private val editedIds = mutableListOf<String>()

    private fun showList() {
        compose.setContent {
            LemmaTheme {
                ModelList(
                    models = models,
                    apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                    baseUrl = "https://api.example.com",
                    fetching = false,
                    addingModels = addingModels,
                    saveFailure = saveFailure,
                    onFetch = {},
                    onAdd = {},
                    onEdit = { editedIds += it },
                    onRemove = { id -> models = models.filter { it.id != id } },
                    onEnabledChange = { id, enabled ->
                        models = models.map { if (it.id == id) it.copy(enabled = enabled) else it }
                    },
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
    fun aRenamedModelShowsItsIdAndIsFoundByEither() {
        models = listOf(sampleModel("gpt-4o").copy(name = "Omni"), sampleModel("o3"))
        showList()
        compose.onNodeWithText("Omni").assertIsDisplayed()
        compose.onNodeWithText("gpt-4o").assertIsDisplayed()

        compose.onNode(hasSetTextAction()).performTextInput("GPT")
        compose.onNodeWithText("Omni").assertIsDisplayed()
        compose.onNodeWithText("o3").assertDoesNotExist()
        compose.onNode(hasSetTextAction()).performTextReplacement("omni")
        compose.onNodeWithText("gpt-4o").assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = "w320dp-h640dp", fontScale = 1.25f)
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun aNarrowRowKeepsItsRemovalAndSwitchInViewAndTappable() {
        val id = "accounts/vendor/models/a-model-with-a-very-long-identifier"
        models = listOf(sampleModel(id).copy(name = "A model with a long display name"))
        showList()
        val root = compose.onRoot().getBoundsInRoot()

        val removal = compose.onNodeWithContentDescription("Remove model")
        val switch = compose.onNodeWithContentDescription("Enable $id").assertIsOn()
        for (control in listOf(removal, switch)) {
            control.assertIsDisplayed().assertTouchHeightIsEqualTo(48.dp)
            assertTrue(control.getBoundsInRoot().right <= root.right)
        }
        assertTrue(removal.getBoundsInRoot().right <= switch.getBoundsInRoot().left)

        switch.performClick().assertIsOff()
    }

    @Test
    fun addingAModelFocusesItsField() {
        showList()

        compose.onNodeWithContentDescription("Add model").performClick()

        compose.onNode(hasSetTextAction()).assertIsFocused()
    }

    @Test
    fun rowShowsCapabilitiesContextWindowEditActionLoadingAndValidation() {
        val model =
            sampleModel("gpt-5").let { base ->
                base.copy(
                    contextWindow = 131_072L,
                    capabilities = base.capabilities + CapabilityKey.IMAGE_INPUT,
                    params =
                        base.params +
                            ParamSpec(
                                "reasoning_effort",
                                ParamDomain.Enum(listOf("low", "high"), "high"),
                            ),
                )
            }
        models = listOf(model)
        addingModels = true
        saveFailure =
            fieldFailure(listOf(violation(Field.ModelContextWindow(0), FieldRule.OUT_OF_RANGE)))
        showList()

        compose.onNodeWithText("Loading model details…").assertIsDisplayed()
        compose.onNodeWithContentDescription("Image input").assertIsDisplayed()
        compose.onNodeWithContentDescription("Tool calling").assertIsDisplayed()
        compose.onNodeWithContentDescription("Reasoning").assertIsDisplayed()
        compose.onNodeWithText("128K").assertIsDisplayed()
        compose.onNodeWithText("Context window is out of range").assertIsDisplayed()

        compose.onNodeWithContentDescription("Edit model").performClick()
        assertEquals(listOf("gpt-5"), editedIds)
    }
}
