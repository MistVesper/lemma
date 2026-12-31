package io.github.mistvesper.lemma.ui.agent

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import io.github.mistvesper.lemma.client.OPENAI_ENDPOINT
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.core.ParamControl
import io.github.mistvesper.lemma.core.ParamControlMeta
import io.github.mistvesper.lemma.core.ParamControlVariant
import io.github.mistvesper.lemma.core.ParamState
import io.github.mistvesper.lemma.core.ParamSurface
import io.github.mistvesper.lemma.surface.ModelChoice
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class ModelPickerSheetTest {

    @get:Rule val compose = createComposeRule()

    @Test
    fun rendersPillControlsAboveModelListAndUpdatesChoiceState() {
        val updates = mutableListOf<Pair<String, ParamState>>()
        val picked = mutableListOf<ModelChoice>()
        val pills =
            listOf(
                ParamControl(
                    name = "reasoning_effort",
                    meta = ParamControlMeta(ParamSurface.PILL, "reasoning_effort", "reasoning"),
                    variant =
                        ParamControlVariant.Choice(
                            values = listOf("low", "high"),
                            defaultValue = "high",
                            state = ParamState.Choice(on = true, value = "high"),
                        ),
                )
            )
        compose.setContent {
            LemmaTheme {
                ModelPickerSheet(
                    providers = listOf(sampleProvider("openai", "gpt-5")),
                    selection = ModelChoice(OPENAI_ENDPOINT, "gpt-5"),
                    pillParams = pills,
                    onParamChange = { name, state -> updates += name to state },
                    onSelect = { picked += it },
                    onManageProviders = {},
                    onDismiss = {},
                )
            }
        }

        compose.onNodeWithText("Reasoning effort").assertIsDisplayed()
        compose.onNodeWithContentDescription("Reasoning effort: high").performClick()
        compose.onNodeWithText("Not sent").performClick()

        assertEquals(
            listOf<Pair<String, ParamState>>(
                "reasoning_effort" to ParamState.Choice(on = false, value = "high")
            ),
            updates,
        )

        compose.onNodeWithText("gpt-5").performClick()
        assertEquals(listOf(ModelChoice(OPENAI_ENDPOINT, "gpt-5")), picked)
    }
}
