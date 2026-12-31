package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performTextInput
import io.github.mistvesper.lemma.core.ParamControl
import io.github.mistvesper.lemma.core.ParamControlMeta
import io.github.mistvesper.lemma.core.ParamControlVariant
import io.github.mistvesper.lemma.core.ParamState
import io.github.mistvesper.lemma.core.ParamSurface
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class RequestParamsSheetTest {

    @get:Rule val compose = createComposeRule()

    @Test
    fun emptyModelShowsEmptyState() {
        compose.setContent {
            LemmaTheme {
                RequestParamsSheet(params = emptyList(), onChange = { _, _ -> }, onDismiss = {})
            }
        }

        compose.onNodeWithText("No request parameters for this model").assertIsDisplayed()
    }

    @Test
    fun togglesHelpSwitchAndManagesStopSequencesUpToLimit() {
        var stopState by
            mutableStateOf<ParamState>(ParamState.StringList(on = false, value = emptyList()))
        compose.setContent {
            LemmaTheme {
                RequestParamsSheet(
                    params =
                        listOf(
                            ParamControl(
                                name = "stop",
                                meta = ParamControlMeta(ParamSurface.PARAMS, "stop", ""),
                                variant =
                                    ParamControlVariant.StringList(maxItems = 2, state = stopState),
                            ),
                            ParamControl(
                                name = "temperature",
                                meta = ParamControlMeta(ParamSurface.PARAMS, "temperature", ""),
                                variant =
                                    ParamControlVariant.Float(
                                        min = 0.0,
                                        max = 2.0,
                                        step = 0.1,
                                        defaultValue = null,
                                        state = ParamState.Float(on = false, value = 1.0),
                                    ),
                            ),
                        ),
                    onChange = { name, next -> if (name == "stop") stopState = next },
                    onDismiss = {},
                )
            }
        }

        compose.onNodeWithContentDescription("About Stop strings").performClick()
        compose.onNodeWithText("stop").assertIsDisplayed()

        compose.onNodeWithContentDescription("Stop strings").performClick()
        assertEquals(ParamState.StringList(on = true, value = emptyList()), stopState)

        compose.onNode(hasSetTextAction()).performTextInput("END")
        compose.onNode(hasSetTextAction()).performImeAction()
        assertEquals(ParamState.StringList(on = true, value = listOf("END")), stopState)

        compose.onNode(hasSetTextAction()).performTextInput("DONE")
        compose.onNode(hasSetTextAction()).performImeAction()
        assertEquals(ParamState.StringList(on = true, value = listOf("END", "DONE")), stopState)

        compose.onNodeWithText("Up to 2 stop strings").assertIsDisplayed()
        compose.onNode(hasSetTextAction()).assertDoesNotExist()

        compose.onNodeWithContentDescription("Remove END").performClick()
        assertEquals(ParamState.StringList(on = true, value = listOf("DONE")), stopState)
    }
}
